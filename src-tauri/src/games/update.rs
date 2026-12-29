//! The game update check (M6, #11): after Steam updated a game, the mods that replace files the update changed.
//!
//! Steam's record of the installed build ([`vanilla::expected`]: every file with its SHA-1) is kept for the build last
//! seen ([`Seen`], this PC's `User\Builds\<app id>.toml`). When the installed build is another one, the two records are
//! compared, and every mod's files (a mod with parts: each part's too, at the paths they take in the game's folder)
//! are matched against the files the update changed or removed. A mod replacing such a file whole may undo the
//! update's changes there, or no longer fit the game. The record then moves on to the new build: each update is
//! reported once (and logged). What changed inside the game's packs, which Steam's record doesn't say, comes from
//! [`packed_marks`](super::packed_marks).
//!
//! Each mod it touches also keeps a note ([`Notes`], `<Game>\Update notes.toml`) shown on its row in the mod list,
//! until its files change (the mod was updated or edited: [`stamp`]) or the user dismisses it.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::packed_marks::Changed;
use super::vanilla::{self, ManifestFile};
use crate::error::Result;
use crate::files::{hex, name_key, Document, FolderName};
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

/// The notes game updates left on mods (#11), by mod.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Notes {
    pub mods: BTreeMap<String, Note>,
}

/// A note on a mod: the update that touched files it replaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Note {
    /// The builds (Steam's build ids).
    pub from: String,
    pub to: String,
    /// The game's files it replaces that the update changed, and removed.
    #[serde(default)]
    pub changed: Vec<String>,
    #[serde(default)]
    pub gone: Vec<String>,
    /// The mod's files when the note was made ([`stamp`]): once they differ, the note goes.
    pub files: String,
}

impl Document for Notes {
    const HEADER: &'static str =
        "Notes game updates left on this game's mods: each mod here replaces files a game update changed or
removed, and the mod list says so until the mod's files change (it was updated) or you dismiss the note (the
mod's right-click menu). Safe to edit or delete.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("from", "The game's build before the update, and after it (Steam's build ids)."),
        ("changed", "The game's files this mod replaces that the update changed, and removed."),
        ("files", "A fingerprint of the mod's files when the note was made: when they change, the note goes."),
    ];
}

/// Where a game's notes are.
pub fn notes_file(setup: &GameSetup) -> PathBuf {
    setup.dir.join("Update notes.toml")
}

/// Leaves a note on each mod `update` touches (replacing an older note: the newest update is the one to look at).
fn note(setup: &GameSetup, update: &Update) -> Result<()> {
    let path = notes_file(setup);
    let mut notes = Notes::read_or_default(&path);
    for m in &update.mods {
        let Some(files) = stamp(setup, &m.name)? else { continue };
        let note = Note {
            from: update.from.clone(),
            to: update.to.clone(),
            changed: m.changed.clone(),
            gone: m.gone.clone(),
            files,
        };
        notes.mods.insert(m.name.clone(), note);
    }
    notes.write(&path)
}

/// The notes still standing, by mod: a note whose mod is gone or whose files changed since is dropped (and the file
/// saved without it).
pub fn notes(setup: &GameSetup) -> Result<BTreeMap<String, Note>> {
    let path = notes_file(setup);
    let mut notes = Notes::read_or_default(&path);
    let before = notes.mods.len();
    let mut stale = Vec::new();
    for (name, note) in &notes.mods {
        if stamp(setup, name)?.as_deref() != Some(note.files.as_str()) {
            stale.push(name.clone());
        }
    }
    for name in stale {
        log::info!("update note on {name} dropped: its files changed");
        notes.mods.remove(&name);
    }
    if notes.mods.len() != before {
        notes.write(&path)?;
    }
    Ok(notes.mods)
}

/// Dismisses mod `name`'s note (the mod's menu).
pub fn dismiss(setup: &GameSetup, name: &str) -> Result<()> {
    edit_notes(setup, |notes| notes.remove(name).is_some())
}

