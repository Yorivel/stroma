//! Lines that mods want in a game's settings files ([`stroma_game_api::Setting`]): added before a launch to the ones the game
//! will use, the profile's own or the shared ones. Only what the file doesn't say yet, and each only once: what the user changes
//! or takes out stays so ([`Added`]), and where a mod wants another value than the user's, that is told once. The file as it was before the first time is kept beside it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use stroma_game_api::text::same_value;
use stroma_game_api::{GamePlugin, Setting};

use crate::error::{io, Result};
use crate::files::{missing_ok, write_atomic, Document};
use crate::library::GameSetup;
use crate::profile_folders::{has, pairs, real, Kind};

/// The record's name: in `Generated` for the shared files, among a profile's own settings for those, so that it goes where they go.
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

/// The lines of `text` by their sections, whose names are in lower case.
fn by_section(text: &str) -> BTreeMap<String, Vec<&str>> {
    let mut there: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut now = String::new();
    for line in text.lines() {
        match section(line) {
            Some(name) => now = name.to_lowercase(),
            None => there.entry(now.clone()).or_default().push(line),
        }
    }
    there
}

/// The lines of `wanted` that `text` has nothing of and that weren't added `before`.
fn missing<'a>(text: &str, wanted: &[&'a Setting], before: &BTreeSet<String>) -> Vec<&'a Setting> {
    let there = by_section(text);
    let is_there = |setting: &Setting| {
        let lines = there.get(&setting.section.to_lowercase());
        lines.is_some_and(|lines| lines.iter().any(|line| says(line, &setting.known_by)))
    };
    wanted.iter().filter(|setting| !is_there(setting) && !before.contains(&name_of(setting))).copied().collect()
}

