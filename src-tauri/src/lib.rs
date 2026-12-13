//! Stroma's core: everything that touches the disk, the game or the network lives here, behind Tauri commands that
//! the interface calls. The interface only displays state and sends requests.
//!
//! Module layout (grows with the milestones, see `docs/ARCHITECTURE.md`):
//! - [`workspace`]: the folder Stroma.exe is in, its folders, settings and placement warnings.
//! - [`games`]: the managed games, finding them through Steam, where each is installed on this PC.
//! - [`library`]: a game's setup: mods (`Mod.toml`), profiles and their load order (`Load order.toml`).
//! - [`files`], [`error`]: safe, readable files and the core's error type.
//! - [`logging`]: the log setup shared by the core and the interface.
//! - [`nexus`]: the Nexus Mods account (signed in through Nexus's OAuth), its API requests, nxm links.
//! - [`desktop`]: makes the window behave like a desktop app (no browser shortcuts or menus; Windows' window menu).
//! - [`setup`]: the first run's setup page (Stroma.exe is its own installer) and the WebView2 check.
//! - [`handoff`]: one Stroma's window handing over to the next (setup, updates) without a gap.
//! - [`installs`]: where Stroma is set up on this PC (an index in AppData), for the setup page.
//! - [`update`]: VS Code's updates: checks, background downloads, Restart to Update.

mod commands;
mod desktop;
mod error;
mod files;
mod games;
mod handoff;
mod installs;
mod library;
mod logging;
mod net;
mod nexus;
mod progress;
mod setup;
mod tools;
mod update;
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
    // Without WebView2 there is no window. In a folder with no workspace yet, nothing is written there until the setup
    // page's answer (the log goes to the app's own log folder meanwhile).
    if setup::check_webview2() == setup::Outcome::Quit {
        return;
    }
    if workspace::move_into_old_folder() {
        return;
    }
    let pending = Workspace::locate().ok().and_then(|ws| setup::pending(&ws));
    // The workspace comes first: the log goes into it. If its folders can't be made (a read-only folder, say), Stroma
    // still starts, logging to the app's own log folder, and every command that needs the workspace says why.
    let workspace = match pending {
        Some(_) => Err(error::Error::NoWorkspace { reason: "Stroma isn't set up in this folder yet".into() }),
        None => Workspace::locate().and_then(|ws| {
            error::set_root(&ws.root);
            ws.create_folders().map(|()| ws)
        }),
    };
    let log_folder = workspace.as_ref().ok().map(Workspace::logs);

    tauri::Builder::default()
        .plugin(logging::plugin(log_folder))
        .plugin(tauri_plugin_opener::init())
        .manage(pending)
        .manage(handoff::Incoming::from_args())
        .manage(progress::Tasks::default())
        .manage(commands::PendingInstalls::default())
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
            commands::install_mods,
            commands::finish_install,
            commands::cancel_install,
            commands::choose_parts,
            commands::nexus_lookup,
            commands::downloads,
            commands::nexus_pages,
            commands::nexus_files,
            commands::download_updates,
            commands::choose_downloads_folder,
            commands::open_downloads_folder,
            commands::open_link,
            commands::progress_tasks,
            commands::ui_state,
            commands::save_ui_state,
            commands::settings,
            commands::set_setting,
            commands::open_settings_file,
            commands::keybindings,
            commands::edit_keybindings,
            commands::open_keybindings_file,
            commands::log_lines,
            commands::open_log_file,
            commands::log_level,
            commands::set_log_level,
            commands::open_logs_folder,
            commands::confirm,
            commands::settings_problems,
            commands::nexus_account,
            commands::nexus_sign_in,
            commands::nexus_use_api_key,
            commands::nexus_cancel_sign_in,
            commands::nexus_sign_out,
            commands::update_state,
            commands::check_for_updates,
            commands::download_update,
            commands::restart_to_update,
            commands::setup_view,
            commands::set_up_here,
            commands::set_up_elsewhere,
            commands::set_up_in,
            commands::use_install,
            commands::window_ready,
        ])
        .setup(|app| {
            start(app, workspace);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            // (quitting with an update ready: it goes in place for the next start, update.rs)
            if let tauri::RunEvent::Exit = event {
                if let Some(updater) = app.try_state::<update::Updater>() {
                    updater.apply_on_quit();
                }
            }
        });
}

/// Start-up once Tauri runs: the window, the log, the workspace's state, its watched files, updates, tools and Nexus
/// Mods.
fn start(app: &mut tauri::App, workspace: error::Result<Workspace>) {
    // The window first: it shows at once, where it was left; the rest of start-up comes after.
    // (the setup page: VS Code's size for a window with no folder; the workbench after it opens at the default size)
    let window_file = workspace.as_ref().ok().map(workspace::Workspace::window_file);
    let setting_up = app.state::<Option<setup::Pending>>().is_some();
    let from = app.state::<handoff::Incoming>().window();
    match desktop::open_main_window(app.handle(), window_file, setting_up, from) {
        Ok(window) => {
            desktop::make_app_like(&window);
            handoff::show_by_then(app.handle(), &window);
        }
        Err(e) => log::error!("no main window: {e}"),
    }
    logging::log_startup(app);
    {
        // (each new line to the Output view; the lines before the window was up it reads with log_lines)
        use tauri::Emitter;
        let handle = app.handle().clone();
        logging::on_line(move |line| {
            let _ = handle.emit("log-line", line);
        });
    }
    match &workspace {
        Ok(ws) => match files::subfolders(&ws.library()) {
            Ok(games) => log::info!(r"workspace ready: {} game folder(s) in Library", games.len()),
            Err(e) => log::warn!("workspace ready, but {e}"),
        },
        Err(_) if app.state::<Option<setup::Pending>>().is_some() => log::info!("first run: the setup page shows"),
        Err(e) => log::error!("no workspace: {e}"),
    }
    let files = workspace.as_ref().ok().map(|ws| {
        [
            (ws.settings_file(), commands::settings_file_changed as fn(&tauri::AppHandle)),
            (ws.keybindings_file(), commands::keybindings_file_changed),
        ]
    });
    if let Ok(ws) = &workspace {
        // (this install, for a Stroma.exe downloaded later to find; development runs aren't installs)
        if !cfg!(debug_assertions) && std::env::var_os(workspace::OVERRIDE_VAR).is_none() {
            if let Err(e) = std::env::current_exe()
                .map_err(error::io("find", "Stroma.exe"))
                .and_then(|exe| installs::record(&exe, env!("CARGO_PKG_VERSION")))
            {
                log::warn!("this install isn't recorded for later downloads: {e}");
            }
        }
        update::start(app, ws.updates(), |app| app.state::<commands::AppState>().update_mode());
        tools::start(app, ws.tools());
    }
    app.manage(commands::AppState::new(workspace));
    let mut watches = Vec::new();
    for (path, changed) in files.into_iter().flatten() {
        let handle = app.handle().clone();
        match workspace::settings::watch(&path, move || changed(&handle)) {
            Ok(watch) => watches.push(watch),
            Err(e) => log::warn!("{} edited outside Stroma won't be noticed: {e}", error::shown(&path)),
        }
    }
    app.manage(std::sync::Mutex::new(watches));
    match nexus::Nexus::new() {
        Ok(nexus) => {
            app.manage(nexus);
        }
        Err(e) => log::error!("no Nexus Mods: {e}"),
    }
}
