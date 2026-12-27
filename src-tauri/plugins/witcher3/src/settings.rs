//! Lines that mods want in the game's settings, their keys most of all (`input.settings`), and what their menus start with
//! (`dx12user.settings`): brought as a text beside the mod (`input.settings.part.txt`, `add_to_input.settings`) for the user to
//! paste. The core puts in what isn't there yet ([`stroma_game_api::Making::settings`]).

use std::collections::BTreeMap;
use std::path::Path;

use stroma_game_api::{mod_of, ModFile, Setting};

use crate::merge::text_of;

const KEYS: &str = r"%DOCUMENTS%\The Witcher 3\input.settings";
const MENUS: &str = r"%DOCUMENTS%\The Witcher 3\dx12user.settings";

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

/// The lines the mods' `files` bring, each once per mod. (Of a mod's own files that say one thing twice, keyboards of two
/// countries for example, the first counts.)
pub fn wanted(files: &[ModFile]) -> Vec<Setting> {
    let mut all: Vec<Setting> = Vec::new();
    let mut said_in: BTreeMap<(String, String, String), &str> = BTreeMap::new();
    for file in files {
        let Some(copy) = file.copies.last() else { continue };
        let name = Path::new(file.path).file_name().map_or_default(|name| name.to_string_lossy());
        let Some(target) = target(&name) else { continue };
        let Ok(bytes) = std::fs::read(&copy.source) else { continue }; // (the mod works without)
        let mut section = String::new();
        for line in text_of(&bytes).lines().map(str::trim) {
            if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
                name.0.trim().clone_into(&mut section);
                continue;
            }
            if section.is_empty() || line.starts_with([';', '#', '/']) {
                continue;
            }
            let Some(known_by) = known_by(line, target) else { continue };
            let from = mod_of(copy.from).to_owned();
            let first = *said_in.entry((from.clone(), section.clone(), known_by.clone())).or_insert(file.path);
            let new = Setting { file: target, section: section.clone(), line: line.to_owned(), known_by, from };
            if first == file.path && !all.contains(&new) {
                all.push(new);
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use stroma_game_api::ModCopy;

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
        let found = wanted(&files);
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
    }
}
