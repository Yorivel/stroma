//! Libraries: the folders that hold the games' mod setups, as Steam's library folders hold its games (see
//! docs/ROADMAP.md, "One app per PC, libraries for the mods").
//!
//! ```text
//! X:\StromaLibrary\          a library: one per drive, at its root; or a folder of the user's own for a game
//!   Library.stromalibrary    the marker: the library's id and format (TOML inside)
//!   <Game>\                  a game's setup (crate::library): Game.toml, Mods\, Profiles\, Downloads\ ...
//! ```
//!
//! A library holds nothing about the PC, so a copy on another PC works there as it is. This PC's list of the libraries
//! it knows is `User\Libraries.toml` in the user data folder: each by its id, its volume (which keeps its name when the
//! drive letter changes) and its path inside the volume; the last full path is only the fallback.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::files::{self, same_name, Document, FolderName};
use crate::user_data::UserData;

/// The marker's file name: a folder with it is a library.
pub const MARKER: &str = "Library.stromalibrary";

/// A library's folder name at a drive's root (Steam's `SteamLibrary`): one per drive, Windows' drive too.
pub const FOLDER: &str = "StromaLibrary";

/// The library format this Stroma writes; a library with a newer one is left alone ("update Stroma first").
const FORMAT: u32 = 1;

/// `Library.stromalibrary`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Marker {
    id: String,
    format: u32,
}

impl Document for Marker {
    const HEADER: &'static str =
        "This folder is a Stroma library: the games' mods, profiles and downloads. Copy the whole
folder to another drive or PC and open this file there to add it to Stroma. Don't edit it.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("id", "The library's id: how Stroma knows it again on another drive or PC."),
        ("format", "The library's format version."),
    ];
}

/// A library, its marker read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    /// Its id (from the marker).
    pub id: String,
    /// Its folder.
    pub dir: PathBuf,
}

impl Library {
    /// The library at `dir`: its marker read. Errors when there is none, or it is from a newer Stroma.
    pub fn open(dir: &Path) -> Result<Self> {
        let marker = Marker::read(&dir.join(MARKER))?.ok_or_else(|| Error::not_found("library", dir_text(dir)))?;
        if marker.format > FORMAT {
            return Err(Error::refused("library", dir_text(dir), "it is from a newer Stroma: update Stroma first"));
        }
        Ok(Self { id: marker.id, dir: dir.to_owned() })
    }

    /// The library at `dir`, made a library first when it isn't one (the folder and its marker, with a new id).
    pub fn create(dir: &Path) -> Result<Self> {
        if dir.join(MARKER).exists() {
            return Self::open(dir);
        }
        let marker = Marker { id: new_id()?, format: FORMAT };
        marker.write(&dir.join(MARKER))?;
        log::info!("libraries: new library {} ({})", dir.display(), marker.id);
        Ok(Self { id: marker.id, dir: dir.to_owned() })
    }

    /// Makes this library one of its own: a new id in its marker (a copy of another library, kept as a separate
    /// one; its games become new games to this PC).
    pub fn make_separate(&mut self) -> Result<()> {
        let id = new_id()?;
        Marker { id: id.clone(), format: FORMAT }.write(&self.dir.join(MARKER))?;
        log::info!("libraries: {} made separate ({} -> {id})", self.dir.display(), self.id);
        self.id = id;
        Ok(())
    }

    /// The games in it: its folders with a `Game.toml`, sorted as Windows sorts them.
    pub fn games(&self) -> Result<Vec<FolderName>> {
        Ok(files::subfolders(&self.dir)?
            .into_iter()
            .filter(|name| !name.ends_with(crate::mover::PARTIAL)) // (one that is on its way here)
            .filter(|name| self.dir.join(name).join(crate::games::GAME_FILE).is_file())
            .filter_map(|name| FolderName::new(&name).ok())
            .collect())
    }
}

/// A new library id: 16 random bytes as hex.
fn new_id() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| Error::refused("library", "", format!("no random numbers: {e}")))?;
    Ok(crate::files::hex(&bytes))
}

/// A folder as messages name it.
fn dir_text(dir: &Path) -> String {
    dir.display().to_string()
}

/// `User\Libraries.toml`: the libraries this PC knows.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Known {
    #[serde(default, rename = "library")]
    libraries: Vec<Record>,
}

