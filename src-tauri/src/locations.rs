//! The Explorer view (#48): where everything is. The libraries this PC knows, their games and each one's folders, then
//! Stroma's own.
//!
//! The interface names a folder by what it is ([`Place`]), never by its path: each action finds the path again here.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::games::steam::SteamApp;
use crate::games::ManagedGame;
use crate::libraries;
use crate::storage;
use crate::user_data::UserData;

/// A folder, by what it is. `game` is a game's id, `library` a library's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Place {
    /// A library.
    Library { library: String },
    /// A game's folder in its library.
    Game { game: String },
    /// Where the game itself is installed.
    GameFolder { game: String },
    /// Its mods.
    Mods { game: String },
    /// Its profiles.
    Profiles { game: String },
    /// One of them.
    Profile { game: String, name: String },
    /// Its downloads, wherever they are on this PC.
    Downloads { game: String },
    /// Its Game Output.
    Output { game: String },
    /// What Stroma generates for it.
    Generated { game: String },
    /// What a clean-up of its game folder moved out (`Found in Game Folder`).
    Found { game: String },
    /// Old versions of replaced mods that couldn't be deleted (`Replaced`).
    Replaced { game: String },
    /// Stroma's settings files.
    Settings,
    /// Stroma's logs.
    Logs,
    /// Where Stroma is installed.
    Program,
}

/// A folder as the Explorer view shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    /// What it is.
    pub place: Place,
    /// Its row's text.
    pub name: String,
    /// Where it is (where it was last found, for a library that isn't connected); None when not known.
    pub path: Option<PathBuf>,
    /// It isn't there now.
    pub missing: bool,
    /// How many mods or profiles it holds, for the folders that hold those.
    pub count: Option<usize>,
    /// What is in it.
    pub children: Vec<Location>,
}

impl Location {
    fn new(place: Place, name: &str, path: Option<PathBuf>) -> Self {
        let missing = !path.as_deref().is_some_and(Path::is_dir);
        Self { place, name: name.to_owned(), path, missing, count: None, children: Vec::new() }
    }

    /// With its subfolders counted.
    fn counted(mut self) -> Self {
        self.count = self.path.as_deref().map(storage::count);
        self
    }
}

/// Every library with its games and their folders, in the order the libraries were added, then Stroma's own folders.
pub fn all(data: &UserData, apps: &[SteamApp]) -> Vec<Location> {
    let mut found: Vec<Location> = storage::libraries(data)
        .into_iter()
        .map(|library| {
            let place = Place::Library { library: library.id };
            let name = library.dir.display().to_string();
            let mut location = Location::new(place, &name, Some(library.dir));
            location.missing |= !library.connected;
            location.children = library
                .games
                .iter()
                .filter_map(|entry| match ManagedGame::open(data, &entry.id) {
                    Ok(game) => Some(of_game(data, apps, &game)),
                    Err(e) => {
                        log::warn!("locations: {} left out: {e}", entry.name);
                        None
                    }
                })
                .collect();
            location
        })
        .collect();
    found.extend(
        [(Place::Settings, "Stroma Settings"), (Place::Logs, "Stroma Logs"), (Place::Program, "Stroma Program")]
            .map(|(place, name)| Location::new(place.clone(), name, place.path(data, apps).ok())),
    );
    found
}

/// A game's folder in its library, with its folders under it.
fn of_game(data: &UserData, apps: &[SteamApp], game: &ManagedGame) -> Location {
    let id = game.id.to_string();
    let at = |place: Place, name: &str| {
        let path = place.in_game(data, apps, game).ok();
        Location::new(place, name, path)
    };
    let mut profiles = at(Place::Profiles { game: id.clone() }, "Profiles").counted();
    profiles.children = game
        .setup
        .profile_names()
        .unwrap_or_default()
        .iter()
        .map(|name| at(Place::Profile { game: id.clone(), name: name.to_string() }, name.as_str()))
        .collect();
    let mut location = at(Place::Game { game: id.clone() }, game.name.as_str());
    location.children = vec![
        at(Place::GameFolder { game: id.clone() }, "Game Folder"),
        at(Place::Mods { game: id.clone() }, "Mods").counted(),
        profiles,
        at(Place::Downloads { game: id.clone() }, "Downloads"),
        at(Place::Output { game: id.clone() }, "Game Output"),
        at(Place::Generated { game: id.clone() }, "Generated"),
    ];
    if game.setup.found_dir().is_dir() {
        location.children.push(at(Place::Found { game: id.clone() }, crate::library::FOUND_DIR));
    }
    if std::fs::read_dir(game.setup.replaced_dir()).is_ok_and(|mut entries| entries.next().is_some()) {
        location.children.push(at(Place::Replaced { game: id }, crate::library::REPLACED_DIR));
    }
    location
}

