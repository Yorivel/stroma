//! The games Stroma manages: finding them (Steam for now), adding one to the library, and where each is installed on
//! this PC.
//!
//! A managed game has a folder in `Stroma\Library\` named after it, holding its setup (`crate::library`) and
//! `Game.toml`: the store, the app id and the active profile, which travel with the workspace. Where the game is
//! installed is machine-specific, so it lives in `Stroma\System\This PC\Games.toml`; on another PC the game is found
//! again through its store by app id.
//!
//! - [`steam`]: Steam's libraries and installed games.
//! - [`vdf`]: Valve's text format, which Steam's files use.

pub mod steam;
pub mod vdf;

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::files;
use crate::library::{GameSetup, FIRST_PROFILE};
use crate::workspace::Workspace;
use steam::SteamApp;

/// What Stroma knows about a game it supports by name (game support proper moves to plugins, milestone M7).
#[derive(Debug, Clone, Copy)]
pub struct Definition {
    /// Steam's app id.
    pub steam_app_id: u32,
    /// The game's exe, relative to its install folder (its version info names the game).
    pub exe: &'static str,
}

/// The games Stroma has a definition for.
pub const DEFINITIONS: &[Definition] = &[Definition { steam_app_id: 3_321_460, exe: r"bin64\CrimsonDesert.exe" }];

/// The definition for a Steam app, if Stroma has one.
pub fn definition_for(app_id: u32) -> Option<&'static Definition> {
    DEFINITIONS.iter().find(|d| d.steam_app_id == app_id)
}

/// `Game.toml`: the game's identity and state that travel with the workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct GameFile {
    /// Where it comes from ("steam").
    pub store: String,
    /// The store's id for it.
    pub app_id: u32,
    /// The profile in use.
    pub profile: String,
}

const GAME_HEADER: &str =
    "This game's identity and state. It travels with the workspace: where the game is installed on
a PC is kept in Stroma\\System\\This PC\\Games.toml instead. Edit it while Stroma is closed.";
const GAME_NOTES: &[(&str, &str)] = &[
    ("store", "The store it comes from: steam."),
    ("app-id", "The store's id for it (Steam: the number in its store page's address)."),
    ("profile", "The profile in use: the name of a folder in Profiles."),
];

/// `This PC\Games.toml`: where each managed game is installed on this PC, by its library folder.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ThisPc {
    #[serde(default)]
    games: BTreeMap<String, InstalledAt>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct InstalledAt {
    install: PathBuf,
}

const THIS_PC_HEADER: &str = "Where the managed games are installed on this PC (the only file with full paths: it stays
with this PC). Stroma fills it in by asking each game's store, and again when a game moves.";

/// A managed game as the interface sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    /// Its folder name in `Stroma\Library\` (also its display name).
    pub name: String,
    /// The store and its id.
    pub store: String,
    /// The store's id for it.
    pub app_id: u32,
    /// The profile in use.
    pub profile: String,
    /// Where it is installed on this PC, if found.
    pub install: Option<PathBuf>,
    /// The installed build, if the store says.
    pub build_id: Option<String>,
    /// Whether Stroma has a definition for it.
    pub supported: bool,
}

/// An installed game that could be added, for the "Add a Game" list.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// The name it will get.
    pub name: String,
    /// Steam's app id.
    pub app_id: u32,
    /// Whether Stroma has a definition for it.
    pub supported: bool,
    /// Whether it is in the library already.
    pub managed: bool,
}

fn this_pc_file(ws: &Workspace) -> PathBuf {
    ws.this_pc().join("Games.toml")
}

fn load_this_pc(ws: &Workspace) -> ThisPc {
    files::read_toml(&this_pc_file(ws))
        .unwrap_or_else(|e| {
            log::warn!("games: {e}");
            None
        })
        .unwrap_or_default()
}

/// The name a Steam game gets: the exe's own name for a supported game, else Steam's, made fit for a folder name
/// (`The Witcher 3: Wild Hunt` becomes `The Witcher 3 - Wild Hunt`).
pub fn name_for(app: &SteamApp) -> String {
    let from_exe = definition_for(app.app_id).and_then(|d| crate::desktop::exe_product_name(&app.folder.join(d.exe)));
    let name = from_exe.unwrap_or_else(|| app.name.clone());
    folder_safe(&name)
}

/// Makes a name usable as a Windows folder name: `: ` becomes ` - `, other characters Windows refuses are dropped.
fn folder_safe(name: &str) -> String {
    let replaced = name.replace(": ", " - ");
    let kept: String =
        replaced.chars().filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')).collect();
    let trimmed = kept.trim().trim_end_matches('.').trim().to_owned();
    if files::folder_name(&trimmed).is_ok() {
        trimmed
    } else {
        format!("{trimmed} (game)")
    }
}

