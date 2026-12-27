//! Lines that mods want in a game's settings files ([`stroma_game_api::Setting`]): added before a launch to the ones the game
//! will use, the profile's own or the shared ones. Only what the file doesn't say yet, and each only once: what the user changes
//! or takes out stays so ([`Added`]). The file as it was before the first time is kept beside it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use stroma_game_api::{GamePlugin, Setting};

use crate::error::{io, Result};
use crate::files::{missing_ok, write_atomic, Document};
use crate::library::GameSetup;
use crate::profile_folders::{has, pairs, real, Kind};

/// `Generated\Added settings.toml`'s name.
const FILE: &str = "Added settings.toml";
/// What the copy of a file as it was is called.
const BEFORE: &str = "before-mods.bak";

/// What was added to which file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct Added {
    files: BTreeMap<String, BTreeSet<String>>,
}

impl Document for Added {
    const HEADER: &'static str =
        "The lines (keys, menu settings) that Stroma put into the game's settings files for mods.
Each is put in once, so what you change or take out there stays so. Safe to delete (what is missing is put in again).";
    const NOTES: &'static [(&'static str, &'static str)] =
        &[("files", "Each file, with each line's section and name.")];
}

/// Whether `line` says `what`, as a word of its own (`Action=Jump`, not `Action=JumpHigh`). Spaces around `=` don't count.
fn says(line: &str, what: &str) -> bool {
    let line: String = line.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    let what: String = what.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    let is_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    line.match_indices(&what).any(|(at, _)| {
        let after = line[at + what.len()..].chars().next();
        !is_word(line[..at].chars().next_back()) && (what.ends_with('=') || !is_word(after))
    })
}

/// The name of the section that starts in this line.
fn section(line: &str) -> Option<&str> {
    Some(line.trim_start_matches('\u{feff}').trim().strip_prefix('[')?.split_once(']')?.0.trim())
}

/// The lines of `wanted` that `text` has nothing of and that weren't added `before`. (A file that has none of those any more is a
/// new one: the user deleted it, and the game made it again. In its menu a key is cleared, not taken out.)
fn missing<'a>(text: &str, wanted: &[&'a Setting], before: &BTreeSet<String>) -> Vec<&'a Setting> {
    let mut there: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut now = String::new();
    for line in text.lines() {
        match section(line) {
            Some(name) => now = name.to_lowercase(),
            None => there.entry(now.clone()).or_default().push(line),
        }
    }
    let is_there = |setting: &Setting| {
        let lines = there.get(&setting.section.to_lowercase());
        lines.is_some_and(|lines| lines.iter().any(|line| says(line, &setting.known_by)))
    };
    let (there, gone): (Vec<&Setting>, Vec<&Setting>) = wanted.iter().partition(|setting| is_there(setting));
    let is_known = |setting: &&Setting| before.contains(&name_of(setting));
    let is_new = !there.iter().any(is_known);
    gone.into_iter().filter(|setting| is_new || !is_known(setting)).collect()
}

/// `text` with the lines of `new`, each at the end of its section.
fn with(text: &str, new: &[&Setting]) -> String {
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    for setting in new {
        let is_own = |line: &String| section(line).is_some_and(|name| name.eq_ignore_ascii_case(&setting.section));
        let start = lines.iter().position(is_own).unwrap_or_else(|| {
            lines.extend([String::new(), format!("[{}]", setting.section)]);
            lines.len() - 1
        });
        let next = lines[start + 1..].iter().position(|line| section(line).is_some());
        let mut at = next.map_or(lines.len(), |next| start + 1 + next);
        while lines[at - 1].trim().is_empty() {
            at -= 1;
        }
        lines.insert(at, setting.line.clone());
    }
    lines.join(end) + end
}

/// The text in `bytes`, and whether it is UTF-16 (as some programs save it); None: it is no text Stroma can write back as it was.
fn read(bytes: &[u8]) -> Option<(String, bool)> {
    let Some(wide) = bytes.strip_prefix(&[0xFF, 0xFE]) else {
        return Some((String::from_utf8(bytes.to_vec()).ok()?, false));
    };
    let (pairs, rest) = wide.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    String::from_utf16(&units).ok().filter(|_| rest.is_empty()).map(|text| (text, true))
}