/// One library in [`Known`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Record {
    id: String,
    /// The volume it is on (`\\?\Volume{GUID}\`), when Windows could name it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    volume: Option<String>,
    /// Its path inside the volume.
    #[serde(default)]
    path: PathBuf,
    /// Where it was last found.
    last_found: PathBuf,
    /// Add Game puts new games installed on its drive here (Make Default for This Drive, #43), rather than into the
    /// drive's `StromaLibrary`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    default: bool,
}

impl Document for Known {
    const HEADER: &'static str =
        "The Stroma libraries this PC knows. Stroma keeps it: add or remove libraries in Stroma.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("library", "A library: its id (in its Library.stromalibrary), where it is, and where it was last found."),
        ("volume", "The drive it is on, as Windows names it (the name stays when the drive letter changes)."),
        ("path", "Its folder on that drive."),
        ("last-found", "Its full path when last found: used when the drive can't be asked."),
        ("default", "true: Add Game puts the games installed on its drive here, instead of the drive's StromaLibrary."),
    ];
}

impl Record {
    fn of(library: &Library) -> Self {
        let (volume, path) = match crate::desktop::volume_of(&library.dir) {
            Some((volume, path)) => (Some(volume), path),
            None => (None, PathBuf::new()),
        };
        Self { id: library.id.clone(), volume, path, last_found: library.dir.clone(), default: false }
    }

    /// Where the library is now: on its volume, wherever that is mounted, else where it was last found; only a folder
    /// whose marker has the library's id counts.
    fn locate(&self) -> Option<Library> {
        let on_volume =
            self.volume.iter().flat_map(|v| crate::desktop::mount_points(v)).map(|root| root.join(&self.path));
        on_volume.chain([self.last_found.clone()]).find_map(|dir| Library::open(&dir).ok().filter(|l| l.id == self.id))
    }
}

/// A known library as this PC finds it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Its id.
    pub id: String,
    /// Where it is now; None when it can't be found (a drive that isn't connected).
    pub library: Option<Library>,
    /// Where it was last found.
    pub was_at: PathBuf,
}

/// The libraries this PC knows, each found where it is now (a library found elsewhere than last time is recorded
/// there).
pub fn known(data: &UserData) -> Vec<Found> {
    let path = data.libraries_file();
    let mut list = Known::read_or_default(&path);
    let mut changed = false;
    let found = list
        .libraries
        .iter_mut()
        .map(|record| {
            let library = record.locate();
            if let Some(library) = &library {
                let now = Record { default: record.default, ..Record::of(library) };
                if *record != now {
                    if !same_dir(&record.last_found, &library.dir) {
                        log::info!("libraries: {} is at {} now", record.last_found.display(), library.dir.display());
                    }
                    *record = now;
                    changed = true;
                }
            }
            Found { id: record.id.clone(), library, was_at: record.last_found.clone() }
        })
        .collect();
    if changed {
        if let Err(e) = list.write(&path) {
            log::warn!("libraries: {e}");
        }
    }
    found
}

/// The libraries this PC knows that are there now.
pub fn available(data: &UserData) -> Vec<Library> {
    known(data).into_iter().filter_map(|f| f.library).collect()
}

/// Forgets the library `id`: this PC no longer lists it (its folder and files stay; Add Library... or opening its
/// `Library.stromalibrary` brings it back).
pub fn forget(data: &UserData, id: &str) -> Result<()> {
    let path = data.libraries_file();
    let mut list = Known::read_or_default(&path);
    let before = list.libraries.len();
    list.libraries.retain(|r| r.id != id);
    if list.libraries.len() == before {
        return Err(Error::not_found("library", id));
    }
    list.write(&path)?;
    log::info!("libraries: forgot {id}");
    Ok(())
}

/// The known library with id `id`, where it is now.
pub fn find(data: &UserData, id: &str) -> Result<Library> {
    let found = known(data).into_iter().find(|f| f.id == id).ok_or_else(|| Error::not_found("library", id))?;
    found.library.ok_or_else(|| Error::refused("library", dir_text(&found.was_at), "its drive isn't connected"))
}

