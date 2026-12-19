//! Games.

use super::*;

/// The managed games.
#[tauri::command]
pub fn games(state: State) -> Answer<Vec<Game>> {
    answer(state.user_data().and_then(|data| games::managed(data, &state.steam_apps(false))))
}

/// A game on the Home page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeGame {
    game: Game,
    profiles: Vec<ProfileView>,
    /// How many mods it has (on or off), as the profile in use lists them.
    mods: usize,
    /// How many mods a game update left a note on.
    notes: usize,
    /// When it was last played, however it was started (seconds since 1970).
    last_played: Option<u64>,
}

/// The managed games as the Home page shows them. Read only: no game is taken hold of or brought in step.
#[tauri::command]
pub async fn home(app: tauri::AppHandle) -> Answer<Vec<HomeGame>> {
    tauri::async_runtime::spawn_blocking(move || {
        let state: State = tauri::Manager::state(&app);
        let data = answer(state.user_data())?;
        let apps = state.steam_apps(true); // (when each was last played)
        let games = answer(games::managed(data, &apps))?;
        Ok(games.into_iter().map(|game| home_game(data, &apps, game)).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// One game of [`home`]; what can't be read is logged and shows as none.
fn home_game(data: &UserData, apps: &[SteamApp], game: Game) -> HomeGame {
    let last_played = apps.iter().find(|a| a.app_id == game.app_id).and_then(|a| a.last_played);
    let read = ManagedGame::open(data, &game.id).and_then(|g| {
        let mods = g.setup.saved_load_order(&FolderName::new(&game.profile)?)?;
        let mods = mods.entries.iter().filter(|e| matches!(e, Entry::Mod { .. })).count();
        Ok((profile_views(&g)?, mods, crate::games::update::notes(&g.setup)?.len()))
    });
    let (profiles, mods, notes) = read.unwrap_or_else(|e| {
        log::warn!("home, {}: {e}", game.name);
        (Vec::new(), 0, 0)
    });
    HomeGame { game, profiles, mods, notes, last_played }
}

/// A game's picture from Steam's own cache, as it is there (empty: Steam has none).
#[tauri::command]
pub async fn game_art(app_id: u32, art: steam::Art) -> tauri::ipc::Response {
    let read = tauri::async_runtime::spawn_blocking(move || {
        let file = steam::art(&steam::steam_folder()?, app_id, art)?;
        std::fs::read(file).ok()
    });
    tauri::ipc::Response::new(read.await.ok().flatten().unwrap_or_default())
}

/// The installed games that could be added (Steam is asked again: a game may have been installed meanwhile).
#[tauri::command]
pub fn game_candidates(state: State) -> Answer<Vec<Candidate>> {
    answer(state.user_data().and_then(|data| games::candidates(data, &state.steam_apps(true))))
}

/// Adds an installed Steam game: its mods in `own` (a folder of the user's own) or, without one, its drive's library.
#[tauri::command]
pub fn add_game(state: State, app_id: u32, own: Option<String>) -> Answer<Game> {
    let own = own.map(std::path::PathBuf::from);
    answer(
        state
            .user_data()
            .and_then(|data| games::add_steam_game(data, &state.steam_apps(false), app_id, own.as_deref())),
    )
}

/// Where a game's mods go unless the user picks a folder of their own: its drive's library, for Add Game's question.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePlace {
    /// `D:\StromaLibrary`.
    dir: String,
    /// Free space on that drive, in bytes; None when Windows doesn't say.
    free: Option<u64>,
}

/// [`GamePlace`] for the installed Steam game `app_id`.
#[tauri::command]
pub fn game_place(state: State, app_id: u32) -> Answer<GamePlace> {
    let apps = state.steam_apps(false);
    let app = apps.iter().find(|a| a.app_id == app_id);
    answer(app.ok_or_else(|| Error::not_found("installed Steam game", app_id.to_string())).map(|app| {
        let dir = crate::user_data::placement::default_library(&app.folder);
        GamePlace { free: crate::desktop::disk_space(&dir).map(|s| s.free), dir: dir.display().to_string() }
    }))
}

/// Windows' folder picker for a folder of the user's own to keep a game's mods in; None when cancelled.
#[tauri::command]
pub async fn pick_own_folder(window: tauri::WebviewWindow, game: String) -> Answer<Option<String>> {
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    tauri::async_runtime::spawn_blocking(move || {
        let title = format!("Choose a Folder for {game}'s Mods");
        crate::desktop::pick_folder(hwnd, &title, std::path::Path::new("")).map(|d| d.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())
}