/// Carries mod `old`'s note over to its new name.
pub fn rename(setup: &GameSetup, old: &str, new: &str) -> Result<()> {
    edit_notes(setup, |notes| notes.remove(old).map(|note| notes.insert(new.to_owned(), note)).is_some())
}

/// Changes the notes; `change` says whether it changed any (the file is written only then).
fn edit_notes(setup: &GameSetup, change: impl FnOnce(&mut BTreeMap<String, Note>) -> bool) -> Result<()> {
    let path = notes_file(setup);
    let mut notes = Notes::read_or_default(&path);
    if change(&mut notes.mods) {
        notes.write(&path)?;
    }
    Ok(())
}

/// A fingerprint of mod `name`'s files (paths, sizes, times; its own record files left out): updating or editing the
/// mod changes it. None: the mod's folder isn't there.
pub fn stamp(setup: &GameSetup, name: &str) -> Result<Option<String>> {
    use sha1::Digest as _;
    let dir = setup.mods_dir().join(name);
    let Ok(folder) = FolderName::new(name) else { return Ok(None) };
    if !dir.is_dir() {
        return Ok(None);
    }
    let own = own_files(setup, &folder);
    let mut files: Vec<_> = vanilla::walk(&dir)?
        .into_iter()
        .filter(|(key, _)| !own.contains(key))
        .map(|(key, (_, size, modified))| (key, size, modified))
        .collect();
    files.sort();
    let mut hash = sha1::Sha1::new();
    for (key, size, modified) in files {
        hash.update(key.as_bytes());
        hash.update([0]);
        hash.update(size.to_le_bytes());
        hash.update(modified.to_le_bytes());
    }
    Ok(Some(hex(&hash.finalize())))
}

/// A mod's own record files (`Mod.toml`, its picture): no game's files.
fn own_files(setup: &GameSetup, name: &FolderName) -> Vec<String> {
    let info = setup.mod_info(name);
    [Some(mod_info::FILE.to_owned()), info.picture].into_iter().flatten().map(|f| name_key(&f)).collect()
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

/// The build that the last [`check`] saw.
pub fn checked(record: &Path) -> Option<String> {
    Seen::read_or_default(record).build
}

/// Compares the installed `build` (its files: `expected`; what is another one in its packs: `packed`) with the record at
/// `record`, leaves the notes on the mods it
/// touches ([`note`]), and moves the record on to it: only then, so that notes that couldn't be written are the next time.
/// None: the same build, or none seen before (the record starts here).
pub fn check(
    record: &Path,
    build: Option<&str>,
    expected: &HashMap<String, ManifestFile>,
    packed: Changed,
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
        Some(from) if !seen.files.is_empty() => Some(compare(from, &seen, &now, &packed, setup)?),
        _ => None,
    };
    if let Some(update) = &update {
        note(setup, update)?;
    }
    packed.accept(setup)?;
    now.write(record)?;
    Ok(update)
}

