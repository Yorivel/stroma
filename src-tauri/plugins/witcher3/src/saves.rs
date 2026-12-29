//! The game's own list of the mods a save was made with: beside each save (`<name>.sav`) lies a `<name>.json` that names the
//! folders in `Mods` that were on. It names them in small letters, and puts [`TOOLKIT`] before one made with the game's
//! toolkit. DLC folders and versions aren't in it.
//!
//! The file isn't JSON to a strict reader: every mod is under the same name in one table. Only the names are looked for.

use std::path::Path;

use crate::order::MERGED;

/// What the game puts before the name of a mod made with its toolkit.
const TOOLKIT: &str = "redkit_";
/// (that of 100 mods has 17 KB)
const MOST: u64 = 4 << 20;

/// The folders of the mods the save `save` was made with, as `Mods\<name>`; none when it doesn't say.
pub fn mods(save: &Path) -> Option<Vec<String>> {
    let list = save.with_extension("json");
    if std::fs::metadata(&list).ok()?.len() > MOST {
        return None;
    }
    named(&String::from_utf8_lossy(&std::fs::read(&list).ok()?))
}

fn named(text: &str) -> Option<Vec<String>> {
    let (_, list) = text.split_once("\"modsList\"")?;
    let names = list.split("\"modName\"").skip(1).filter_map(|rest| {
        let name = rest.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?.split('"').next()?;
        Some(name.strip_prefix(TOOLKIT).unwrap_or(name))
    });
    // (Stroma's own merges are made anew for each start: no mod to miss)
    let names = names.filter(|name| !name.is_empty() && !name.eq_ignore_ascii_case(MERGED));
    Some(names.map(|name| format!(r"Mods\{name}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_mods_beside_a_save() {
        let dir = tempfile::tempdir().unwrap();
        let save = dir.path().join("QuickSave_1.sav");
        assert_eq!(mods(&save), None);
        let list = r#"{ "saveMetadata": { "modsMetadata": { "numMods": 3, "modsList": {
            "mod": { "modName": "moda", "modID": -1 },
            "mod": { "modName": "redkit_modb", "modID": -1 },
            "mod": { "modName": "mod0000_stromamerged", "modID": -1 } } } } }"#;
        std::fs::write(dir.path().join("QuickSave_1.json"), list).unwrap();
        assert_eq!(mods(&save), Some(vec![r"Mods\moda".to_owned(), r"Mods\modb".to_owned()]));
        std::fs::write(dir.path().join("QuickSave_1.json"), r#"{ "modsList": { "mod": { "modName": "mo"#).unwrap();
        assert_eq!(mods(&save), Some(vec![r"Mods\mo".to_owned()]), "(cut off)");
        std::fs::write(dir.path().join("QuickSave_1.json"), "{}").unwrap();
        assert_eq!(mods(&save), None);
    }
}
