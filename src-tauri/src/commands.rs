//! The commands the interface calls (`invoke("name", args)` in TypeScript), and the state they share. Each command
//! is thin: it checks its input, calls the module that does the work, and turns errors into messages the interface
//! can show.
//!
//! The mod list commands work on a game's active profile and answer with the whole [`GameView`] afterwards, so the
//! interface always shows what is saved.

// (Tauri hands commands their state and arguments by value.)
#![allow(clippy::needless_pass_by_value)]

use std::sync::Mutex;

use serde::Serialize;

use crate::error::Result;
use crate::games::{self, Candidate, Game};
use crate::library::load_order::{Entry, LoadOrder};
use crate::library::mod_info::ModInfo;
use crate::library::GameSetup;
use crate::workspace::placement::{self, Notice};
use crate::workspace::settings::Settings;
use crate::workspace::Workspace;

/// What the commands share, kept by Tauri for the app's lifetime.
pub struct State {
    /// The workspace of this run.
    pub workspace: Workspace,
    /// Stroma's settings, written back whenever a command changes them.
    pub settings: Mutex<Settings>,
}

type Cmd<'a> = tauri::State<'a, State>;

/// Turns a core error into the message the interface shows (and logs it).
fn message(e: &crate::error::Error) -> String {
    log::warn!("{e}");
    e.to_string()
}

fn run<T>(result: Result<T>) -> std::result::Result<T, String> {
    result.map_err(|e| message(&e))
}

// --- Workspace

/// The notices about where Stroma.exe was put that the user hasn't dismissed.
#[tauri::command]
pub fn workspace_notices(state: Cmd) -> Vec<Notice> {
    let settings = state.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let notices = placement::notices(&state.workspace.root, &settings.dismissed_notices);
    for n in &notices {
        log::info!("placement notice: {}", n.id);
    }
    notices
}

/// "Don't show again" on a notice: remembered in Settings.toml.
#[tauri::command]
pub fn dismiss_notice(state: Cmd, id: String) -> std::result::Result<(), String> {
    let mut settings = state.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !settings.dismissed_notices.contains(&id) {
        settings.dismissed_notices.push(id.clone());
        run(settings.save(&state.workspace.settings_file()))?;
        log::info!("notice dismissed: {id}");
    }
    Ok(())
}

// --- Games

/// The managed games.
#[tauri::command]
pub fn games(state: Cmd) -> std::result::Result<Vec<Game>, String> {
    run(games::managed(&state.workspace))
}

/// The installed games that could be added.
#[tauri::command]
pub fn game_candidates(state: Cmd) -> std::result::Result<Vec<Candidate>, String> {
    run(games::candidates(&state.workspace))
}

/// Adds an installed Steam game to the library.
#[tauri::command]
pub fn add_game(state: Cmd, app_id: u32) -> std::result::Result<Game, String> {
    run(games::add_steam_game(&state.workspace, app_id))
}

// --- A game's mod list

/// A profile, for the side bar.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileView {
    name: String,
    enabled_count: usize,
}

/// One line of the mod list.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    /// The mod's folder name, or the separator's label.
    name: String,
    is_separator: bool,
    enabled: bool,
    /// 1 = loaded first; separators have none.
    priority: Option<usize>,
    version: Option<String>,
    /// The mod's folder is gone.
    missing: bool,
}

/// Everything the mod list shows for a game.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    game: Game,
    profiles: Vec<ProfileView>,
    entries: Vec<EntryView>,
}

fn game_of(ws: &Workspace, name: &str) -> Result<Game> {
    games::managed(ws)?
        .into_iter()
        .find(|g| g.name == name)
        .ok_or_else(|| crate::error::Error::NotFound { what: "game", name: name.to_owned() })
}

fn view(ws: &Workspace, name: &str) -> Result<GameView> {
    let game = game_of(ws, name)?;
    let setup = games::setup(ws, name)?;
    let mut profiles = Vec::new();
    for p in setup.profile_names()? {
        let (order, _) = setup.load_order(&p)?;
        let enabled_count = order.entries.iter().filter(|e| matches!(e, Entry::Mod { enabled: true, .. })).count();
        profiles.push(ProfileView { name: p, enabled_count });
    }
    let (order, report) = setup.load_order(&game.profile)?;
    let mut priority = 0;
    let entries = order
        .entries
        .iter()
        .map(|e| match e {
            Entry::Separator { separator } => EntryView {
                name: separator.clone(),
                is_separator: true,
                enabled: true,
                priority: None,
                version: None,
                missing: false,
            },
            Entry::Mod { name, enabled } => {
                priority += 1;
                let missing = report.missing.contains(name);
                let version = if missing {
                    None
                } else {
                    ModInfo::load(&setup.mods_dir().join(name)).ok().and_then(|i| i.version)
                };
                EntryView {
                    name: name.clone(),
                    is_separator: false,
                    enabled: *enabled,
                    priority: Some(priority),
                    version,
                    missing,
                }
            }
        })
        .collect();
    Ok(GameView { game, profiles, entries })
}