/// The lines of `wanted` that give a setting another value than `text` does, each with the user's line; not those known
/// `before`. (A key is known by what it does, and may be any: it is none of these.)
fn other_values<'a, 'b>(
    text: &'b str,
    wanted: &[&'a Setting],
    before: &BTreeSet<String>,
) -> Vec<(&'a Setting, &'b str)> {
    let there = by_section(text);
    let its = |setting: &Setting| {
        let name = setting.known_by.strip_suffix('=')?;
        let is_its = |line: &&&str| line.split_once('=').is_some_and(|(own, _)| own.trim().eq_ignore_ascii_case(name));
        there.get(&setting.section.to_lowercase())?.iter().find(is_its).copied()
    };
    let new = wanted.iter().filter(|setting| !before.contains(&name_of(setting)));
    new.filter_map(|setting| Some((*setting, its(setting)?)))
        .filter(|(setting, line)| !same_value(&setting.line, line))
        .collect()
}

/// What the user is told of these in the file `name`.
fn told_of(name: &str, others: &[(&Setting, &str)]) -> String {
    let mods: BTreeSet<&str> = others.iter().map(|(setting, _)| setting.from.as_str()).collect();
    let mods: Vec<&str> = mods.into_iter().collect();
    let value = |line: &str| line.split_once('=').map_or_default(|(_, value)| value.trim().to_owned());
    let one = |(setting, line): &(&Setting, &str)| {
        format!("{} {} (yours: {})", setting.known_by.trim_end_matches('='), value(&setting.line), value(line))
    };
    let first: Vec<String> = others.iter().take(3).map(one).collect();
    let more = if others.len() > 3 { format!(" and {} more", others.len() - 3) } else { String::new() };
    format!("{} would set this in {name} otherwise: {}{more}. Yours stays.", mods.join(", "), first.join(", "))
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
    let records = [setup.generated_dir().join(FILE), profile.join(Kind::Settings.dir()).join(FILE)];
    let mut added = records.each_ref().map(|record| Added::read_or_default(record));
    let (mut mods, mut changed, mut others) = (BTreeSet::new(), Vec::new(), Vec::new());
    for (file, wanted) in each {
        for shared in real(file) {
            let its = own.iter().find(|pair| pair.real == shared).map(|pair| pair.own.clone());
            let files = &mut added[usize::from(its.is_some())].files;
            let path = its.unwrap_or(shared);
            // (a profile's by its name alone: the profile may be renamed or copied)
            let known = if path.starts_with(profile) { file.to_owned() } else { path.to_string_lossy().into_owned() };
            let Some(bytes) = missing_ok(std::fs::read(&path)).map_err(io("read", &path))? else {
                files.remove(&known); // (deleted: the one the game makes anew gets them all again)
                continue;
            };
            let Some((text, wide)) = read(&bytes) else {
                log::warn!("{}: no text Stroma can read, so the mods' lines weren't added", path.display());
                continue;
            };
            let before = files.entry(known).or_default();
            let new = missing(&text, &wanted, before);
            let name = path.file_name().map_or_default(|name| name.to_string_lossy().into_owned());
            let other = other_values(&text, &wanted, before);
            if !other.is_empty() {
                others.push(told_of(&name, &other));
            }
            // (also those that are there already: taken out later, they stay out)
            before.extend(wanted.iter().map(|setting| name_of(setting)));
            if new.is_empty() {
                continue;
            }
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
    for (added, record) in added.iter().zip(&records) {
        if *added != Added::read_or_default(record) {
            added.write(record)?;
        }
    }
    let told = (!changed.is_empty()).then(|| {
        let mods: Vec<&str> = mods.into_iter().collect();
        format!(
            "The keys and settings of {} were added to {}. What you had stays.",
            mods.join(", "),
            changed.join(" and ")
        )
    });
    Ok(told.into_iter().chain(others).collect())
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
    }

    #[test]
    fn another_value_than_the_users_is_told_once() {
        let text = "[Fog]\r\nFar = 1.0\r\nNear=2\r\nIK_A=(Action=Row)\r\n";
        let all = [
            setting("fog", "Far=1", "Far="),
            setting("Fog", "Near=5", "Near="),
            setting("Fog", "Tint=5", "Tint="),
            setting("Fog", "IK_B=(Action=Row)", "Action=Row"),
        ];
        let wanted: Vec<&Setting> = all.iter().collect();
        let others = other_values(text, &wanted, &BTreeSet::new());
        assert_eq!(others, [(&all[1], "Near=2")]);
        assert_eq!(
            told_of("a.settings", &others),
            "HUD would set this in a.settings otherwise: Near 5 (yours: 2). Yours stays."
        );
        assert!(other_values(text, &wanted, &all.iter().map(name_of).collect()).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn a_profiles_own_settings_have_a_record_of_their_own() {
        struct Keeps(&'static str);
        impl GamePlugin for Keeps {
            fn game(&self) -> &stroma_game_api::Game {
                &stroma_crimson_desert::GAME
            }
            fn profile_folders(&self) -> stroma_game_api::ProfileFolders {
                let settings = Box::leak(Box::new([self.0]));
                stroma_game_api::ProfileFolders { saves: &[], settings, optional: &[], save: None }
            }
        }
        let local = crate::desktop::known_folder("%LOCALAPPDATA%").expect("(Windows has one)");
        let tmp = tempfile::tempdir().unwrap();
        let Ok(under_local) = tmp.path().strip_prefix(&local) else { return }; // (a temp folder elsewhere)
        let file: &'static str =
            Box::leak(format!(r"%LOCALAPPDATA%\{}\Documents\input.settings", under_local.display()).into_boxed_str());
        let (game, setup) = (Keeps(file), GameSetup::at(tmp.path().join("Library")));
        let wanted = [Setting { file, ..setting("Boat", "IK_A=(Action=Row)", "Action=Row") }];
        let (shared, one, two) =
            (tmp.path().join(r"Documents\input.settings"), tmp.path().join("One"), tmp.path().join("Two"));
        let own = one.join(Kind::Settings.dir()).join("input.settings");
        for path in [&shared, &own] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "[Boat]\n").unwrap();
        }
        let has_it = |path: &Path| std::fs::read_to_string(path).unwrap().contains("Row");
        let play = |profile: &Path| add(&setup, &game, profile, &wanted).unwrap().len();
        assert_eq!((play(&one), has_it(&own), has_it(&shared)), (1, true, false));
        assert_eq!((play(&two), has_it(&shared)), (1, true), "the shared one is another file");
        // (taken out by the user, it stays out, also when the profile has another name)
        std::fs::write(&own, "[Boat]\n").unwrap();
        let renamed = tmp.path().join("Renamed");
        std::fs::rename(&one, &renamed).unwrap();
        assert_eq!(play(&renamed), 0);
        // (deleted, and made anew by the game: it gets the lines again)
        std::fs::remove_file(&shared).unwrap();
        assert_eq!(play(&two), 0);
        std::fs::write(&shared, "[Boat]\n").unwrap();
        assert_eq!((play(&two), has_it(&shared)), (1, true));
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
