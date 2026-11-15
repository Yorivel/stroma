//! Stroma's core: everything that touches the disk, the game or the network lives here, behind Tauri commands that
//! the interface calls. The interface only displays state and sends requests.
//!
//! Module layout (grows with the milestones, see `docs/ARCHITECTURE.md`):
//! - [`workspace`]: the folder Stroma.exe is in, its `Stroma\` folders, settings and placement warnings.
//! - [`games`]: the managed games, finding them through Steam, where each is installed on this PC.
//! - [`library`]: a game's setup: mods (`Mod.toml`), profiles and their load order (`Load order.toml`).
//! - [`files`], [`error`]: safe, readable files and the core's error type.
//! - [`logging`]: the log setup shared by the core and the interface.
//! - [`desktop`]: makes the window behave like a desktop app (no browser shortcuts or menus; Windows' window menu).

mod commands;
mod desktop;
mod error;
mod files;
mod games;
mod library;
mod logging;
mod workspace;

use tauri::Manager;

use workspace::Workspace;

/// Builds and runs the application. Called from `main.rs`; returns when the last window closes.
///
/// # Panics
///
/// Panics if Tauri cannot start (no WebView2 runtime, or a broken `tauri.conf.json`). There is nothing to recover
/// at that point, and the panic message reaches the log and the console.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // The workspace comes first: the log goes into it. If its folders can't be made (a read-only folder, say), Stroma
    // still starts, logging to the app's own log folder, and every command that needs the workspace says why.
    let workspace = Workspace::locate().and_then(|ws| ws.create_folders().map(|()| ws));
    let log_folder = workspace.as_ref().ok().map(Workspace::logs);

    tauri::Builder::default()
        .plugin(logging::plugin(log_folder))
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            desktop::open_devtools,
            desktop::show_window_menu,
            commands::workspace_notices,
            commands::dismiss_notice,
            commands::games,
            commands::game_candidates,
            commands::add_game,
            commands::game_view,
            commands::set_mod_enabled,
            commands::move_entry,
            commands::add_separator,
            commands::rename_separator,
            commands::remove_separator,
            commands::switch_profile,
            commands::create_profile,
            commands::rename_profile,
            commands::delete_profile,
            commands::ui_state,
            commands::save_ui_state,
        ])
        .setup(|app| {
            logging::log_startup(app);
            match &workspace {
                Ok(ws) => match files::subfolders(&ws.library()) {
                    Ok(games) => log::info!(r"workspace ready: {} game folder(s) in Stroma\Library", games.len()),
                    Err(e) => log::warn!("workspace ready, but {e}"),
                },
                Err(e) => log::error!("no workspace: {e}"),
            }
            let window_file = workspace.as_ref().ok().map(workspace::Workspace::window_file);
            app.manage(commands::AppState::new(workspace));
            match app.get_webview_window("main") {
                Some(window) => {
                    desktop::make_app_like(&window);
                    match window_file {
                        Some(file) => desktop::restore_window(&window, file),
                        // (no workspace: nowhere to remember it; just show it)
                        None => {
                            if let Err(e) = window.show() {
                                log::error!("window not shown: {e}");
                            }
                        }
                    }
                }
                None => log::warn!("no main window at start-up"),
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