/// Adds the library at `dir` to this PC's list (making it a library first when it isn't one). A library known already
/// answers as it is.
pub fn add(data: &UserData, dir: &Path) -> Result<Library> {
    let library = Library::create(dir)?;
    let path = data.libraries_file();
    let mut list = Known::read_or_default(&path);
    if let Some(at) = list.libraries.iter().position(|r| r.id == library.id) {
        let elsewhere = list.libraries[at].locate().filter(|l| !same_dir(&l.dir, &library.dir));
        if let Some(other) = elsewhere {
            return Err(Error::refused(
                "library",
                dir_text(dir),
                format!("it is a copy of the library in {}, which Stroma knows already", other.dir.display()),
            ));
        }
        list.libraries[at] = Record { default: list.libraries[at].default, ..Record::of(&library) };
    } else {
        log::info!("libraries: added {}", library.dir.display());
        list.libraries.push(Record::of(&library));
    }
    list.write(&path)?;
    Ok(library)
}

/// The library a folder picked in Add Library... stands for: the folder when it is one, else its `StromaLibrary`
/// folder when that is one (the drive picked); None when neither is.
pub fn picked(dir: &Path) -> Option<PathBuf> {
    [dir.to_path_buf(), dir.join(FOLDER)].into_iter().find(|d| d.join(MARKER).is_file())
}

/// Looks for libraries where Stroma makes them (each hard drive's `StromaLibrary`) and adds those it doesn't know yet:
/// the ones added. (A copy of a known library stays out, as [`add`] refuses it. A folder of the user's own is added by
/// hand: its notice says so, `placement::Placement::OwnFolder`.)
pub fn find_likely(data: &UserData) -> Vec<Library> {
    let known: Vec<String> = known(data).into_iter().map(|f| f.id).collect();
    likely_spots(&crate::desktop::fixed_drives())
        .into_iter()
        .filter_map(|dir| Library::open(&dir).ok())
        .filter(|library| !known.contains(&library.id))
        .filter_map(|library| add(data, &library.dir).map_err(|e| log::info!("libraries: {e}")).ok())
        .collect()
}

/// The libraries on `drives` (`D:\`) where Stroma makes them: `StromaLibrary` at each root.
fn likely_spots(drives: &[String]) -> Vec<PathBuf> {
    drives.iter().map(|root| Path::new(root).join(FOLDER)).filter(|dir| dir.join(MARKER).is_file()).collect()
}

/// The known library that the library at `dir` is a copy of (the same id, found somewhere else), if any: adding it
/// is refused until it is made separate ([`Library::make_separate`]) or the other one is gone.
pub fn copy_of(data: &UserData, dir: &Path) -> Option<Library> {
    let library = Library::open(dir).ok()?;
    available(data).into_iter().find(|known| known.id == library.id && !same_dir(&known.dir, dir))
}

/// Whether two folders are the same (Windows: letter case doesn't matter).
pub fn same_dir(a: &Path, b: &Path) -> bool {
    same_name(&a.to_string_lossy(), &b.to_string_lossy())
}

/// Where a game installed at `install` goes by default: the library made its drive's default (#43), else the drive's
/// `StromaLibrary` (Windows' drive too: one library per drive). Add Game's question names it, [`for_game`] uses it.
pub fn dir_for_game(data: &UserData, install: &Path) -> PathBuf {
    drive_default(data, install)
        .map_or_else(|| crate::user_data::placement::default_library(install), |library| library.dir)
}

/// The library a game installed at `install` goes into by default ([`dir_for_game`]), made when there is none.
pub fn for_game(data: &UserData, install: &Path) -> Result<Library> {
    let dir = dir_for_game(data, install);
    match available(data).into_iter().find(|l| same_dir(&l.dir, &dir)) {
        Some(library) => Ok(library),
        None => add(data, &dir),
    }
}

/// The library made the default of `path`'s drive (Make Default for This Drive), when it is there now.
fn drive_default(data: &UserData, path: &Path) -> Option<Library> {
    let drive = crate::user_data::placement::drive_of(path);
    let list = Known::read_or_default(&data.libraries_file());
    list.libraries.iter().filter(|r| r.default).filter_map(Record::locate).find(|l| on_drive(&l.dir, &drive))
}

fn on_drive(dir: &Path, drive: &str) -> bool {
    !drive.is_empty() && same_name(&crate::user_data::placement::drive_of(dir), drive)
}

/// Whether Add Game puts the games of `library`'s drive into it: it was made the default, or it is the drive's
/// `StromaLibrary` and no other one was.
pub fn is_drive_default(data: &UserData, library: &Library) -> bool {
    match drive_default(data, &library.dir) {
        Some(default) => default.id == library.id,
        None => same_dir(&library.dir, &crate::user_data::placement::default_library(&library.dir)),
    }
}

