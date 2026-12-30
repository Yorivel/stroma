//! The Storage page (#39): the libraries this PC knows, the drive each is on and the room its games take.
//!
//! Counting is quick (folder names); sizes walk every file, so the page asks for them game by game
//! ([`sizes`]) after it shows.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::files::{self, FolderName};
use crate::games::ManagedGame;
use crate::libraries::{self, Library};
use crate::other_managers::moving::Moved;
use crate::user_data::placement;
use crate::user_data::UserData;

/// A library as the Storage page shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryView {
    /// Its id.
    pub id: String,
    /// Where it is (where it was last found, when it isn't connected).
    pub dir: PathBuf,
    /// Its drive is there now.
    pub connected: bool,
    /// A folder of the user's own, not the drive's `StromaLibrary`, which Stroma doesn't look for by itself.
    pub own: bool,
    /// The drive it is on; None when not connected or Windows doesn't say.
    pub drive: Option<Drive>,
    /// Add Game puts the games installed on its drive here (#43: made the default, or the drive's `StromaLibrary`).
    pub drive_default: bool,
    /// Its games, in name order.
    pub games: Vec<GameEntry>,
}

/// A drive, as Explorer names it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    /// `D:\`.
    pub root: String,
    /// The name the user gave it ("Games"), if any.
    pub label: Option<String>,
    /// Its size in bytes.
    pub total: u64,
    /// Free for this user, in bytes.
    pub free: u64,
}

/// A game in a library, counted.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameEntry {
    /// The game's id (`<library id>/<folder>`).
    pub id: String,
    /// Its name (its folder).
    pub name: String,
    /// How many mods it has.
    pub mods: usize,
    /// How many profiles.
    pub profiles: usize,
}

/// The room a game takes, in bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sizes {
    /// Its mods.
    pub mods: u64,
    /// Its downloads (wherever they are on this PC).
    pub downloads: u64,
    /// Its profiles.
    pub profiles: u64,
    /// All of it: its folder in the library, and its downloads when they are elsewhere.
    pub total: u64,
    /// What of it another mod manager has too, as the same files (#132): deleting them here frees nothing.
    pub shared: u64,
}

/// The libraries this PC knows, the ones on drives that aren't connected included, in the order they were added.
pub fn libraries(data: &UserData) -> Vec<LibraryView> {
    libraries::known(data)
        .into_iter()
        .map(|found| match found.library {
            Some(library) => view(data, &library),
            None => LibraryView {
                id: found.id,
                own: is_own(&found.was_at),
                dir: found.was_at,
                connected: false,
                drive: None,
                drive_default: false,
                games: Vec::new(),
            },
        })
        .collect()
}

/// A connected library's view: its drive asked, its games counted (a game that can't be opened is logged and left
/// out, as the game list does).
fn view(data: &UserData, library: &Library) -> LibraryView {
    let games = library.games().unwrap_or_else(|e| {
        log::warn!("storage: {e}");
        Vec::new()
    });
    let games = games
        .into_iter()
        .filter_map(|folder: FolderName| match ManagedGame::open_in(library, folder.clone()) {
            Ok(game) => Some(GameEntry {
                id: game.id.to_string(),
                name: game.name.to_string(),
                mods: count(&game.setup.mods_dir()),
                profiles: count(&game.setup.profiles_dir()),
            }),
            Err(e) => {
                log::warn!("storage: {} left out: {e}", library.dir.join(&folder).display());
                None
            }
        })
        .collect();
    let drive = crate::desktop::disk_space(&library.dir).map(|space| Drive {
        root: placement::drive_of(&library.dir),
        label: crate::desktop::drive_label(&library.dir),
        total: space.total,
        free: space.free,
    });
    LibraryView {
        id: library.id.clone(),
        dir: library.dir.clone(),
        connected: true,
        own: is_own(&library.dir),
        drive,
        drive_default: libraries::is_drive_default(data, library),
        games,
    }
}

/// How many folders `dir` holds (0 when it can't be read).
pub fn count(dir: &Path) -> usize {
    files::subfolders(dir).map_or(0, |names| names.len())
}

/// Whether `dir` is a folder of the user's own rather than its drive's `StromaLibrary`.
fn is_own(dir: &Path) -> bool {
    !libraries::same_dir(dir, &placement::default_library(dir))
}

/// The room `game` takes. Walks every file: call it off the main thread.
pub fn sizes(data: &UserData, game: &ManagedGame) -> Sizes {
    let (downloads_dir, chosen) = game.downloads_dir(data);
    let downloads = files::size_of(&downloads_dir);
    let here = files::size_of(&game.setup.dir);
    let elsewhere = chosen && !downloads_dir.starts_with(&game.setup.dir);
    Sizes {
        mods: files::size_of(&game.setup.mods_dir()),
        downloads,
        profiles: files::size_of(&game.setup.profiles_dir()),
        total: here + if elsewhere { downloads } else { 0 },
        shared: Moved::all(&game.setup)
            .iter()
            .filter(|it| it.is_trial())
            .map(|it| it.shared(&game.setup).unwrap_or_default())
            .sum(),
    }
}

/// Each of `game`'s mods' size, by folder name. Walks every file: call it off the main thread.
///
/// # Errors
/// The Mods folder can't be read.
pub fn mod_sizes(game: &ManagedGame) -> crate::error::Result<std::collections::BTreeMap<String, u64>> {
    let dir = game.setup.mods_dir();
    Ok(files::subfolders(&dir)?.into_iter().map(|name| (name.clone(), files::size_of(&dir.join(name)))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_folders_are_the_ones_off_the_drive_root() {
        assert!(!is_own(Path::new(r"D:\StromaLibrary")));
        assert!(!is_own(Path::new(r"d:\stromalibrary")));
        assert!(is_own(Path::new(r"D:\Games\StromaLibrary")));
        assert!(is_own(Path::new(r"E:\MyMods")));
    }

    #[test]
    fn sizes_count_a_chosen_downloads_folder_once() {
        let tmp = tempfile::tempdir().unwrap();
        let data = UserData { dir: tmp.path().join("AppData") };
        data.create_folders().unwrap();
        let app = crate::games::tests::steam_app(&tmp, 7, "Game");
        let added = crate::games::add_steam_game(&data, &[app], 7, Some(&tmp.path().join("lib"))).unwrap();
        let game = ManagedGame::open(&data, &added.id).unwrap();
        let library = libraries::find(&data, &game.id.library).unwrap();
        std::fs::create_dir_all(game.setup.mods_dir().join("A")).unwrap();
        std::fs::write(game.setup.mods_dir().join("A").join("a.bin"), [0u8; 10]).unwrap();
        std::fs::create_dir_all(game.setup.downloads_dir()).unwrap();
        std::fs::write(game.setup.downloads_dir().join("a.zip"), [0u8; 5]).unwrap();
        let sizes = sizes(&data, &game);
        assert_eq!((sizes.mods, sizes.downloads), (10, 5));
        assert!(sizes.total >= 15, "{sizes:?}");
        let view = view(&data, &library);
        assert_eq!((view.games.len(), view.games[0].mods), (1, 1));
    }
}