/// Changes the active profile's load order with `edit`, saves it and answers with the new view.
fn edit_order(ws: &Workspace, name: &str, edit: impl FnOnce(&mut LoadOrder) -> Result<()>) -> Result<GameView> {
    let game = game_of(ws, name)?;
    let setup: GameSetup = games::setup(ws, name)?;
    let (mut order, _) = setup.load_order(&game.profile)?;
    edit(&mut order)?;
    setup.save_load_order(&game.profile, &order)?;
    view(ws, name)
}

/// The mod list of a game's active profile.
#[tauri::command]
pub fn game_view(state: Cmd, game: String) -> std::result::Result<GameView, String> {
    run(view(&state.workspace, &game))
}

/// Turns a mod on or off.
#[tauri::command]
pub fn set_mod_enabled(state: Cmd, game: String, name: String, enabled: bool) -> std::result::Result<GameView, String> {
    log::info!("{game}: {name} {}", if enabled { "on" } else { "off" });
    run(edit_order(&state.workspace, &game, |o| o.set_enabled(&name, enabled)))
}

/// Moves an entry (positions in the list as it is).
#[tauri::command]
pub fn move_entry(state: Cmd, game: String, from: usize, to: usize) -> std::result::Result<GameView, String> {
    log::debug!("{game}: entry {from} -> {to}");
    run(edit_order(&state.workspace, &game, |o| o.move_entry(from, to)))
}

/// Adds a separator at a position.
#[tauri::command]
pub fn add_separator(state: Cmd, game: String, label: String, at: usize) -> std::result::Result<GameView, String> {
    run(edit_order(&state.workspace, &game, |o| o.add_separator(&label, at)))
}

/// Renames a separator.
#[tauri::command]
pub fn rename_separator(state: Cmd, game: String, old: String, new: String) -> std::result::Result<GameView, String> {
    run(edit_order(&state.workspace, &game, |o| o.rename_separator(&old, &new)))
}

/// Removes a separator (its mods stay where they are).
#[tauri::command]
pub fn remove_separator(state: Cmd, game: String, label: String) -> std::result::Result<GameView, String> {
    run(edit_order(&state.workspace, &game, |o| o.remove_separator(&label)))
}

/// Switches the active profile.
#[tauri::command]
pub fn switch_profile(state: Cmd, game: String, profile: String) -> std::result::Result<GameView, String> {
    run(games::set_profile(&state.workspace, &game, &profile).and_then(|()| view(&state.workspace, &game)))
}

/// Creates a profile (empty, or a copy of another) and switches to it.
#[tauri::command]
pub fn create_profile(
    state: Cmd,
    game: String,
    name: String,
    copy_of: Option<String>,
) -> std::result::Result<GameView, String> {
    let ws = &state.workspace;
    run(games::setup(ws, &game)
        .and_then(|s| match &copy_of {
            Some(from) => s.copy_profile(from, &name),
            None => s.create_profile(&name),
        })
        .and_then(|created| games::set_profile(ws, &game, &created))
        .and_then(|()| view(ws, &game)))
}

/// Renames a profile (and keeps it active if it was).
#[tauri::command]
pub fn rename_profile(state: Cmd, game: String, old: String, new: String) -> std::result::Result<GameView, String> {
    let ws = &state.workspace;
    run((|| {
        let active = game_of(ws, &game)?.profile == old;
        let renamed = games::setup(ws, &game)?.rename_profile(&old, &new)?;
        if active {
            games::set_profile(ws, &game, &renamed)?;
        }
        view(ws, &game)
    })())
}

/// Deletes a profile; when it was active, the first remaining one becomes active.
#[tauri::command]
pub fn delete_profile(state: Cmd, game: String, profile: String) -> std::result::Result<GameView, String> {
    let ws = &state.workspace;
    run((|| {
        let setup = games::setup(ws, &game)?;
        let active = game_of(ws, &game)?.profile == profile;
        setup.delete_profile(&profile)?;
        if active {
            let first = setup.profile_names()?.into_iter().next().unwrap_or_default();
            games::set_profile(ws, &game, &first)?;
        }
        view(ws, &game)
    })())
}
