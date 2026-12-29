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

/// The names of the games Stroma starts with mods, for Home.
#[tauri::command]
pub fn known_games() -> Vec<&'static str> {
    crate::plugins::names()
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
    Ok(Some(game))
}

/// Mods Outside Stroma (#75): whether a start of `game` outside Stroma plays its mods. Its folder DLL goes in (its
/// default profile's mods made ready for it) or comes out at once; refused while the game runs. The game as it is now.
#[tauri::command]
pub async fn set_mods_outside(app: tauri::AppHandle, state: State<'_>, game: String, on: bool) -> Answer<Game> {
    set_outside(&app, &state, &game, on).await
}

/// The status bar's colour on `game`'s tabs (#131), `#rrggbb`; none: its artwork's. The game as it is now.
#[tauri::command(async)]
pub fn set_game_color(state: State, game: String, color: Option<String>) -> Answer<Game> {
    let _alone = alone(&game);
    let apps = state.steam_apps(false);
    answer(state.user_data().and_then(|data| {
        let mut managed = ManagedGame::open(data, &game)?;
        managed.set_color(color)?;
        managed.summary(data, &apps)
    }))
}

/// What a game's mods need in its Launch Options in Steam, to put in there by hand (`steam_options.rs`).
#[tauri::command]
pub fn steam_launch_line(state: State, game: String) -> Answer<String> {
    let managed = state.user_data().and_then(|data| ManagedGame::open(data, &game));
    answer(managed.and_then(|managed| crate::steam_options::by_hand(&managed)))
}

/// Opens the game's properties in Steam, where its Launch Options are.
#[tauri::command]
pub fn open_steam_launch_options(state: State, game: String) -> Answer<()> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let app_id = answer(managed.steam_app_id().ok_or_else(|| Error::not_found("Steam game", game.as_str())))?;
    crate::desktop::open_url(&format!("steam://gameproperties/{app_id}"));
    Ok(())
}

/// The game's Launch Options in Steam as they are, and as [`set_steam_options`] would leave them: shown before it is agreed to.
#[tauri::command(async)]
pub fn preview_steam_options(state: State, game: String, on: bool) -> Answer<crate::steam_options::Preview> {
    use crate::steam_options::{preview, Change};
    let change = if on { Change::SetUp } else { Change::TakeOut };
    answer(state.user_data().and_then(|data| preview(data, &ManagedGame::open(data, &game)?, change)))
}

/// Puts what the game's mods need into its Launch Options in Steam (`on`), or takes out what Stroma put there; Steam
/// restarts for it unless nothing has to be changed. The game as it is then.
#[tauri::command]
pub async fn set_steam_options(app: tauri::AppHandle, state: State<'_>, game: String, on: bool) -> Answer<Game> {
    use crate::steam_options::Change;
    let data = answer(state.user_data())?.clone();
    if crate::running::is_running(&game) {
        return Err(Error::refused("Game", game, "it is running: try again once it has closed").to_string());
    }
    let apps = state.steam_apps(false);
    let changed = tauri::async_runtime::spawn_blocking(move || {
        let managed = ManagedGame::open(&data, &game)?;
        let change = if on { Change::SetUp } else { Change::TakeOut };
        crate::progress::report(&app, "steam-options", "Restarting Steam", None);
        let done = crate::steam_options::change(&data, std::slice::from_ref(&managed), change);
        crate::progress::done(&app, "steam-options");
        done?;
        managed.summary(&data, &apps)
    });
    answer(changed.await.map_err(|e| e.to_string())?)
}

async fn set_outside(handle: &tauri::AppHandle, state: &AppState, game: &str, on: bool) -> Answer<Game> {
    const TASK: &str = "mods-outside";
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, game))?;
    answer(state.hold(&data, &managed))?;
    let app = answer(installed(state, &managed, false))?;
    let _at_work = answer(state.work_on(&managed))?; // (its folder stays where it is)
    let id = managed.id.to_string();
    let apps = state.steam_apps(false);
    let handle = handle.clone();
    let changed = tauri::async_runtime::spawn_blocking(move || -> Result<Game> {
        let _to_its_end = crate::games::before_closing();
        // (a launch or Play Vanilla begun meanwhile waits: the note is theirs then)
        let _alone = alone(&id);
        let mut managed = ManagedGame::open(&data, &id)?; // (as the change waited for left it)
        if let Some(busy) = crate::running::busy(&id, &managed.name) {
            return Err(Error::refused(
                "Game",
                managed.name.as_str(),
                format!("{busy}: switch this once it has closed"),
            ));
        }
        // (the mods first: with the DLL in before them, a start would play what an earlier time left there, #83)
        if on && managed.plugin().and_then(stroma_game_api::GamePlugin::folder_dll).is_some() {
            crate::progress::report(&handle, TASK, "Preparing Mods", Some(managed.name.to_string()));
            let ready = managed.make_index_ready(&app.folder);
            crate::progress::done(&handle, TASK);
            ready?;
        }
        managed.set_outside(on)?;
        crate::folder_dll::follow(&data, &managed, Some(&app.folder))?;
        if on {
            managed.keep_index_current(); // (for what changed in the profile meanwhile)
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
    let user = Asker::of(window);
    let message = format!("Playing {game} with mods may get its account banned");
    let detail = format!(
        "{} Stroma loads its own DLL into the game and shows it the mods' files, which {} can't tell from a cheat. \
         Play it offline, or without its anti-cheat where the game allows that.",
        risk.why, risk.what
    );
    let asked = tauri::async_runtime::spawn_blocking(move || {
        // (a ban can't be undone: Enter alone doesn't take the risk)
        user.ask(DialogKind::Warning, &message, &detail, &["&Accept the Risk"], None)
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(asked.is_some())
}

/// Where a game's mods go unless the user picks a folder of their own, for Add Game's question.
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
    let data = answer(state.user_data())?;
    let apps = state.steam_apps(false);
    let app = apps.iter().find(|a| a.app_id == app_id);
    answer(app.ok_or_else(|| Error::not_found("installed Steam game", app_id.to_string())).map(|app| {
        let dir = crate::libraries::dir_for_game(data, &app.folder);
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
