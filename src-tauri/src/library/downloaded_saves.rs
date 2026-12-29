//! Saved games from an archive (#91): recognised by what the game's description says of its saves ([`SaveForm`]), and
//! put into a profile's own saves only, never among those the game reads without Stroma (the user, 2026-12-26). Each
//! gets a name that is free there, so none of the profile's is ever replaced.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use stroma_game_api::{GamePlugin, SaveForm};

use super::mod_files::{self, FileView};
use crate::error::{io, Error, Result};
use crate::files;
use crate::profile_folders::{self, Item, Kind};

/// Where saves are copied to before they get their place: in the profile, beside its saves.
const ADDING: &str = "Saves.adding";

/// A saved game in an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Its folder, or its files (those of one name go together), as paths in the archive's files.
    paths: Vec<String>,
    /// The name it has, without the ending of a file.
    name: String,
    /// What its files' names go on with; empty for a folder.
    endings: Vec<String>,
}

/// The saved games among an archive's `files`, by the form the game's saves have.
pub fn among(form: SaveForm, files: &[FileView]) -> Vec<Found> {
    let split = |path: &str| {
        let (dir, name) = path.rsplit_once('\\').unwrap_or(("", path));
        (dir.to_owned(), name.to_owned())
    };
    let plain = files.iter().filter(|f| !f.dir).map(|f| &f.path);
    match form {
        SaveForm::Folder { with, unnamed } => {
            let dirs =
                plain.map(|path| split(path)).filter(|(_, name)| files::same_name(name, with)).map(|(dir, _)| dir);
            let name = |dir: &str| if dir.is_empty() { unnamed.to_owned() } else { split(dir).1 };
            dirs.map(|dir| Found { name: name(&dir), paths: vec![dir], endings: vec![String::new()] }).collect()
        }
        SaveForm::Files(kinds) => {
            // (Skyrim's script extender keeps a file of its own beside each save: they go together)
            let mut saves: BTreeMap<String, Found> = BTreeMap::new();
            for path in plain {
                let name = split(path).1;
                let ending = |kind: &&str| name.len() > kind.len() && name.to_ascii_lowercase().ends_with(*kind);
                let Some(kind) = kinds.iter().find(|kind| ending(kind)) else { continue };
                let (stem, ending) = name.split_at(name.len() - kind.len());
                let key = path[..path.len() - kind.len()].to_lowercase();
                let new = || Found { paths: Vec::new(), name: stem.to_owned(), endings: Vec::new() };
                let save = saves.entry(key).or_insert_with(new);
                save.paths.push(path.clone());
                save.endings.push(ending.to_owned());
            }
            // (what only goes along with a save isn't one)
            let main =
                |save: &Found| save.endings.iter().any(|e| kinds.first().is_some_and(|k| e.eq_ignore_ascii_case(k)));
            saves.into_values().filter(main).collect()
        }
    }
}

/// The saved games among an archive's `files` when there is nothing else but documents and what goes along with a save (a
/// copy the game made of it): else none, as it is a mod too.
pub fn only(form: SaveForm, files: &[FileView]) -> Vec<Found> {
    let found = among(form, files);
    let of_a_save = |path: &str| {
        let path = path.to_lowercase();
        found.iter().flat_map(|save| &save.paths).any(|save| {
            let rest = path.strip_prefix(&*save.to_lowercase());
            rest.is_some_and(|rest| save.is_empty() || rest.is_empty() || rest.starts_with(['\\', '.']))
        })
    };
    let known = |path: &str| stroma_game_api::is_document(path) || of_a_save(path);
    if files.iter().filter(|f| !f.dir).all(|f| known(&f.path)) {
        found
    } else {
        Vec::new()
    }
}

/// What came of adding saves: the names they have in the profile, and those it has already just so.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub new: Vec<String>,
    pub there: Vec<String>,
}

