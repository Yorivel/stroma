//! Updates (update.rs).

use super::*;

type UpdaterState<'a> = tauri::State<'a, crate::update::Updater>;

/// Where updates stand, and whether this build looks for them at all (with `update-mode` none, the menus leave
/// "Check for Updates..." out, as VS Code's).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateView {
    state: crate::update::UpdateState,
    enabled: bool,
}

/// The update state now (later changes come as `update-state` events).
#[tauri::command]
pub fn update_state(updater: UpdaterState, state: State) -> UpdateView {
    let on = updater.enabled() && state.update_mode() != settings::UpdateMode::None;
    UpdateView { state: updater.state(), enabled: on }
}

/// "Check for Updates...": finding none says so, as VS Code's.
#[tauri::command]
pub async fn check_for_updates(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    updater: UpdaterState<'_>,
) -> Answer<()> {
    let found = answer(updater.check(&app).await)?;
    if !found {
        let user = Asker::of(&window);
        tauri::async_runtime::spawn_blocking(move || {
            user.tell(DialogKind::Info, "There are currently no updates available.", "");
        });
    }
    Ok(())
}

/// The update button while an update is available but not downloaded: download the newest (`latest.json` read again:
/// a release may have come out since the update was found, and downloading the one before it only to find this one
/// at the next start is a second update for nothing).
#[tauri::command]
pub async fn download_update(app: tauri::AppHandle, updater: UpdaterState<'_>) -> Answer<()> {
    answer(updater.check(&app).await).map(|_| ())
}

/// "Restart to Update": a newer release than the one waiting downloads in its place first (`latest.json` read again;
/// failing, the waiting one goes in); then the new exe in place, and it starts and takes over from this window
/// (`handoff.rs`).
#[tauri::command]
pub async fn restart_to_update(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    updater: UpdaterState<'_>,
) -> Answer<()> {
    if let Err(e) = updater.check(&app).await {
        log::warn!("{}", e.log_line());
    }
    let exe = answer(updater.apply(&app))?;
    answer(crate::handoff::start(&app, &window, &exe, &[], true))
}

/// The page has drawn: the window shows now, and a window taken over from closes (`handoff.rs`). Answers a page that
/// was loaded again because its process ended (`web_view.rs`) whether work was stopped for that.
#[tauri::command]
pub fn window_ready(
    window: tauri::WebviewWindow,
    incoming: tauri::State<crate::handoff::Incoming>,
    page: tauri::State<crate::web_view::Page>,
) -> Option<bool> {
    crate::handoff::finish(&window, &incoming);
    page.has_drawn()
}

/// Where the title bar's Maximize button is (physical pixels in the window; None: the window has none now), so that
/// Windows 11 offers its layouts there (`maximize_button.rs`). `maximize-button` events say how it is to be drawn.
#[tauri::command]
pub fn place_maximize_button(window: tauri::WebviewWindow, at: Option<crate::maximize_button::Place>) -> Answer<()> {
    use crate::maximize_button::Told;
    use tauri::Emitter as _;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    let tell = move |told: Told| {
        if told == Told::Clicked {
            let done = if window.is_maximized().unwrap_or(false) { window.unmaximize() } else { window.maximize() };
            if let Err(e) = done {
                log::warn!("maximize button: {e}");
            }
        }
        let _ = window.emit("maximize-button", told);
    };
    crate::maximize_button::place(hwnd, at, tell).map_err(|e| e.to_string())
}
