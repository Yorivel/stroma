//! Lines that mods want in the game's settings, their keys most of all (`input.settings`), and what their menus start with
//! (`dx12user.settings`): brought as a text beside the mod (`input.settings.part.txt`, `add_to_input.settings`) for the user to
//! paste. The core puts in what isn't there yet ([`stroma_game_api::Making::settings`]).

use std::collections::BTreeMap;
use std::path::Path;

use stroma_game_api::{mod_of, ModCopy, ModFile, Setting};

use stroma_game_api::text::text_of;

const KEYS: &str = r"%DOCUMENTS%\The Witcher 3\input.settings";
const MENUS: &str = r"%DOCUMENTS%\The Witcher 3\dx12user.settings";

/// A mod's keys with more lines than this are a whole file, not lines to add (the game's own has some 3000, the most that a mod
/// adds is some 200).
const WHOLE_KEYS: usize = 1000;
/// The same for what the menus start with (some 900, and some 100).
const WHOLE_MENUS: usize = 400;

/// The settings file whose lines a mod's file of this name has.
pub fn target(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    let is_text = [".settings", ".txt", ".ini"].iter().any(|end| name.ends_with(end));
    let of = [("input.settings", KEYS), ("user.settings", MENUS)];
    of.into_iter().find(|(part, _)| is_text && name.contains(part)).map(|(_, file)| file)
}

/// What a line is known by: a key by what it does, as the user may have it on another one; the rest by its name.
fn known_by(line: &str, file: &str) -> Option<String> {
    let (name, value) = line.split_once('=')?;
    if file == KEYS {
        let action = value.split_once("Action=")?.1.split([',', ')']).next()?.trim();
        return (!action.is_empty()).then(|| format!("Action={action}"));
    }
    Some(format!("{}=", name.trim_end()))
}

/// The lines the mods' `files` bring. Where several mods say one thing, those of the one that wins; where a mod's own files do,
/// keyboards of two countries for example, those of the first. And what to tell the user of files that are whole ones, made to replace theirs.
pub fn wanted(files: &[ModFile]) -> (Vec<Setting>, Vec<String>) {
    let (mut all, mut whole): (Vec<Setting>, Vec<String>) = (Vec::new(), Vec::new());
    // (whose each thing is, and the file it is said in)
    let mut said_in: BTreeMap<(&str, String, String), (&ModCopy, &str)> = BTreeMap::new();
    for file in files {
        let Some(copy) = file.copies.last() else { continue };
        let name = Path::new(file.path).file_name().map_or_default(|name| name.to_string_lossy());
        let Some(target) = target(&name) else { continue };
        let Ok(bytes) = std::fs::read(&copy.source) else { continue }; // (the mod works without)
        let text = text_of(&bytes);
        if text.lines().count() > if target == KEYS { WHOLE_KEYS } else { WHOLE_MENUS } {
            whole.push(format!(
                "{} brings a whole {name} to replace yours. Stroma only adds what is new in it, so your own settings stay. To \
                 use all of it, copy it over the one in Documents\\The Witcher 3.",
                mod_of(copy.from)
            ));
        }
        let mut section = String::new();
        for line in text.lines().map(str::trim) {
            if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
                name.0.trim().clone_into(&mut section);
                continue;
            }
            if section.is_empty() || line.starts_with([';', '#', '/']) {
                continue;
            }
            let Some(known_by) = known_by(line, target) else { continue };
            let from = mod_of(copy.from).to_owned();
            let said =
                said_in.entry((target, section.to_lowercase(), known_by.to_lowercase())).or_insert((copy, file.path));
            if wins(copy, said.0) {
                *said = (copy, file.path);
                all.retain(|other: &Setting| {
                    other.file != target
                        || !other.section.eq_ignore_ascii_case(&section)
                        || !other.known_by.eq_ignore_ascii_case(&known_by)
                });
            }
            let is_its = said.0.order == copy.order && said.1 == file.path;
            let new = Setting { file: target, section: section.clone(), line: line.to_owned(), known_by, from };
            if is_its && !all.contains(&new) {
                all.push(new);
            }
        }
    }
    (all, whole)
}

/// Whether `one` wins over `other`, another mod's: by a rule of the user's, else the later one.
fn wins(one: &ModCopy, other: &ModCopy) -> bool {
    one.order != other.order
        && (one.over.contains(&other.order) || one.order > other.order && !other.over.contains(&one.order))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_two_mods_the_one_that_wins_says_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let put = |name: &str, text: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        let one = put("1", "[Boat]\nIK_A=(Action=Row)\nIK_B=(Action=Own)\n");
        let two = put("2", "[boat]\nIK_X=(Action=Row)\nIK_Pad_X=(Action=Row)\n");
        let lines = |rule: &[usize]| {
            let file = |path, order, over, source: &Path| ModFile {
                path,
                copies: vec![ModCopy { order, from: "A", source: source.to_owned(), over }],
            };
            let files = [
                file(r"Mods\modA\input.settings.txt", 0, rule, &one),
                file(r"Mods\modB\input.settings.txt", 1, &[], &two),
            ];
            wanted(&files).0.into_iter().map(|setting| setting.line).collect::<Vec<_>>()
        };
        assert_eq!(lines(&[]), ["IK_B=(Action=Own)", "IK_X=(Action=Row)", "IK_Pad_X=(Action=Row)"]);
        assert_eq!(lines(&[1]), ["IK_A=(Action=Row)", "IK_B=(Action=Own)"], "the user's rule");
    }

    #[test]
    fn a_mods_lines_are_read_by_section() {
        let dir = tempfile::tempdir().unwrap();
        let put = |name: &str, text: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        let keys = "Paste this:\r\nIK_A=(Action=Lost)\r\n[Boat]\r\nIK_F2=(Action=Markers)\r\n; IK_F3=(Action=No)\r\n\
                    IK_Pad_Y=(Action=Markers,State=Duration)\r\n";
        let one = put("1", keys);
        let two = put("2", "[Boat]\nIK_F9=(Action=Markers)\n[Horse]\nIK_F9=(Action=Markers)\n");
        let menus = put("3", "[hud]\nfade = 3\nnothing\n");
        let file = |path, source| ModFile { path, copies: vec![ModCopy { order: 0, from: "HUD", source, over: &[] }] };
        let files = [
            file(r"Mods\modA\input.settings.part.txt", one),
            file(r"Mods\modA\input.settings.qwertz.txt", two),
            file(r"Mods\modA\dx12user.settings.part.txt", menus.clone()),
            file(r"Mods\modA\input.settings.png", menus),
        ];
        let (found, whole) = wanted(&files);
        assert_eq!(whole, Vec::<String>::new());
        let shown: Vec<_> = found.iter().map(|s| (s.section.as_str(), s.line.as_str(), s.known_by.as_str())).collect();
        assert_eq!(
            shown,
            [
                ("Boat", "IK_F2=(Action=Markers)", "Action=Markers"),
                ("Boat", "IK_Pad_Y=(Action=Markers,State=Duration)", "Action=Markers"),
                ("Horse", "IK_F9=(Action=Markers)", "Action=Markers"),
                ("hud", "fade = 3", "fade="),
            ]
        );
        assert_eq!((found[0].file, found[3].file), (KEYS, MENUS));
        let all = put("4", &"[Boat]\nIK_F2=(Action=Markers)\n".repeat(WHOLE_KEYS));
        let (found, whole) = wanted(&[file(r"Mods\modA\input.settings", all)]);
        assert_eq!((found.len(), whole.len()), (1, 1));
        assert!(whole[0].starts_with("HUD brings a whole input.settings to replace yours."), "{whole:?}");
    }
}