/// Copies the saves `found` in the files at `from` into the own saves of the profile at `profile`.
///
/// # Errors
/// The profile has no saves of its own, the game has no place for them yet, or a file can't be copied: none is added then
/// but those before it.
pub fn add(plugin: &dyn GamePlugin, profile: &Path, from: &Path, found: &[Found]) -> Result<Added> {
    let refused = |reason: &str| Error::refused("Save", found.first().map_or_default(|f| f.name.clone()), reason);
    if !profile_folders::has(profile, Kind::Saves) {
        return Err(refused("the profile has no saves of its own"));
    }
    let into = place(plugin, profile)
        .ok_or_else(|| refused("the game hasn't made the folder for its saves yet: start it once, up to its menu"))?;
    files::create_dirs(Some(&into))?;
    let adding = profile.join(ADDING);
    files::missing_ok(std::fs::remove_dir_all(&adding)).map_err(io("remove", &adding))?;
    let added = found.iter().try_fold(Added::default(), |mut added, save| {
        match save.add(from, &into, &adding)? {
            (name, true) => added.new.push(name),
            (name, false) => added.there.push(name),
        }
        Ok(added)
    });
    if let Err(e) = files::missing_ok(std::fs::remove_dir_all(&adding)) {
        log::warn!("{}", io("remove", &adding)(e));
    }
    added
}

/// The folder of the profile's own saves a new one goes to: with several accounts, the one played last. None: the game
/// hasn't made its folder for them yet.
pub fn place(plugin: &dyn GamePlugin, profile: &Path) -> Option<PathBuf> {
    let pairs = profile_folders::pairs(plugin, Kind::Saves, profile).into_iter().filter(|pair| !pair.file);
    let played = |dir: &Path| {
        let saves = std::fs::read_dir(dir).into_iter().flatten().flatten();
        saves.filter_map(|save| save.metadata().ok()?.modified().ok()).max()
    };
    pairs.max_by_key(|pair| played(&pair.own).max(played(&pair.real))).map(|pair| pair.own)
}

impl Found {
    /// Its names on the disk when it is called `name`, one for each of its paths.
    fn named(&self, name: &str) -> Vec<String> {
        self.endings.iter().map(|ending| format!("{name}{ending}")).collect()
    }

    /// Whether what is called `name` in `into` is this save, file by file.
    pub(super) fn is(&self, from: &Path, into: &Path, name: &str) -> Result<bool> {
        for (path, name) in self.paths.iter().zip(self.named(name)) {
            if !same(&at(from, path)?, &into.join(name))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The save `item` of a save folder, when it has the form the game's saves have.
    pub(super) fn of(form: SaveForm, item: &Item) -> Option<Self> {
        let main = match form {
            SaveForm::Files(kinds) => {
                let kind = kinds.first().filter(|kind| item.name.to_ascii_lowercase().ends_with(*kind))?;
                (!item.folder).then(|| item.name.len() - kind.len())?
            }
            SaveForm::Folder { with, .. } => item.path.join(with).is_file().then_some(item.name.len())?,
        };
        let (name, ending) = item.name.split_at_checked(main)?;
        let mut found = Self { paths: vec![item.name.clone()], name: name.into(), endings: vec![ending.into()] };
        for part in &item.parts {
            found.endings.push(format!(".{}", part.extension()?.to_string_lossy()));
            found.paths.push(part.file_name()?.to_string_lossy().into_owned());
        }
        Some(found)
    }

    /// Copies it into `into`, by way of `adding`: what it is called there, and whether it is new.
    pub(super) fn add(&self, from: &Path, into: &Path, adding: &Path) -> Result<(String, bool)> {
        let free = |name: &str| self.named(name).iter().all(|n| std::fs::symlink_metadata(into.join(n)).is_err());
        let mut name = self.name.clone();
        while !free(&name) {
            if self.is(from, into, &name)? {
                return Ok((name, false));
            }
            name = next(&name, self.endings[0].is_empty());
        }
        std::fs::create_dir_all(adding).map_err(io("create", adding))?;
        let names = self.named(&name);
        for (path, name) in self.paths.iter().zip(&names) {
            let (source, to) = (at(from, path)?, adding.join(name));
            if source.is_dir() {
                files::copy_dir(&source, &to)?;
            } else {
                std::fs::copy(&source, &to).map_err(io("copy", &source))?;
            }
        }
        // (whole before the game can see it, the save itself last)
        for name in names.iter().rev() {
            files::rename(&adding.join(name), &into.join(name)).map_err(io("move into place", into.join(name)))?;
        }
        Ok((name, true))
    }
}

/// `path` among the archive's files at `from`; the files' own folder for none.
fn at(from: &Path, path: &str) -> Result<PathBuf> {
    if path.is_empty() {
        return Ok(from.to_owned());
    }
    Ok(from.join(mod_files::inside(path)?))
}

/// The name to try after `name`: a folder's number is its slot, so the next one (`slot100`, `slot101`); else a number
/// behind it.
fn next(name: &str, folder: bool) -> String {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let slot = Some(&name[stem.len()..])
        .filter(|n| folder && !n.is_empty())
        .and_then(|n| Some((n.len(), n.parse::<u64>().ok()?)));
    if let Some((width, n)) = slot {
        return format!("{stem}{:0width$}", n.saturating_add(1));
    }
    let (plain, n) = name
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" ("))
        .and_then(|(plain, n)| Some((plain, n.parse::<u64>().ok()?)))
        .unwrap_or((name, 1));
    format!("{plain} ({})", n.saturating_add(1))
}

