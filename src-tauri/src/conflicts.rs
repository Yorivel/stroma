//! Conflicts (M4, #9): the files more than one enabled mod provides, and which mod the game gets each one from.
//!
//! The same index a launch builds (`stroma_vfs::Index`, over `session::layers`) answers it, so what this shows is
//! what the game gets. A mod's parts count as the mod: a part winning over its own mod's files is the mod's choice,
//! not a conflict. `Game Output` (what the game wrote) is a layer above every mod and is named as such.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use stroma_game_api::GamePlugin;
use stroma_vfs::Index;

use crate::error::{io, Result};
use crate::library::check::Judge;
use crate::library::load_order::LoadOrder;
use crate::library::GameSetup;

/// Between a layer's mod and its part in `session::layers`' names (`Mod > Part`); `>` can't be in a folder name.
const PART: &str = " > ";

/// One file two or more mods provide, from one mod's side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contest {
    /// The path in the game's folder.
    pub path: String,
    /// Winning: the mods it wins over (lowest priority first). Losing: the mod that wins it.
    pub mods: Vec<String>,
}

/// A mod's conflicts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModConflicts {
    /// The mod (or `Game Output`).
    pub name: String,
    /// The files it provides that other mods also provide, and it wins (the game gets its copy).
    pub wins: Vec<Contest>,
    /// The files it provides that a later mod wins.
    pub loses: Vec<Contest>,
}

/// The conflicts among the enabled mods of `order` over the game in `folder`: every mod in one, in load order, with
/// its files in the game's folder's order. Files the game's `plugin` merges are none
/// ([`shares`](GamePlugin::shares)).
pub fn find(
    setup: &GameSetup,
    order: &LoadOrder,
    folder: &Path,
    plugin: Option<&dyn GamePlugin>,
) -> Result<Vec<ModConflicts>> {
    // (a broken mod isn't in a launch)
    let (order, _) = setup.without_broken(order, Judge { plugin, game: Some(folder) });
    let layers = crate::session::layers(setup, &order);
    let index = Index::compile(folder, &layers).map_err(io("read the mods for", folder))?;
    let owner = |layer: usize| layers[layer].name.split(PART).next().unwrap_or_default().to_owned();
    // (keyed by the first layer of each mod: load order)
    let mut found: BTreeMap<usize, ModConflicts> = BTreeMap::new();
    let mut first_layer: BTreeMap<String, usize> = BTreeMap::new();
    for (at, _) in layers.iter().enumerate() {
        first_layer.entry(owner(at)).or_insert(at);
    }
    let mut entry = |name: &str, side: fn(&mut ModConflicts) -> &mut Vec<Contest>, contest: Contest| {
        let mods = found.entry(first_layer[name]);
        side(mods.or_insert_with(|| ModConflicts { name: name.to_owned(), ..ModConflicts::default() })).push(contest);
    };
    for provided in index.conflicts().filter(|f| !plugin.is_some_and(|p| p.shares(&f.path))) {
        let winner = owner(provided.winner);
        let mut losers: Vec<String> = Vec::new();
        for &l in &provided.losers {
            let name = owner(l);
            if name != winner && !losers.contains(&name) {
                losers.push(name);
            }
        }
        if losers.is_empty() {
            continue;
        }
        for loser in &losers {
            let contest = Contest { path: provided.path.clone(), mods: vec![winner.clone()] };
            entry(loser, |m| &mut m.loses, contest);
        }
        entry(&winner, |m| &mut m.wins, Contest { path: provided.path.clone(), mods: losers });
    }
    Ok(found.into_values().collect())
}

/// Where mod `name`'s copy of the game's file `path` is (its own files or a part it uses; the part last in its order
/// first, as the game gets that one): the Conflicts view's Reveal in File Explorer.
pub fn source(setup: &GameSetup, order: &LoadOrder, name: &str, path: &str) -> Option<PathBuf> {
    let layers = crate::session::layers(setup, order);
    layers.iter().rev().filter(|l| l.name.split(PART).next() == Some(name)).find_map(|l| {
        let inside = path.strip_prefix(&l.target).unwrap_or(path).trim_start_matches(['\\', '/']);
        let file = l.dir.join(inside);
        file.is_file().then_some(file)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FolderName;

    fn files(root: &Path, paths: &[&str]) {
        for path in paths {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "x").unwrap();
        }
    }

    #[test]
    fn each_mod_names_what_it_wins_and_loses_and_against_whom() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        files(&mods.join("A"), &["data\\shared.xml", "data\\a.xml", "bin64\\x.ini"]);
        files(&mods.join("B"), &["Data\\Shared.xml", "bin64\\x.ini"]);
        files(&mods.join("C"), &["data\\shared.xml"]);
        files(&mods.join("Off"), &["data\\a.xml"]);
        files(&setup.output_dir(), &["bin64\\x.ini"]);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["A", "B", "C"] {
            order.set_enabled(name, true).unwrap();
        }

        let found = find(&setup, &order, &tmp.path().join("Game"), None).unwrap();
        let names: Vec<_> = found.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["A", "B", "C", "Game Output"], "load order, an unused mod left out");
        let contest = |path: &str, mods: &[&str]| Contest {
            path: path.to_owned(),
            mods: mods.iter().map(|&m| m.to_owned()).collect(),
        };
        let [a, b, c, output] = found.as_slice() else { panic!() };
        assert_eq!(a.wins, []);
        assert_eq!(a.loses, [contest("bin64\\x.ini", &["Game Output"]), contest("data\\shared.xml", &["C"])]);
        assert_eq!(b.loses, a.loses, "spelt as the first mod spells it");
        assert_eq!(c.wins, [contest("data\\shared.xml", &["A", "B"])]);
        assert_eq!(output.wins, [contest("bin64\\x.ini", &["A", "B"])]);

        let merging = find(&setup, &order, &tmp.path().join("Game"), Some(&stroma_crimson_desert::PLUGIN)).unwrap();
        assert!(merging.iter().all(|m| m.name != "C"), "the XML is merged: {merging:?}");
    }

    #[test]
    fn a_mods_part_over_its_own_files_is_no_conflict() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        files(&mods.join("Parts"), &["x.txt", "Blue\\x.txt"]);
        std::fs::write(mods.join("Parts\\Mod.toml"), "parts = \"variants\"\n\n[[part]]\nfolder = \"Blue\"\n").unwrap();
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        order.set_enabled("Parts", true).unwrap();
        assert_eq!(find(&setup, &order, &tmp.path().join("Game"), None).unwrap(), []);
    }

    #[test]
    fn a_conflicts_file_is_found_in_the_part_the_game_gets_it_from() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        files(&mods.join("Parts"), &["x.txt", "only.txt", "Blue\\x.txt"]);
        files(&mods.join("Other"), &["Data\\Shared.xml"]);
        std::fs::write(mods.join("Parts\\Mod.toml"), "parts = \"variants\"\n\n[[part]]\nfolder = \"Blue\"\n").unwrap();
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        order.set_enabled("Parts", true).unwrap();
        order.set_enabled("Other", true).unwrap();

        assert_eq!(source(&setup, &order, "Parts", "x.txt"), Some(mods.join("Parts\\Blue\\x.txt")), "the part's copy");
        assert_eq!(source(&setup, &order, "Parts", "only.txt"), Some(mods.join("Parts\\only.txt")));
        assert!(source(&setup, &order, "Other", "data\\shared.xml").is_some(), "spelt as another mod spells it");
        assert_eq!(source(&setup, &order, "Other", "x.txt"), None, "another mod's file");
        assert_eq!(source(&setup, &order, "Gone", "x.txt"), None);
    }
}
