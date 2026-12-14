//! The game update check (M6, #11): after Steam updated a game, the mods that replace files the update changed.
//!
//! Steam's record of the installed build ([`vanilla::expected`]: every file with its SHA-1) is kept for the build last
//! seen ([`Seen`], this PC's `User\Builds\<app id>.toml`). When the installed build is another one, the two records are
//! compared, and every mod's files (a mod with parts: each part's too, at the paths they take in the game's folder)
//! are matched against the files the update changed or removed. A mod replacing such a file whole may undo the
//! update's changes there, or no longer fit the game. The record then moves on to the new build: each update is
//! reported once (and logged).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::vanilla::{self, ManifestFile};
use crate::error::Result;
use crate::files::{hex, name_key, Document};
use crate::library::{mod_info, GameSetup};

/// This PC's record of the build of a game last seen: each file Steam installed, with its SHA-1.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Seen {
    /// The build (Steam's build id).
    pub build: Option<String>,
    /// Each file, as Steam spells its path, to its SHA-1 (hex).
    pub files: BTreeMap<String, String>,
}

impl Document for Seen {
    const HEADER: &'static str =
        "The files of this game's build that Stroma saw last, as Steam's record of it lists them, with each one's
SHA-1: after a game update, the two builds' files are compared to find the mods that replace files the update
changed. Safe to delete (the next update then can't be compared; the build after it can).";
    const NOTES: &'static [(&'static str, &'static str)] =
        &[("build", "The game's build (Steam's build id)."), ("files", "Each file Steam installed, with its SHA-1.")];
}

/// A mod's files that a game update changed or removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModFiles {
    /// The mod.
    pub name: String,
    /// The game's files it replaces that the update changed (as Steam spells them).
    pub changed: Vec<String>,
    /// The game's files it replaces that the update removed.
    pub gone: Vec<String>,
}

/// A game update: the builds, and the mods that replace files it changed or removed (by name).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub from: String,
    pub to: String,
    /// How many of the game's files it changed or removed.
    pub files: usize,
    pub mods: Vec<ModFiles>,
}

/// Compares the installed `build` (its files: `expected`) with the record at `record`, and moves the record on to it.
/// None: the same build, or none seen before (the record starts here).
pub fn check(
    record: &Path,
    build: Option<&str>,
    expected: &HashMap<String, ManifestFile>,
    setup: &GameSetup,
) -> Result<Option<Update>> {
    let seen = Seen::read_or_default(record);
    if build.is_none() || seen.build.as_deref() == build {
        return Ok(None);
    }
    let now = Seen {
        build: build.map(str::to_owned),
        files: expected.values().map(|f| (f.path.clone(), hex(&f.sha1))).collect(),
    };
    let update = match &seen.build {
        Some(from) if !seen.files.is_empty() => Some(compare(from, &seen, &now, setup)?),
        _ => None,
    };
    now.write(record)?;
    Ok(update)
}

/// The update from `old` to `new`: what changed, and the mods it touches.
fn compare(from: &str, old: &Seen, new: &Seen, setup: &GameSetup) -> Result<Update> {
    let new_files: HashMap<String, &String> = new.files.iter().map(|(p, h)| (name_key(p), h)).collect();
    // (game path key -> (as Steam spelt it, removed))
    let mut touched: HashMap<String, (&str, bool)> = HashMap::new();
    for (path, hash) in &old.files {
        let key = name_key(path);
        match new_files.get(&key) {
            Some(&now) if now == hash => {}
            now => _ = touched.insert(key, (path, now.is_none())),
        }
    }
    let mut mods = Vec::new();
    for name in setup.mod_names()? {
        let dir = setup.mods_dir().join(&name);
        let info = setup.mod_info(&name);
        let parts: Vec<String> = info.parts().map_or_default(|p| p.list.iter().map(|p| name_key(&p.folder)).collect());
        let own = [Some(mod_info::FILE.to_owned()), info.picture.clone()].into_iter().flatten().map(|f| name_key(&f));
        let own: Vec<String> = own.collect();
        let mut found = ModFiles { name: name.to_string(), changed: Vec::new(), gone: Vec::new() };
        for key in vanilla::walk(&dir)?.into_keys() {
            // (a part's files take their paths inside the part's folder; the mod's own record files are no game's)
            let game_key = match key.split_once('\\') {
                Some((top, rest)) if parts.iter().any(|p| *p == top) => rest.to_owned(),
                _ if own.contains(&key) => continue,
                _ => key,
            };
            if let Some(&(path, removed)) = touched.get(&game_key) {
                let list = if removed { &mut found.gone } else { &mut found.changed };
                if !list.iter().any(|p| p == path) {
                    list.push(path.to_owned());
                }
            }
        }
        if !found.changed.is_empty() || !found.gone.is_empty() {
            found.changed.sort();
            found.gone.sort();
            mods.push(found);
        }
    }
    Ok(Update { from: from.to_owned(), to: new.build.clone().unwrap_or_default(), files: touched.len(), mods })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, hash: u8) -> (String, ManifestFile) {
        let file = ManifestFile { path: path.into(), size: 1, sha1: [hash; 20], user_config: false };
        (name_key(path), file)
    }

    fn write(root: &Path, paths: &[&str]) {
        for path in paths {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "x").unwrap();
        }
    }

    #[test]
    fn an_update_names_the_mods_replacing_files_it_changed_or_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        write(&mods.join("A"), &["Data\\Changed.xml", "data\\same.xml", "Mod.toml"]);
        write(&mods.join("B"), &["new.txt"]);
        write(&mods.join("Parts"), &["Blue\\data\\gone.xml"]);
        std::fs::write(mods.join("Parts\\Mod.toml"), "parts = \"variants\"\n\n[[part]]\nfolder = \"Blue\"\n").unwrap();
        let record = tmp.path().join("Builds\\1.toml");

        let old: HashMap<_, _> =
            [file("data\\changed.xml", 1), file("data\\same.xml", 2), file("data\\gone.xml", 3), file("Mod.toml", 4)]
                .into();
        assert_eq!(check(&record, Some("7"), &old, &setup).unwrap(), None, "the first build seen: the record starts");
        assert_eq!(check(&record, Some("7"), &old, &setup).unwrap(), None, "the same build");

        let new: HashMap<_, _> = [file("data\\changed.xml", 9), file("data\\same.xml", 2), file("Mod.toml", 5)].into();
        let update = check(&record, Some("8"), &new, &setup).unwrap().unwrap();
        assert_eq!((update.from.as_str(), update.to.as_str(), update.files), ("7", "8", 3));
        let named = |name: &str, changed: &[&str], gone: &[&str]| ModFiles {
            name: name.into(),
            changed: changed.iter().map(|&p| p.into()).collect(),
            gone: gone.iter().map(|&p| p.into()).collect(),
        };
        assert_eq!(update.mods, [named("A", &["data\\changed.xml"], &[]), named("Parts", &[], &["data\\gone.xml"])]);
        assert_eq!(check(&record, Some("8"), &new, &setup).unwrap(), None, "reported once");
    }
}