/// Make Default for This Drive (`on`), or not any more: Add Game puts the games installed on its drive into the
/// library `id` (only one per drive), or into the drive's `StromaLibrary` again.
pub fn set_drive_default(data: &UserData, id: &str, on: bool) -> Result<()> {
    let library = find(data, id)?;
    let drive = crate::user_data::placement::drive_of(&library.dir);
    let path = data.libraries_file();
    let mut list = Known::read_or_default(&path);
    for record in &mut list.libraries {
        if record.id == id {
            record.default = on;
        } else if on && record.default && record.locate().is_some_and(|l| on_drive(&l.dir, &drive)) {
            record.default = false;
        }
    }
    list.write(&path)?;
    log::info!(
        "libraries: {} {} the default for {drive}",
        library.dir.display(),
        if on { "is" } else { "is no longer" }
    );
    Ok(())
}

/// A folder of the user's own picked for a game's mods: the library it is or holds, or a new one: made of the folder when
/// it is empty, else as a `StromaLibrary` in it, so the games never lie among other files.
pub fn own_folder(data: &UserData, dir: &Path) -> Result<Library> {
    match picked(dir) {
        Some(library) => add(data, &library),
        // (a whole drive picked: never the drive's root itself)
        None if dir.parent().is_none() || std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some()) => {
            add(data, &dir.join(FOLDER))
        }
        None => add(data, dir),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_made_its_drives_default_takes_the_drives_new_games() {
        let (tmp, data) = data();
        let a = add(&data, &tmp.path().join("A")).unwrap();
        let b = add(&data, &tmp.path().join("B")).unwrap();
        let install = tmp.path().join("steamapps").join("common").join("Game");
        assert!(!is_drive_default(&data, &a) && !is_drive_default(&data, &b), "the drive's StromaLibrary is");

        set_drive_default(&data, &a.id, true).unwrap();
        assert_eq!(for_game(&data, &install).unwrap().id, a.id);
        assert_eq!(dir_for_game(&data, &install), a.dir, "Add Game names the place it uses");
        assert!(is_drive_default(&data, &a));
        let text = std::fs::read_to_string(data.libraries_file()).unwrap();
        assert!(text.contains("default = true") && text.contains("# true: Add Game puts"), "{text}");
        known(&data); // (records written again keep it)
        assert!(is_drive_default(&data, &a));

        set_drive_default(&data, &b.id, true).unwrap();
        assert!(is_drive_default(&data, &b) && !is_drive_default(&data, &a), "one per drive");
        assert_eq!(for_game(&data, &install).unwrap().id, b.id);

        set_drive_default(&data, &b.id, false).unwrap();
        assert!(!is_drive_default(&data, &b));
    }

    fn data() -> (tempfile::TempDir, UserData) {
        let tmp = tempfile::tempdir().unwrap();
        let data = UserData { dir: tmp.path().join("AppData") };
        (tmp, data)
    }

    #[test]
    fn a_forgotten_library_is_no_longer_known_but_stays() {
        let tmp = tempfile::tempdir().unwrap();
        let data = UserData { dir: tmp.path().join("AppData") };
        data.create_folders().unwrap();
        let library = add(&data, &tmp.path().join(FOLDER)).unwrap();
        forget(&data, &library.id).unwrap();
        assert_eq!(known(&data).len(), 0);
        assert!(library.dir.join(MARKER).is_file());
        assert!(forget(&data, &library.id).is_err());
    }

    #[test]
    fn a_library_is_a_folder_with_a_marker() {
        let (tmp, _) = data();
        let dir = tmp.path().join("Stroma");
        assert!(matches!(Library::open(&dir), Err(Error::NotFound { .. })));
        let made = Library::create(&dir).unwrap();
        assert_eq!(made.id.len(), 32);
        assert_eq!(Library::open(&dir).unwrap(), made);
        assert_eq!(Library::create(&dir).unwrap(), made, "(made once)");
        let text = std::fs::read_to_string(dir.join(MARKER)).unwrap();
        assert!(text.starts_with("# This folder is a Stroma library"), "{text}");
    }

    #[test]
    fn a_copied_library_is_told_and_can_be_made_separate() {
        let (tmp, data) = data();
        let first = add(&data, &tmp.path().join("D").join(FOLDER)).unwrap();
        let copy_dir = tmp.path().join("E").join(FOLDER);
        std::fs::create_dir_all(&copy_dir).unwrap();
        std::fs::copy(first.dir.join(MARKER), copy_dir.join(MARKER)).unwrap();
        assert_eq!(copy_of(&data, &copy_dir), Some(first.clone()));
        assert!(add(&data, &copy_dir).is_err(), "(a copy isn't added as it is)");
        assert_eq!(copy_of(&data, &first.dir), None, "(the known one isn't a copy of itself)");
        let mut copy = Library::open(&copy_dir).unwrap();
        copy.make_separate().unwrap();
        assert_ne!(copy.id, first.id);
        assert_eq!(copy_of(&data, &copy_dir), None);
        assert_eq!(add(&data, &copy_dir).unwrap(), copy);
        assert_eq!(available(&data).len(), 2);
    }

    #[test]
    fn libraries_are_looked_for_at_drive_roots_only() {
        let (tmp, data) = data();
        let (c, d) = (tmp.path().join("C"), tmp.path().join("D"));
        let root = Library::create(&c.join(FOLDER)).unwrap();
        Library::create(&d.join("Games").join(FOLDER)).unwrap(); // (one down: an own folder, added by hand)
        let drives = [c.display().to_string(), d.display().to_string()];
        assert_eq!(likely_spots(&drives), vec![root.dir.clone()]);

        assert_eq!(picked(&c), Some(root.dir.clone()), "(the drive picked: its StromaLibrary)");
        assert_eq!(picked(&root.dir), Some(root.dir.clone()));
        assert_eq!(picked(&d), None);

        add(&data, &root.dir).unwrap();
        let known: Vec<String> = known(&data).into_iter().map(|f| f.id).collect();
        assert_eq!(known, vec![root.id]);
    }

    #[test]
    fn a_library_from_a_newer_stroma_is_left_alone() {
        let (tmp, _) = data();
        let dir = tmp.path().join("Stroma");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MARKER), "id = \"abc\"\nformat = 99\n").unwrap();
        let e = Library::open(&dir).unwrap_err().to_string();
        assert!(e.contains("update Stroma first"), "{e}");
    }

    #[test]
    fn games_are_the_folders_with_a_game_file() {
        let (tmp, _) = data();
        let library = Library::create(&tmp.path().join("Stroma")).unwrap();
        std::fs::create_dir_all(library.dir.join("Game A")).unwrap();
        std::fs::write(library.dir.join("Game A").join(crate::games::GAME_FILE), "").unwrap();
        std::fs::create_dir_all(library.dir.join("Not a game")).unwrap();
        assert_eq!(library.games().unwrap(), [FolderName::new("Game A").unwrap()]);
    }

    #[test]
    fn known_libraries_are_found_again_and_a_copy_is_refused() {
        let (tmp, data) = data();
        let dir = tmp.path().join("Lib");
        let library = add(&data, &dir).unwrap();
        assert_eq!(available(&data), std::slice::from_ref(&library));
        assert_eq!(add(&data, &dir).unwrap(), library, "(known already)");
        assert_eq!(find(&data, &library.id).unwrap(), library);

        let copy = tmp.path().join("Copy");
        files::copy_dir(&dir, &copy).unwrap();
        let e = add(&data, &copy).unwrap_err().to_string();
        assert!(e.contains("is a copy of the library in"), "{e}");

        // (the library moved, as when its drive letter changed: the copy is now the one there is)
        std::fs::remove_dir_all(&dir).unwrap();
        let found = known(&data);
        assert_eq!(found[0].library, None, "(not where it was)");
        assert_eq!(add(&data, &copy).unwrap().dir, copy);
        assert_eq!(available(&data)[0].dir, copy);
    }

    #[test]
    fn an_own_folder_is_the_library_it_is_or_holds_or_a_new_one() {
        let (tmp, data) = data();
        let mine = own_folder(&data, &tmp.path().join("MyMods")).unwrap();
        assert_eq!(mine.dir, tmp.path().join("MyMods"), "(a plain folder: made a library)");
        let holder = tmp.path().join("E");
        let inner = Library::create(&holder.join(FOLDER)).unwrap();
        assert_eq!(own_folder(&data, &holder).unwrap(), inner, "(a folder holding a StromaLibrary: that one)");
        let used = tmp.path().join("Pictures");
        std::fs::create_dir_all(&used).unwrap();
        std::fs::write(used.join("cat.jpg"), "").unwrap();
        assert_eq!(
            own_folder(&data, &used).unwrap().dir,
            used.join(FOLDER),
            "(files in it: a folder of its own there)"
        );
        assert_eq!(available(&data).len(), 3);
    }
}