/// The managed games, in name order, each with where it is installed on this PC (found again through Steam when
/// the record is missing or stale, and the record updated).
pub fn managed(ws: &Workspace) -> Result<Vec<Game>> {
    let mut this_pc = load_this_pc(ws);
    let mut steam_apps: Option<Vec<SteamApp>> = None;
    let mut changed = false;
    let mut games = Vec::new();
    let Ok(entries) = std::fs::read_dir(ws.library()) else { return Ok(games) };
    for entry in entries.flatten() {
        let dir = entry.path();
        let Some(file) = files::read_toml::<GameFile>(&dir.join("Game.toml"))? else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        let recorded = this_pc.games.get(&name).map(|r| r.install.clone()).filter(|p| p.is_dir());
        let apps = steam_apps.get_or_insert_with(steam::installed_apps);
        let app = apps.iter().find(|a| a.app_id == file.app_id);
        let install = recorded.or_else(|| app.map(|a| a.folder.clone()));
        if let Some(path) = &install {
            if this_pc.games.get(&name).map(|r| &r.install) != Some(path) {
                this_pc.games.insert(name.clone(), InstalledAt { install: path.clone() });
                changed = true;
                log::info!("games: {name} found through Steam");
            }
        } else {
            log::warn!("games: {name} isn't installed on this PC (Steam app {})", file.app_id);
        }
        games.push(Game {
            name,
            store: file.store,
            app_id: file.app_id,
            profile: file.profile,
            install,
            build_id: app.and_then(|a| a.build_id.clone()),
            supported: definition_for(file.app_id).is_some(),
        });
    }
    if changed {
        files::write_toml(&this_pc_file(ws), &this_pc, THIS_PC_HEADER, &[])?;
    }
    games.sort_by_key(|g| g.name.to_lowercase());
    Ok(games)
}

/// The installed Steam games, for the "Add a Game" list: supported ones first, then by name.
pub fn candidates(ws: &Workspace) -> Result<Vec<Candidate>> {
    let managed: Vec<u32> = managed(ws)?.iter().map(|g| g.app_id).collect();
    let mut list: Vec<Candidate> = steam::installed_apps()
        .iter()
        .map(|app| Candidate {
            name: name_for(app),
            app_id: app.app_id,
            supported: definition_for(app.app_id).is_some(),
            managed: managed.contains(&app.app_id),
        })
        .collect();
    list.sort_by(|a, b| b.supported.cmp(&a.supported).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(list)
}

/// Adds an installed Steam game to the library: its folder, setup and records. Adding one that is managed already
/// returns it as it is.
pub fn add_steam_game(ws: &Workspace, app_id: u32) -> Result<Game> {
    if let Some(game) = managed(ws)?.into_iter().find(|g| g.app_id == app_id) {
        return Ok(game);
    }
    let app = steam::installed_apps()
        .into_iter()
        .find(|a| a.app_id == app_id)
        .ok_or_else(|| Error::NotFound { what: "installed Steam game", name: app_id.to_string() })?;
    let base = name_for(&app);
    let mut name = base.clone();
    let mut n = 2;
    while ws.library().join(&name).exists() {
        name = format!("{base} ({n})");
        n += 1;
    }
    let dir = ws.library().join(&name);
    GameSetup::at(&dir).create_folders()?;
    let file = GameFile { store: "steam".into(), app_id, profile: FIRST_PROFILE.into() };
    files::write_toml(&dir.join("Game.toml"), &file, GAME_HEADER, GAME_NOTES)?;
    let mut this_pc = load_this_pc(ws);
    this_pc.games.insert(name.clone(), InstalledAt { install: app.folder.clone() });
    files::write_toml(&this_pc_file(ws), &this_pc, THIS_PC_HEADER, &[])?;
    log::info!("games: added {name} (Steam app {app_id})");
    managed(ws)?.into_iter().find(|g| g.name == name).ok_or(Error::NotFound { what: "game", name })
}

/// A managed game's setup folder.
pub fn setup(ws: &Workspace, name: &str) -> Result<GameSetup> {
    let dir = ws.library().join(name);
    if dir.join("Game.toml").is_file() {
        Ok(GameSetup::at(dir))
    } else {
        Err(Error::NotFound { what: "game", name: name.to_owned() })
    }
}

/// Switches a game's active profile (it must exist).
pub fn set_profile(ws: &Workspace, name: &str, profile: &str) -> Result<()> {
    let game = setup(ws, name)?;
    if !game.profile_names()?.iter().any(|p| p == profile) {
        return Err(Error::NotFound { what: "profile", name: profile.to_owned() });
    }
    let path = game.dir.join("Game.toml");
    let mut file: GameFile =
        files::read_toml(&path)?.ok_or_else(|| Error::NotFound { what: "game", name: name.to_owned() })?;
    if file.profile != profile {
        log::info!("{name}: profile {} -> {profile}", file.profile);
        profile.clone_into(&mut file.profile);
        files::write_toml(&path, &file, GAME_HEADER, GAME_NOTES)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_safe_names() {
        assert_eq!(folder_safe("Crimson Desert"), "Crimson Desert");
        assert_eq!(folder_safe("The Witcher 3: Wild Hunt"), "The Witcher 3 - Wild Hunt");
        assert_eq!(folder_safe("Skyrim Special Edition: Creation Kit"), "Skyrim Special Edition - Creation Kit");
        assert_eq!(folder_safe("What? Game*"), "What Game");
        assert_eq!(folder_safe("CON"), "CON (game)");
    }

    #[test]
    fn profiles_switch_only_to_existing_ones() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = Workspace { root: tmp.path().to_owned() };
        ws.create_folders().unwrap();
        let dir = ws.library().join("Test Game");
        GameSetup::at(&dir).create_folders().unwrap();
        let file = GameFile { store: "steam".into(), app_id: 1, profile: FIRST_PROFILE.into() };
        files::write_toml(&dir.join("Game.toml"), &file, GAME_HEADER, GAME_NOTES).unwrap();
        GameSetup::at(&dir).create_profile("Testing").unwrap();
        set_profile(&ws, "Test Game", "Testing").unwrap();
        let back: GameFile = files::read_toml(&dir.join("Game.toml")).unwrap().unwrap();
        assert_eq!(back.profile, "Testing");
        assert!(set_profile(&ws, "Test Game", "Nope").is_err());
        assert!(setup(&ws, "Other").is_err());
    }
}
