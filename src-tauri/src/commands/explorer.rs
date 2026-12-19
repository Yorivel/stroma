//! The Explorer view (locations.rs).

use super::*;

/// Every library, its games and their folders, and Stroma's own.
#[tauri::command]
pub async fn locations(state: State<'_>) -> Answer<Vec<crate::locations::Location>> {
    let data = answer(state.user_data())?.clone();
    let apps = state.steam_apps(false);
    tauri::async_runtime::spawn_blocking(move || crate::locations::all(&data, &apps)).await.map_err(|e| e.to_string())
}

/// Shows a folder in Explorer, selected.
#[tauri::command]
pub async fn reveal_location(state: State<'_>, place: crate::locations::Place) -> Answer<()> {
    let path = answer(state.user_data().and_then(|data| place.path(data, &state.steam_apps(false))))?;
    reveal_in_windows(path).await
}

/// Opens a terminal in a folder (VS Code's Open in External Terminal).
#[tauri::command]
pub fn open_terminal(state: State, place: crate::locations::Place) -> Answer<()> {
    let path = answer(state.user_data().and_then(|data| place.path(data, &state.steam_apps(false))))?;
    answer(crate::desktop::open_terminal(&path).map_err(crate::error::io("open a terminal in", path)))
}