/// The update from `old` to `new`: what changed, and the mods it touches.
fn compare(from: &str, old: &Seen, new: &Seen, packed: &Changed, setup: &GameSetup) -> Result<Update> {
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
    touched.extend(packed.files.iter().map(|(path, gone, _)| (name_key(path), (path.as_str(), *gone))));
    let mut mods = Vec::new();
    for name in setup.mod_names()? {
        let dir = setup.mods_dir().join(&name);
        let info = setup.mod_info(&name);
        let parts: Vec<String> = info.parts().map_or_default(|p| p.list.iter().map(|p| name_key(&p.folder)).collect());
        let own = own_files(setup, &name);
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
        // (a packed file may lie elsewhere in the mod than in the game)
        for (path, gone, of) in &packed.files {
            if of.contains(name.as_str()) {
                (if *gone { &mut found.gone } else { &mut found.changed }).push(path.clone());
            }
        }
        if !found.changed.is_empty() || !found.gone.is_empty() {
            for list in [&mut found.changed, &mut found.gone] {
                list.sort();
                list.dedup();
            }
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

    #[test]
    fn an_update_names_the_mods_replacing_files_it_changed_or_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        crate::testing::touch(&mods.join("A"), &["Data\\Changed.xml", "data\\same.xml", "Mod.toml"]);
        crate::testing::touch(&mods.join("B"), &["new.txt"]);
        crate::testing::touch(&mods.join("Parts"), &["Blue\\data\\gone.xml"]);
        std::fs::write(mods.join("Parts\\Mod.toml"), "parts = \"variants\"\n\n[[part]]\nfolder = \"Blue\"\n").unwrap();
        let record = tmp.path().join("Builds\\1.toml");

        let old: HashMap<_, _> =
            [file("data\\changed.xml", 1), file("data\\same.xml", 2), file("data\\gone.xml", 3), file("Mod.toml", 4)]
                .into();
        assert_eq!(
            check(&record, Some("7"), &old, Changed::default(), &setup).unwrap(),
            None,
            "the first build seen: the record starts"
        );
        assert_eq!(check(&record, Some("7"), &old, Changed::default(), &setup).unwrap(), None, "the same build");

        let new: HashMap<_, _> = [file("data\\changed.xml", 9), file("data\\same.xml", 2), file("Mod.toml", 5)].into();
        let update = check(&record, Some("8"), &new, Changed::default(), &setup).unwrap().unwrap();
        assert_eq!((update.from.as_str(), update.to.as_str(), update.files), ("7", "8", 3));
        let named = |name: &str, changed: &[&str], gone: &[&str]| ModFiles {
            name: name.into(),
            changed: changed.iter().map(|&p| p.into()).collect(),
            gone: gone.iter().map(|&p| p.into()).collect(),
        };
        assert_eq!(update.mods, [named("A", &["data\\changed.xml"], &[]), named("Parts", &[], &["data\\gone.xml"])]);
        assert_eq!(check(&record, Some("8"), &new, Changed::default(), &setup).unwrap(), None, "reported once");
    }

    #[test]
    fn a_note_stays_until_the_mods_files_change_or_it_is_dismissed() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        crate::testing::touch(&mods.join("A"), &["data\\x.xml"]);
        crate::testing::touch(&mods.join("B"), &["data\\y.xml"]);
        crate::testing::touch(&mods.join("C"), &["data\\z.xml"]);
        let touched =
            |name: &str| ModFiles { name: name.into(), changed: vec!["data\\x.xml".into()], gone: Vec::new() };
        let update =
            Update { from: "7".into(), to: "8".into(), files: 1, mods: vec![touched("A"), touched("B"), touched("C")] };
        note(&setup, &update).unwrap();
        let names = |setup: &GameSetup| notes(setup).unwrap().into_keys().collect::<Vec<_>>();
        assert_eq!(names(&setup), ["A", "B", "C"]);
        assert_eq!(notes(&setup).unwrap()["A"].changed, ["data\\x.xml"]);

        std::fs::write(mods.join("A\\Mod.toml"), "version = \"2\"\n").unwrap();
        assert_eq!(names(&setup), ["A", "B", "C"], "its own record isn't the mod's files");
        std::fs::write(mods.join("A\\data\\x.xml"), "updated").unwrap();
        assert_eq!(names(&setup), ["B", "C"], "its files changed: the note went");

        dismiss(&setup, "B").unwrap();
        std::fs::rename(mods.join("C"), mods.join("D")).unwrap();
        rename(&setup, "C", "D").unwrap();
        assert_eq!(names(&setup), ["D"], "dismissed; carried over to the new name");
        std::fs::remove_dir_all(mods.join("D")).unwrap();
        assert_eq!(names(&setup), Vec::<String>::new(), "a mod gone takes its note");
    }
}