/// Whether two files, or all in two folders, are the same.
pub(super) fn same(one: &Path, other: &Path) -> Result<bool> {
    if !one.is_dir() {
        return Ok(files::same_file(one, other));
    }
    if !other.is_dir() {
        return Ok(false);
    }
    let (mine, theirs) = (mod_files::list(one, &[])?, mod_files::list(other, &[])?);
    let names = |files: &[FileView]| files.iter().map(|f| (files::name_key(&f.path), f.dir)).collect::<Vec<_>>();
    Ok(names(&mine) == names(&theirs)
        && mine.iter().filter(|f| !f.dir).all(|f| files::same_file(&one.join(&f.path), &other.join(&f.path))))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOTS: SaveForm = SaveForm::Folder { with: "save.save", unnamed: "slot100" };
    const FILES: SaveForm = SaveForm::Files(&[".ess", ".skse"]);

    fn view(dir: &Path) -> Vec<FileView> {
        mod_files::list(dir, &[]).unwrap()
    }
    fn names(form: SaveForm, files: &[(&str, &str)]) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        crate::testing::files(dir.path(), files);
        among(form, &view(dir.path())).into_iter().map(|f| f.name).collect()
    }

    #[test]
    fn saves_are_known_by_their_form() {
        // (as real archives have them)
        assert_eq!(names(SLOTS, &[("slot100\\lobby.save", ""), ("slot100\\save.save", "")]), ["slot100"]);
        assert_eq!(names(SLOTS, &[("lobby.save", ""), ("save.save", "")]), ["slot100"]);
        assert_eq!(
            names(SLOTS, &[("A\\slot3\\backups\\save.save.PRISTINE.bak", ""), ("A\\slot3\\save.save", "")]),
            ["slot3"]
        );
        assert_eq!(names(SLOTS, &[("readme.txt", ""), ("lobby.save", "")]), Vec::<String>::new());
        assert_eq!(
            names(FILES, &[("The order\\7 - Plains.ESS", ""), ("The order\\7 - Plains.skse", ""), ("b.txt", "")]),
            ["7 - Plains"]
        );
        assert_eq!(names(FILES, &[("alone.skse", "")]), Vec::<String>::new());
    }

    #[test]
    fn an_archive_with_more_than_saves_is_a_mod_too() {
        let only = |form, files: &[(&str, &str)]| {
            let dir = tempfile::tempdir().unwrap();
            crate::testing::files(dir.path(), files);
            only(form, &view(dir.path())).len()
        };
        assert_eq!(only(SLOTS, &[("slot1\\save.save", ""), ("slot1\\old\\save.bak", ""), ("Read me.txt", "")]), 1);
        assert_eq!(only(SLOTS, &[("slot1\\save.save", ""), ("Mod\\x.asi", "")]), 0);
        assert_eq!(only(SLOTS, &[("slot1\\save.save", ""), ("slot10\\x.asi", "")]), 0);
        assert_eq!(only(FILES, &[("a.ess", ""), ("a.skse", ""), ("a.ess.bak", ""), ("a.jpg", "")]), 1);
        assert_eq!(only(FILES, &[("a.ess", ""), ("a.esp", "")]), 0);
    }

    #[test]
    fn the_next_name_counts_on() {
        assert_eq!((&*next("slot100", true), &*next("ManualSave-09", true)), ("slot101", "ManualSave-10"));
        assert_eq!(
            (&*next("Pyramid_Song", true), &*next("Pyramid_Song (2)", true)),
            ("Pyramid_Song (2)", "Pyramid_Song (3)")
        );
        assert_eq!(next("000067 - Order-006", false), "000067 - Order-006 (2)");
    }

    /// A game whose saves are in `%LOCALAPPDATA%\<rel>\Saves`.
    struct Keeps(&'static str, SaveForm);
    impl GamePlugin for Keeps {
        fn game(&self) -> &stroma_game_api::Game {
            &stroma_crimson_desert::GAME
        }
        fn profile_folders(&self) -> stroma_game_api::ProfileFolders {
            stroma_game_api::ProfileFolders {
                saves: Box::leak(Box::new([self.0])),
                save: Some(self.1),
                ..Default::default()
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn they_go_into_the_profiles_own_saves_and_replace_none() {
        let local = crate::desktop::known_folder("%LOCALAPPDATA%").expect("(Windows has one)");
        let tmp = tempfile::tempdir().unwrap();
        let Ok(rel) = tmp.path().strip_prefix(&local) else { return }; // (a temp folder elsewhere: nothing to test)
        let saves: &'static str = Box::leak(format!(r"%LOCALAPPDATA%\{}\Saves\*", rel.display()).into_boxed_str());
        let game = Keeps(saves, SLOTS);
        let (shared, profile, archive) = (tmp.path().join("Saves"), tmp.path().join("P"), tmp.path().join("A"));
        crate::testing::files(&archive, &[("slot100\\save.save", "theirs"), ("slot100\\lobby.save", "l")]);
        std::fs::create_dir_all(&profile).unwrap();
        let found = among(SLOTS, &view(&archive));
        assert!(add(&game, &profile, &archive, &found).is_err(), "it has none of its own");

        std::fs::create_dir_all(profile.join("Saves")).unwrap();
        assert!(add(&game, &profile, &archive, &found).is_err(), "no account's folder yet");
        crate::testing::files(&shared, &[("7\\slot100\\save.save", "mine")]);
        profile_folders::turn_off(&game, &profile, Kind::Saves, profile_folders::Off::Keep).unwrap();
        let (copy, was_kept) = (profile_folders::Start::Copy, profile_folders::Start::Kept);
        profile_folders::turn_on(&game, &profile, Kind::Saves, was_kept).unwrap();
        profile_folders::take_back(&profile, Kind::Saves, was_kept).unwrap();
        let state = || (profile_folders::has(&profile, Kind::Saves), profile_folders::kept(&profile, Kind::Saves));
        assert_eq!(state(), (false, true), "kept as before");
        profile_folders::turn_on(&game, &profile, Kind::Saves, copy).unwrap();
        profile_folders::take_back(&profile, Kind::Saves, copy).unwrap();
        assert_eq!(state(), (false, true), "the copies are gone, those kept aren't");
        assert_eq!(std::fs::read_to_string(shared.join("7\\slot100\\save.save")).unwrap(), "mine");
        profile_folders::turn_on(&game, &profile, Kind::Saves, copy).unwrap();

        let added = |new: &[&str], there: &[&str]| Added {
            new: new.iter().map(|n| (*n).to_owned()).collect(),
            there: there.iter().map(|n| (*n).to_owned()).collect(),
        };
        assert_eq!(add(&game, &profile, &archive, &found).unwrap(), added(&["slot101"], &[]));
        assert_eq!(add(&game, &profile, &archive, &found).unwrap(), added(&[], &["slot101"]), "(once is enough)");
        let read = |path: PathBuf| std::fs::read_to_string(path).unwrap();
        let own = profile.join("Saves").join("7");
        assert_eq!(read(own.join("slot100\\save.save")), "mine");
        assert_eq!(
            (read(own.join("slot101\\save.save")), read(own.join("slot101\\lobby.save"))),
            ("theirs".into(), "l".into())
        );
        assert_eq!(view(&shared).iter().filter(|f| !f.dir).count(), 1, "the shared ones are as they were");
        assert!(!profile.join(ADDING).exists());
    }
}
