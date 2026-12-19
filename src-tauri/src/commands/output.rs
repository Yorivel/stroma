//! The log (the Output view).

use super::*;

/// This run's log lines so far; new ones come as `log-line` events.
#[tauri::command]
pub fn log_lines() -> Vec<crate::logging::LogLine> {
    crate::logging::lines()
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

/// The Output view's "Open Log File": `stroma.log` in the app Windows opens `.log` files with.
#[tauri::command]
pub async fn open_log_file(window: tauri::WebviewWindow, state: State<'_>) -> Answer<()> {
    match state.user_data() {
        Ok(data) => open_in_windows(window, data.logs().join(crate::logging::FILE)).await,
        Err(e) => answer(Err(e)),
    }
}

/// The Output view's "Open Logs Folder": `%APPDATA%\Stroma\Logs` in Explorer (the file and the older ones, to send).
#[tauri::command]
pub async fn open_logs_folder(window: tauri::WebviewWindow, state: State<'_>) -> Answer<()> {
    match state.user_data() {
        Ok(data) => open_in_windows(window, data.logs()).await,
        Err(e) => answer(Err(e)),
    }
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
