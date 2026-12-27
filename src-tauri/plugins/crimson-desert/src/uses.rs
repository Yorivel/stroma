//! What the game does with each of a mod's files ([`stroma_game_api::GamePlugin::uses`]): the same places and kinds
//! [`make`](crate::make) goes by. Only what is surely of no use says so: a mod without one useful file is left out of
//! launches.

use std::path::Path;

use stroma_game_api::{is_document, is_leftover, Use};

use crate::dmm::GAME_ROOTS;
use crate::make::{extension, has_place, is_page, is_xml, read};
use crate::packs;
use crate::partial::{self, Changed};
use crate::place::{self, Place};
use crate::xml::Doc;

/// What the game does with a mod's `file` at `path`; `game` is its folder, when known.
pub fn uses(path: &str, file: &Path, game: Option<&Path>) -> Use {
    if is_leftover(path) {
        return Use::Nothing;
    }
    let end = extension(path);
    let place = place::of(path);
    match (place, path.split_once('\\')) {
        (Place::GameFolder, _) => Use::Used,
        (Place::Document, _) => Use::Nothing,
        _ if ["zip", "7z", "rar"].contains(&end.as_str()) => Use::Elsewhere,
        (Place::Packed, None) => Use::Used, // (`paconfig.txt`)
        (Place::Packed | Place::Unready, Some((top, _))) => {
            if path.eq_ignore_ascii_case(place::PACK_LIST) {
                Use::Broken("is the list of the game's packs as one version of the game had it".into())
            } else if ["paz", "pamt"].contains(&end.as_str()) {
                Use::Broken(prebuilt(&end, file).into())
            } else if !is_top(top, game) {
                if is_document(path) {
                    Use::Nothing
                } else {
                    Use::Elsewhere
                }
            } else {
                content(path, &end, file, game)
            }
        }
        (Place::Unready, None) => {
            if end == "json" {
                return json(file, game);
            }
            let Some(game) = game else { return Use::Used };
            // (its folder is found by its name: the packs are asked for all the files beside it at once)
            let beside: Vec<String> = file
                .parent()
                .and_then(|dir| std::fs::read_dir(dir).ok())
                .map_or_default(|dir| dir.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect());
            match has_place(game, &path.to_ascii_lowercase(), &beside) {
                Ok(false) => Use::Elsewhere,
                Ok(true) => content(path, &end, file, Some(game)),
                Err(_) => Use::Used, // (the packs can't be read: the launch says why)
            }
        }
    }
}

/// Whether the packs have a folder `top` at their top. (A game update may bring one [`GAME_ROOTS`] doesn't have.)
fn is_top(top: &str, game: Option<&Path>) -> bool {
    let top = top.to_ascii_lowercase();
    GAME_ROOTS.contains(&top.as_str())
        || game.is_some_and(|game| packs::kinds(game).map_or(true, |k| k.tops.contains(&top)))
}

/// Why nothing can use a file of a prebuilt pack that is still one (`prebuilt.rs` unpacks them at the install).
fn prebuilt(end: &str, file: &Path) -> &'static str {
    if end == "paz" && !file.with_file_name("0.pamt").is_file() {
        "is one of the game's own packs, changed: a copy made for one version of the game, which no other can read"
    } else {
        "is a prebuilt pack that isn't unpacked. Installing the mod again does that, unless the pack is damaged or laid \
         out in a way Stroma doesn't know"
    }
}

/// Whether a file with this extension is a table as the game had them before version 2, which split them anew and named
/// them otherwise.
fn is_old_table(end: &str, game: Option<&Path>) -> bool {
    let is_gone = |game| packs::kinds(game).is_ok_and(|kinds| !kinds.extensions.contains(end));
    ["pabgb", "pabgh"].contains(&end) && game.is_some_and(is_gone)
}

/// Whether what is in a file that is in its place can be used.
fn content(path: &str, end: &str, file: &Path, game: Option<&Path>) -> Use {
    if is_old_table(end, game) {
        return Use::Broken("is a table of an older version of the game, which the game no longer reads".into());
    }
    let partial = ["merge", "patch"].contains(&end);
    let target = if partial { &path[..path.len() - end.len() - 1] } else { path };
    if partial && is_page(target) && end == "merge" {
        return Use::Broken(
            "changes a page of the interface as a .merge file, and those can only be .patch files".into(),
        );
    }
    if partial && extension(target) != "css" && !is_xml(target) && !is_page(target) {
        return Use::Broken(format!(
            "changes a {} file, and only the game's XML files, style sheets and pages can be changed this way",
            extension(target)
        ));
    }
    if !is_xml(target) {
        return Use::Used;
    }
    match read(file).map(|bytes| Doc::parse(&bytes)) {
        Ok(Err(why)) => Use::Broken(format!("isn't written as XML ({why})")),
        _ => Use::Used,
    }
}

