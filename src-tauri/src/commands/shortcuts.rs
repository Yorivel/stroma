//! Keyboard shortcuts (Keybindings.toml).

use super::*;

/// What [`keybindings`] and [`edit_keybindings`] answer, and `keybindings-changed` carries: the file's entries, and a
/// line for each that didn't fit (the interface shows each once).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct KeybindingsView {
    pub(super) entries: Vec<Keybinding>,
    pub(super) problems: Vec<String>,
}

/// The user's shortcuts from Keybindings.toml.
#[tauri::command]
pub fn keybindings(state: State) -> KeybindingsView {
    lock(&state.keybindings).clone()
}

/// The Keyboard Shortcuts page's changes: `remove` taken out of Keybindings.toml, `add` added (the page works out
/// which, as VS Code's keybinding editing does). Answers with the file's entries as they are now.
#[tauri::command]
pub fn edit_keybindings(state: State, remove: Vec<Keybinding>, add: Vec<Keybinding>) -> Answer<KeybindingsView> {
    answer(edit_keybindings_file(&state, &remove, &add))
}

fn edit_keybindings_file(state: &AppState, remove: &[Keybinding], add: &[Keybinding]) -> Result<KeybindingsView> {
    let path = state.user_data()?.keybindings_file();
    let mut view = lock(&state.keybindings);
    keybindings::edit(&path, remove, add)?;
    let (entries, problems) = keybindings::load(&path);
    log::info!("keyboard shortcuts changed: {} removed, {} added", remove.len(), add.len());
    *view = KeybindingsView { entries, problems };
    Ok(view.clone())
}

/// The Keyboard Shortcuts page's "Open Keyboard Shortcuts (TOML)": Keybindings.toml as `open_settings_file` opens
/// Settings.toml; written first (its header and no entries) when it doesn't exist yet.
#[tauri::command]
pub async fn open_keybindings_file(window: tauri::WebviewWindow, state: State<'_>) -> Answer<()> {
    let path = match state.user_data() {
        Ok(data) => data.keybindings_file(),
        Err(e) => return answer(Err(e)),
    };
    if !path.exists() {
        if let Err(e) = keybindings::edit(&path, &[], &[]) {
            return answer(Err(e));
        }
    }
    open_in_windows(window, path).await
}

/// Keybindings.toml changed on disk: read again; if that changed anything, the interface gets it
/// (`keybindings-changed`).
pub fn keybindings_file_changed(app: &tauri::AppHandle) {
    use tauri::{Emitter, Manager};
    let state = app.state::<AppState>();
    let Ok(data) = state.user_data() else { return };
    let mut view = lock(&state.keybindings);
    let (entries, problems) = keybindings::reload(&data.keybindings_file(), &view.entries);
    let read = KeybindingsView { entries, problems };
    if read == *view {
        return;
    }
    log::info!("Keybindings.toml changed: read again");
    for problem in read.problems.iter().filter(|p| !view.problems.contains(p)) {
        log::warn!("{problem}");
    }
    *view = read;
    if let Err(e) = app.emit("keybindings-changed", &*view) {
        log::warn!("keybindings-changed: {e}");
    }
}

/// Settings.toml's path, the file written first when missing.
pub(super) fn settings_file_written(state: &AppState) -> Result<std::path::PathBuf> {
    let path = state.user_data()?.settings_file();
    if !path.exists() {
        state.settings().write(&path)?;
    }
    Ok(path)
}

/// Changes the settings and writes what changed (only that, in place); on a copy, so a failed write leaves them as
/// they were.
pub(super) fn change_settings(state: &AppState, change: impl FnOnce(&mut Settings)) -> Result<()> {
    let data = state.user_data()?;
    let mut settings = state.settings();
    let mut changed = settings.clone();
    change(&mut changed);
    if changed != *settings {
        changed.save_changes(&settings, &data.settings_file())?;
        *settings = changed;
    }
    Ok(())
}

/// "Don't Show Again" on a notice: remembered in Settings.toml.
#[tauri::command]
pub fn dismiss_notice(state: State, id: String) -> Answer<()> {
    answer(dismiss(&state, id))
}

pub(super) fn dismiss(state: &AppState, id: String) -> Result<()> {
    state.user_data()?;
    if !placement::is_id(&id) {
        return Err(Error::not_found("notice", id));
    }
    change_settings(state, |s| {
        if !s.dismissed_notices.contains(&id) {
            s.dismissed_notices.push(id);
            s.set.insert("dismissed-notices".into());
        }
    })?;
    log::info!("notice dismissed");
    Ok(())
}
