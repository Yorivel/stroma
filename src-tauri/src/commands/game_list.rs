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
/// A game whose anti-cheat may ban for mods is added only once the player accepts the risk (#59): None when not.
#[tauri::command]
pub async fn add_game(
    window: tauri::WebviewWindow,
    state: State<'_>,
    app_id: u32,
    own: Option<String>,
) -> Answer<Option<Game>> {
    let data = answer(state.user_data())?.clone();
    let apps = state.steam_apps(false);
    let app = answer(games::find_app(&apps, app_id))?;
    let risk = crate::anticheat::risk(app_id, &app.folder);
    if let Some(risk) = &risk {
        if !accepts_anti_cheat(&window, &app.name, risk).await? {
            return Ok(None);
        }
    }
    let own = own.map(std::path::PathBuf::from);
    let game = answer(games::add_steam_game(&data, &apps, app_id, own.as_deref()))?;
    if let Some(risk) = risk {
        answer(ManagedGame::open(&data, &game.id).and_then(|mut m| m.accept_anti_cheat(&risk.what)))?;
    }
    if game.outside == games::Outside::Unasked {
        if let Some(on) = asks_outside(&window, &game.name).await? {
            return Ok(Some(set_outside(&state, &game.id, on).await?));
        }
    }
    Ok(Some(game))
}

/// Asks whether `game` should play its mods when it is started outside Stroma (#75): Some(true) or Some(false) as
/// answered, None when the question was put off (Cancel: asked again at Stroma's next start).
pub(super) async fn asks_outside(window: &tauri::WebviewWindow, game: &str) -> Answer<Option<bool>> {
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let message = format!("Also play {game}'s mods when it's started outside Stroma?");
    let detail = "Started from Steam, a shortcut or a launcher, the game then plays the mods of its default profile,                   as from Stroma: a small DLL of Stroma's stays in its folder. Play Vanilla takes it out for that run.                   The game's right-click menu switches this (Mods Outside Stroma)."
        .to_owned();
    let asked = tauri::async_runtime::spawn_blocking(move || {
        crate::desktop::ask(hwnd, crate::desktop::DialogKind::Info, &message, &detail, &["&Turn On", "&Keep It Off"], 0)
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(asked.map(|button| button == 0))
}

/// Asks about Mods Outside Stroma for a game added before Stroma asked (#75), once at Stroma's start, and sets it up as
/// answered. The game as it is now (unchanged when the question was put off).
#[tauri::command]
pub async fn ask_mods_outside(window: tauri::WebviewWindow, state: State<'_>, game: String) -> Answer<Game> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    match asks_outside(&window, &managed.name).await? {
        Some(on) => set_outside(&state, &game, on).await,
        None => answer(managed.summary(&data, &state.steam_apps(false))),
    }
}

/// Mods Outside Stroma (#75): whether a start of `game` outside Stroma plays its mods. Its folder DLL goes in (its
/// default profile's mods made ready for it) or comes out at once; refused while the game runs. The game as it is now.
#[tauri::command]
pub async fn set_mods_outside(state: State<'_>, game: String, on: bool) -> Answer<Game> {
    set_outside(&state, &game, on).await
}

async fn set_outside(state: &AppState, game: &str, on: bool) -> Answer<Game> {
    if crate::running::is_running(game) {
        return Err(Error::refused("Game", game, "it is running: switch this once it has closed").to_string());
    }
    let data = answer(state.user_data())?.clone();
    let mut managed = answer(ManagedGame::open(&data, game))?;
    answer(state.hold(&data, &managed))?;
    let app = answer(installed(state, &managed, false))?;
    answer(managed.set_outside(on))?;
    let apps = state.steam_apps(false);
    let changed = tauri::async_runtime::spawn_blocking(move || -> Result<Game> {
        crate::folder_dll::follow(&data, &managed, Some(&app.folder))?;
        if on {
            managed.keep_index_current(); // (the default profile's mods, ready for the next start)
        }
        managed.summary(&data, &apps)
    });
    answer(changed.await.map_err(|e| e.to_string())?)
}

/// Asks the player to accept that playing `game` with mods may get its account banned (#59): Windows' warning, as
/// VS Code's native confirmations.
pub(super) async fn accepts_anti_cheat(
    window: &tauri::WebviewWindow,
    game: &str,
    risk: &crate::anticheat::Risk,
) -> Answer<bool> {
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let message = format!("Playing {game} with mods may get its account banned");
    let detail = format!(
        "{} Stroma loads its own DLL into the game and shows it the mods' files, which {} can't tell from a cheat. \
         Play it offline, or without its anti-cheat where the game allows that.",
        risk.why, risk.what
    );
    let asked = tauri::async_runtime::spawn_blocking(move || {
        crate::desktop::ask(hwnd, crate::desktop::DialogKind::Warning, &message, &detail, &["&Accept the Risk"], 0)
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(asked.is_some())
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
