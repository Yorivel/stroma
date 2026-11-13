//! Strata's core: everything that touches the disk, the game or the network lives here, behind Tauri commands that
//! the interface calls. The interface only displays state and sends requests.
//!
//! Module layout (grows with the milestones, see `docs/ARCHITECTURE.md`):
//! - [`logging`]: the log setup shared by the core and the interface.
//! - [`desktop`]: makes the window behave like a desktop app (no browser shortcuts or menus; Windows' window menu).

mod desktop;
mod logging;

use tauri::Manager;

/// Builds and runs the application. Called from `main.rs`; returns when the last window closes.
///
/// # Panics
///
/// Panics if Tauri cannot start (no WebView2 runtime, or a broken `tauri.conf.json`). There is nothing to recover
/// at that point, and the panic message reaches the log and the console.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(logging::plugin())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![desktop::show_system_menu, desktop::open_devtools])
        .setup(|app| {
            logging::log_startup(app);
            match app.get_webview_window("main") {
                Some(window) => desktop::make_app_like(&window),
                None => log::warn!("no main window at start-up"),
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