impl Place {
    /// Where it is now.
    pub fn path(&self, data: &UserData, apps: &[SteamApp]) -> Result<PathBuf> {
        match self {
            Self::Library { library } => Ok(libraries::find(data, library)?.dir),
            Self::Settings => Ok(data.user()),
            Self::Logs => Ok(data.logs()),
            Self::Program => std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(Path::to_path_buf))
                .ok_or_else(|| Error::not_found("folder", "Stroma Program")),
            Self::Game { game }
            | Self::GameFolder { game }
            | Self::Mods { game }
            | Self::Profiles { game }
            | Self::Profile { game, .. }
            | Self::Downloads { game }
            | Self::Output { game }
            | Self::Generated { game }
            | Self::Found { game }
            | Self::Replaced { game } => self.in_game(data, apps, &ManagedGame::open(data, game)?),
        }
    }

    /// Where it is in `game`, opened already.
    fn in_game(&self, data: &UserData, apps: &[SteamApp], game: &ManagedGame) -> Result<PathBuf> {
        let setup = &game.setup;
        Ok(match self {
            Self::Game { .. } => setup.dir.clone(),
            Self::GameFolder { .. } => game
                .summary(data, apps)?
                .install
                .ok_or_else(|| Error::not_found("game installed on this PC", game.name.as_str()))?,
            Self::Mods { .. } => setup.mods_dir(),
            Self::Profiles { .. } => setup.profiles_dir(),
            Self::Profile { name, .. } => setup.profile_dir(&setup.existing_profile(name)?),
            Self::Downloads { .. } => game.downloads_dir(data).0,
            Self::Output { .. } => setup.shared_output_dir(),
            Self::Generated { .. } => setup.generated_dir(),
            Self::Found { .. } => setup.found_dir(),
            Self::Replaced { .. } => setup.replaced_dir(),
            Self::Library { .. } | Self::Settings | Self::Logs | Self::Program => return self.path(data, apps),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_a_games_folders_and_finds_each_again() {
        let tmp = tempfile::tempdir().unwrap();
        let data = UserData { dir: tmp.path().join("AppData") };
        data.create_folders().unwrap();
        let app = crate::games::tests::steam_app(&tmp, 7, "Game");
        let folder = app.folder.clone();
        let apps = [app];
        let added = crate::games::add_steam_game(&data, &apps, 7, Some(&tmp.path().join("lib"))).unwrap();
        let game = ManagedGame::open(&data, &added.id).unwrap();
        std::fs::create_dir_all(game.setup.mods_dir().join("A")).unwrap();

        let listed = all(&data, &apps);
        let game_row = &listed[0].children[0];
        let row = |name: &str| game_row.children.iter().find(|l| l.name == name).unwrap();
        assert_eq!(row("Game Folder").path.as_deref(), Some(folder.as_path()));
        assert_eq!(row("Mods").count, Some(1));
        assert_eq!(row("Profiles").children.len(), 1);
        for l in listed.iter().chain([game_row]).chain(&game_row.children).chain(&row("Profiles").children) {
            assert_eq!(l.place.path(&data, &apps).ok(), l.path, "{}", l.name);
        }

        std::fs::remove_dir_all(game.setup.generated_dir()).unwrap();
        let listed = all(&data, &apps);
        let generated = listed[0].children[0].children.last().unwrap();
        assert!(generated.missing && generated.path.is_some());
        let away = Place::Profile { game: added.id, name: "..\\..".into() };
        assert!(away.path(&data, &apps).is_err());
    }
}
