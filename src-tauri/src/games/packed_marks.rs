//! What a game update changed inside the game's packs (#139), for the update check (`update`). Steam's lists only name the
//! packs themselves; a mod that brings a whole packed file (a texture, a screen) undoes the update's changes there, or no
//! longer fits the game, all the same.
//!
//! Each start with mods notes a mark of the game's own copy of the files they bring (`GamePlugin::packed_marks`), in
//! `Generated\Packed Files.toml`. Once the build is another one, the marks are made again and compared.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stroma_game_api::GamePlugin;

use crate::error::Result;
use crate::files::Document;
use crate::library::GameSetup;

/// The mods that bring a file, by the file's path in the game.
pub type Brought = BTreeMap<String, BTreeSet<String>>;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct PackedFiles {
    /// The build they are of (Steam's build id).
    build: Option<String>,
    files: BTreeMap<String, Own>,
}

/// The game's own copy of a file that mods bring.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Own {
    mark: String,
    mods: BTreeSet<String>,
}

impl Document for PackedFiles {
    const HEADER: &'static str = "The game's own files, out of its packs, that your mods bring another one of: after a \
                                  game update Stroma compares\nthem to find the mods the update concerns. Safe to delete \
                                  (the next update then can't be compared).";
    const NOTES: &'static [(&'static str, &'static str)] = &[("build", "The game's build (Steam's build id).")];
}

fn file(setup: &GameSetup) -> PathBuf {
    setup.generated_dir().join("Packed Files.toml")
}

/// The game in `folder` starts with mods that bring the files `brought`: marks its own ones that aren't yet. `checked`: the
/// build the update check saw last. While that isn't this `build`, the marks of the one before are still to be compared, and
/// stay.
pub fn note(
    setup: &GameSetup,
    plugin: &dyn GamePlugin,
    folder: &Path,
    build: Option<&str>,
    checked: Option<&str>,
    brought: &Brought,
) -> Result<()> {
    let path = file(setup);
    let before = PackedFiles::read_or_default(&path);
    let same = before.build.as_deref() == build;
    if build.is_none() || (!same && before.build.is_some() && checked != build) {
        return Ok(());
    }
    let mut now = if same { before.clone() } else { PackedFiles::default() };
    now.build = build.map(str::to_owned);
    let new: Vec<String> = brought.keys().filter(|path| !now.files.contains_key(*path)).cloned().collect();
    let marks = if new.is_empty() { HashMap::new() } else { plugin.packed_marks(folder, &new)? };
    for (path, mark) in marks {
        now.files.insert(path, Own { mark, mods: BTreeSet::new() });
    }
    // (a mod that isn't played keeps what it brought; of one that is, only what it brings now counts)
    let on: BTreeSet<&String> = brought.values().flatten().collect();
    for (path, own) in &mut now.files {
        own.mods.retain(|name| !on.contains(name));
        own.mods.extend(brought.get(path).into_iter().flatten().cloned());
    }
    now.files.retain(|_, own| !own.mods.is_empty());
    if now == before || (now.files.is_empty() && before == PackedFiles::default()) {
        return Ok(());
    }
    now.write(&path)
}

/// What an update did to the marked files.
#[derive(Debug, Default)]
pub struct Changed {
    /// Those that are others now, with whether they are gone, and the mods that brought them.
    pub files: Vec<(String, bool, BTreeSet<String>)>,
    now: Option<PackedFiles>,
}

/// Compares the marked files with those of the game in `folder`, its `build` now.
pub fn changed(setup: &GameSetup, plugin: &dyn GamePlugin, folder: &Path, build: Option<&str>) -> Result<Changed> {
    let before = PackedFiles::read_or_default(&file(setup));
    if before.build.is_none() || before.build.as_deref() == build {
        return Ok(Changed::default());
    }
    let paths: Vec<String> = before.files.keys().cloned().collect();
    let marks = plugin.packed_marks(folder, &paths)?;
    let mut now = PackedFiles { build: build.map(str::to_owned), files: BTreeMap::new() };
    let mut files = Vec::new();
    for (path, own) in before.files {
        let mark = marks.get(&path);
        if mark != Some(&own.mark) {
            files.push((path.clone(), mark.is_none(), own.mods.clone()));
        }
        if let Some(mark) = mark {
            now.files.insert(path, Own { mark: mark.clone(), mods: own.mods });
        }
    }
    Ok(Changed { files, now: Some(now) })
}

impl Changed {
    /// The update was told: the marks are the new build's from now on.
    pub fn accept(self, setup: &GameSetup) -> Result<()> {
        self.now.map_or(Ok(()), |now| now.write(&file(setup)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game whose "packs" are a folder: a file's mark is its text.
    struct Packs;
    impl GamePlugin for Packs {
        fn game(&self) -> &stroma_game_api::Game {
            &stroma_crimson_desert::GAME
        }
        fn packed_marks(&self, game: &Path, paths: &[String]) -> stroma_game_api::Result<HashMap<String, String>> {
            let own = |path: &String| Some((path.clone(), std::fs::read_to_string(game.join(path)).ok()?));
            Ok(paths.iter().filter_map(own).collect())
        }
    }

    fn brought(files: &[(&str, &str)]) -> Brought {
        let mut brought = Brought::new();
        for (path, name) in files {
            brought.entry((*path).to_owned()).or_default().insert((*name).to_owned());
        }
        brought
    }

    #[test]
    fn an_update_inside_the_packs_names_the_mods_that_bring_the_files() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library"));
        let game = tmp.path().join("Game");
        let put = |files: &[(&str, &str)]| crate::testing::files(&game, files);
        put(&[("title", "1"), ("same", "1"), ("goes", "1"), ("later", "1")]);
        let mods =
            brought(&[("title", "Screens"), ("title", "Loud"), ("same", "Screens"), ("goes", "B"), ("own", "B")]);
        note(&setup, &Packs, &game, Some("7"), Some("7"), &mods).unwrap();
        assert!(changed(&setup, &Packs, &game, Some("7")).unwrap().files.is_empty(), "(the same build)");
        // (another list: what was marked stays marked)
        note(&setup, &Packs, &game, Some("7"), Some("7"), &brought(&[("later", "C"), ("same", "D")])).unwrap();

        put(&[("title", "2"), ("later", "2")]);
        std::fs::remove_file(game.join("goes")).unwrap();
        // (a start before the check: the marks to compare are kept)
        note(&setup, &Packs, &game, Some("8"), Some("7"), &brought(&[("title", "Screens")])).unwrap();
        let update = changed(&setup, &Packs, &game, Some("8")).unwrap();
        let of = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect::<BTreeSet<_>>();
        assert_eq!(
            update.files,
            [
                ("goes".to_owned(), true, of(&["B"])),
                ("later".to_owned(), false, of(&["C"])),
                ("title".to_owned(), false, of(&["Loud", "Screens"])),
            ]
        );
        update.accept(&setup).unwrap();
        assert!(changed(&setup, &Packs, &game, Some("8")).unwrap().files.is_empty(), "told once");
        put(&[("title", "3")]);
        assert_eq!(changed(&setup, &Packs, &game, Some("9")).unwrap().files.len(), 1, "compared with the last one");
    }

    #[test]
    fn a_mod_that_no_longer_brings_a_file_isnt_named() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library"));
        crate::testing::files(tmp.path(), &[("title", "1"), ("map", "1")]);
        for files in [&[("title", "Screens"), ("title", "Off"), ("map", "Screens")][..], &[("map", "Screens")]] {
            note(&setup, &Packs, tmp.path(), Some("7"), None, &brought(files)).unwrap();
        }
        let files = PackedFiles::read_or_default(&file(&setup)).files;
        assert_eq!((files["title"].mods.len(), files["map"].mods.len()), (1, 1));
        assert!(files["title"].mods.contains("Off"));
    }

    #[test]
    fn a_game_without_packs_gets_no_file() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library"));
        note(&setup, &Packs, tmp.path(), Some("7"), Some("7"), &brought(&[("own", "B")])).unwrap();
        assert!(!file(&setup).exists());
    }
}