/// A JSON file at a mod's top: changes to the game's files, or a file of the mod's own.
fn json(file: &Path, game: Option<&Path>) -> Use {
    let Ok(bytes) = read(file) else { return Use::Used };
    match partial::read_json(&bytes).map(|json| partial::changed(&json)) {
        None => Use::Broken("isn't written as JSON".into()),
        Some(None) => Use::Nothing,
        // (by their bytes; changes that name a table's fields find them in the new ones)
        Some(Some(Changed { bytes: files, tables }))
            if tables.is_empty() && !files.is_empty() && files.iter().all(|f| is_old_table(&extension(f), game)) =>
        {
            Use::Broken(format!(
                "changes the bytes of {}, a table of an older version of the game, which the game no longer reads",
                files[0].rsplit(['/', '\\']).next().unwrap_or(&files[0])
            ))
        }
        Some(_) => Use::Used,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_file_has_its_use() {
        let dir = tempfile::tempdir().unwrap();
        let asked = |path: &str, text: &str| {
            let file = dir.path().join("file");
            std::fs::write(&file, text).unwrap();
            uses(path, &file, None)
        };
        let broken = |u: Use| matches!(u, Use::Broken(_));
        for (path, text) in [
            (r"bin64\x.asi", ""),
            (r"ui\x.css", ""),
            (r"UI\x.xml", "<a/>"),
            (r"ui\x.xml.merge", "<a b=\"1\"/>"),
            (r"ui\x.html.patch", "<xml-patch/>"),
            (r"ui\x.thtml.patch", "<xml-patch/>"),
            ("x.json", r#"{"patches":[{"game_file":"a/b.c"}]}"#),
        ] {
            assert_eq!(asked(path, text), Use::Used, "{path}");
        }
        assert_eq!(asked("README.md", ""), Use::Nothing);
        assert_eq!(asked("settings.json", "{}"), Use::Nothing);
        assert_eq!(asked(r"fomod\ModuleConfig.xml", "<a/>"), Use::Nothing);
        assert!(broken(asked("x.json", "{ oops")));
        assert!(broken(asked(r"ui\x.xml", "<a")));
        assert!(broken(asked(r"ui\x.dds.merge", "")));
        assert!(broken(asked(r"ui\x.html.merge", "")));
        for pack in [r"0036\0.paz", r"meta\0.papgt", r"dlc\dlc_01\0020\0.pamt"] {
            assert!(broken(asked(pack, "")), "{pack}");
        }
    }

    #[test]
    fn changes_to_the_bytes_of_an_old_table_are_of_no_use() {
        let dir = tempfile::tempdir().unwrap();
        crate::packs::tests::group(&dir.path().join("0000"), &[("ui/deep/y.css", b"y", 0)]);
        let asked = |text: &str| {
            let file = dir.path().join("x.json");
            std::fs::write(&file, text).unwrap();
            uses("x.json", &file, Some(dir.path()))
        };
        let old = r#"{"game_file":"gamedata/skill.pabgb"}"#;
        let Use::Broken(why) = asked(&format!(r#"{{"patches":[{old}]}}"#)) else { panic!("(used)") };
        assert!(why.contains(" skill.pabgb"), "{why}");
        assert_eq!(asked(&format!(r#"{{"patches":[{old},{{"game_file":"ui/deep/y.css"}}]}}"#)), Use::Used);
        assert_eq!(asked(r#"{"format":3,"targets":[{"file":"skill.pabgb"}]}"#), Use::Used);
    }

    #[test]
    fn a_folder_the_packs_dont_have_is_the_wrong_place() {
        let dir = tempfile::tempdir().unwrap();
        crate::packs::tests::group(&dir.path().join("0000"), &[("new/a/x.css", b"x", 0), ("ui/deep/y.css", b"y", 0)]);
        let at = |path: &str| {
            let file = dir.path().join("Mod").join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, "").unwrap();
            uses(path, &file, Some(dir.path()))
        };
        assert!(matches!(at(r"gamedata\iteminfo.pabgb"), Use::Broken(_)), "the packs have no such tables now");
        assert_eq!(at(r"new\b.css"), Use::Used, "the packs have a folder this version doesn't know");
        assert_eq!(at(r"Cool Sword\bin64\x.asi"), Use::Elsewhere);
        assert_eq!(at(r"Screenshots\x.png"), Use::Nothing);
        assert_eq!(at("y.css"), Use::Used, "its folder is found by its name");
        assert_eq!(at("z.css"), Use::Elsewhere);
    }
}
