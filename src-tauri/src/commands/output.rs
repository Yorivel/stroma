//! The log (the Output view).

use super::*;

/// This run's log lines so far; new ones come as `log-line` events.
#[tauri::command]
pub fn log_lines() -> Vec<crate::logging::LogLine> {
    crate::logging::lines()
}

/// The games with a log to show (`game_log.rs`), by id.
#[tauri::command]
pub async fn game_logs(state: State<'_>) -> Answer<Vec<String>> {
    let data = answer(state.user_data())?;
    let logged = games::all(data).into_iter().filter(|g| crate::game_log::exists(&g.setup));
    Ok(logged.map(|g| g.id.to_string()).collect())
}

/// What the log of `game`'s last run says from byte `from` on. Asked for again and again while it is shown and the
/// game runs: the game keeps the log open, and Windows tells of a write only once a file is closed.
#[tauri::command]
pub async fn game_log(state: State<'_>, game: String, from: u64) -> Answer<crate::game_log::Part> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    answer(crate::game_log::read(&managed.setup, from))
}

/// The folder and the name of the log shown: Stroma's own, or the last run's of `game`.
fn log_place(state: &AppState, game: Option<&str>) -> Result<(std::path::PathBuf, &'static str)> {
    let data = state.user_data()?;
    Ok(match game {
        None => (data.logs(), crate::logging::FILE),
        Some(game) => (ManagedGame::open(data, game)?.setup.generated_dir(), crate::folder_dll::LOG),
    })
}

/// The Output view's gear ("Set Log Level..."): the level logged now (its menu ticks it).
#[tauri::command]
pub fn log_level() -> settings::LogLevel {
    let now = crate::logging::level();
    settings::LogLevel::ALL.into_iter().find(|l| l.filter() == now).unwrap_or_default()
}

/// One of the gear's levels: logged from now on, until Stroma closes.
#[tauri::command]
pub fn set_log_level(level: settings::LogLevel) {
    crate::logging::set_level(level.filter());
}

/// The Output view's "Open Log File": the log shown, in the app Windows opens `.log` files with.
#[tauri::command]
pub async fn open_log_file(window: tauri::WebviewWindow, state: State<'_>, game: Option<String>) -> Answer<()> {
    let (folder, name) = answer(log_place(&state, game.as_deref()))?;
    open_in_windows(window, folder.join(name)).await
}

/// The Output view's "Open Logs Folder": the folder of the log shown, in Explorer (the older ones are beside it).
#[tauri::command]
pub async fn open_logs_folder(window: tauri::WebviewWindow, state: State<'_>, game: Option<String>) -> Answer<()> {
    let (folder, _) = answer(log_place(&state, game.as_deref()))?;
    open_in_windows(window, folder).await
}

/// Settings.toml changed on disk (edited by hand while Stroma runs, or Stroma's own save): it is read again and, if
/// that changed the settings, the interface gets them (`settings-changed`); what doesn't fit is told once
/// (`settings-problems`).
pub fn settings_file_changed(app: &tauri::AppHandle) {
    use tauri::{Emitter, Manager};
    let state = app.state::<AppState>();
    let Ok(data) = state.user_data() else { return };
    let (changed, problems) = {
        let mut settings = state.settings();
        let (read, problems) = Settings::reload(&data.settings_file(), &settings);
        let changed = (read != *settings).then(|| read.clone());
        *settings = read;
        (changed, problems)
    };
    if let Some(settings) = changed {
        log::info!("Settings.toml changed outside Stroma: read again");
        if let Err(e) = app.emit("settings-changed", SettingsView::of(&settings)) {
            log::warn!("settings-changed: {e}");
        }
    }
    let mut last = lock(&state.reload_problems);
    if problems != *last {
        let new: Vec<&String> = problems.iter().filter(|p| !last.contains(p)).collect();
        for problem in &new {
            log::warn!("{problem}");
        }
        if !new.is_empty() {
            if let Err(e) = app.emit("settings-problems", &new) {
                log::warn!("settings-problems: {e}");
            }
        }
        *last = problems;
    }
}