fn bytes_of(text: &str, wide: bool) -> Vec<u8> {
    if !wide {
        return text.as_bytes().to_vec();
    }
    [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect()
}

/// Puts what the mods want (`wanted`) into the settings that the game gets with the profile at `profile`. What it did, in words
/// for the user; a file that isn't there yet (the game hasn't run) or can't be read as text stays as it is.
pub fn add(setup: &GameSetup, plugin: &dyn GamePlugin, profile: &Path, wanted: &[Setting]) -> Result<Vec<String>> {
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let own = if has(profile, Kind::Settings) { pairs(plugin, Kind::Settings, profile) } else { Vec::new() };
    let mut each: BTreeMap<&str, Vec<&Setting>> = BTreeMap::new();
    for setting in wanted {
        each.entry(setting.file).or_default().push(setting);
    }
    let record = setup.generated_dir().join(FILE);
    let mut added = Added::read_or_default(&record);
    let (mut mods, mut changed) = (BTreeSet::new(), Vec::new());
    for (file, wanted) in each {
        for shared in real(file) {
            let path = own.iter().find(|pair| pair.real == shared).map_or(shared, |pair| pair.own.clone());
            let Some(bytes) = missing_ok(std::fs::read(&path)).map_err(io("read", &path))? else { continue };
            let Some((text, wide)) = read(&bytes) else {
                log::warn!("{}: no text Stroma can read, so the mods' lines weren't added", path.display());
                continue;
            };
            let before = added.files.entry(path.to_string_lossy().into_owned()).or_default();
            let new = missing(&text, &wanted, before);
            // (also those that are there already: taken out later, they stay out)
            before.extend(wanted.iter().map(|setting| name_of(setting)));
            if new.is_empty() {
                continue;
            }
            let name = path.file_name().map_or_default(|name| name.to_string_lossy().into_owned());
            let kept = path.with_file_name(format!("{name}.{BEFORE}"));
            if !kept.exists() {
                write_atomic(&kept, &bytes)?;
            }
            write_atomic(&path, &bytes_of(&with(&text, &new), wide))?;
            log::info!("{}: {} lines of the mods added", path.display(), new.len());
            mods.extend(new.iter().map(|setting| setting.from.as_str()));
            changed.push(name);
        }
    }
    if added != Added::read_or_default(&record) {
        added.write(&record)?;
    }
    let told = (!changed.is_empty()).then(|| {
        let mods: Vec<&str> = mods.into_iter().collect();
        format!(
            "The keys and settings of {} were added to {}. What you had stays.",
            mods.join(", "),
            changed.join(" and ")
        )
    });
    Ok(told.into_iter().collect())
}

fn name_of(setting: &Setting) -> String {
    format!("[{}] {}", setting.section, setting.known_by)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(section: &str, line: &str, known_by: &str) -> Setting {
        let [section, line, known_by] = [section, line, known_by].map(str::to_owned);
        Setting { file: r"%DOCUMENTS%\Game\input.settings", section, line, known_by, from: "HUD".into() }
    }

    #[test]
    fn a_line_is_there_as_a_word_of_its_own() {
        assert!(says("IK_F2=(Action = Jump,State=Duration)", "Action=Jump"));
        assert!(!says("IK_F2=(Action=JumpHigh)", "Action=Jump"));
        assert!(says("Fade = 3", "fade=") && !says("SlowFade=3", "fade="));
    }

    #[test]
    fn what_is_missing_goes_to_the_end_of_its_section_once() {
        let text = "[Boat]\r\nIK_A=(Action=Row)\r\n\r\n[Horse]\r\nIK_B=(Action=Ride)\r\n";
        let all = [
            setting("boat", "IK_X=(Action=Row)", "Action=Row"),
            setting("Boat", "IK_F2=(Action=Markers)", "Action=Markers"),
            setting("Boat", "IK_Pad_Y=(Action=Markers)", "Action=Markers"),
            setting("Swim", "IK_F2=(Action=Markers)", "Action=Markers"),
        ];
        let wanted: Vec<&Setting> = all.iter().collect();
        let new = missing(text, &wanted, &BTreeSet::new());
        assert_eq!(new, all[1..].iter().collect::<Vec<_>>(), "the user has Row on another key");
        let made = with(text, &new);
        assert_eq!(
            made,
            "[Boat]\r\nIK_A=(Action=Row)\r\nIK_F2=(Action=Markers)\r\nIK_Pad_Y=(Action=Markers)\r\n\r\n[Horse]\r\n\
             IK_B=(Action=Ride)\r\n\r\n[Swim]\r\nIK_F2=(Action=Markers)\r\n"
        );
        assert_eq!(missing(&made, &wanted, &BTreeSet::new()), Vec::<&Setting>::new());
        let before = all.iter().map(name_of).collect();
        assert_eq!(missing(text, &wanted, &before), Vec::<&Setting>::new(), "taken out by the user, it stays out");
        assert_eq!(missing("[Horse]\r\n", &wanted, &before), wanted, "the game made the file anew");
    }

    #[test]
    fn a_file_is_written_as_it_was_read() {
        for bytes in [b"[A]\nb=1\n".to_vec(), bytes_of("[A]\nb=\u{e4}\n", true)] {
            let (text, wide) = read(&bytes).unwrap();
            assert_eq!(bytes_of(&text, wide), bytes);
        }
        assert_eq!(read(b"[A]\nb=\xE4\n"), None);
    }
}
