//! Stroma's core: everything that touches the disk, the game or the network lives here, behind Tauri commands that
//! the interface calls. The interface only displays state and sends requests.
//!
//! Module layout (grows with the milestones, see `docs/ARCHITECTURE.md`):
//! - [`user_data`]: this PC's own data (`%APPDATA%\Stroma`): settings, keybindings, UI state, logs, tools.
//! - [`libraries`]: the folders holding the games' mod setups (`X:\StromaLibrary`, `Library.stromalibrary`), and this PC's
//!   list of them.
//! - [`games`]: the managed games, finding them through Steam, where each is installed on this PC.
//! - [`plugins`]: the game plugins, what Stroma knows of each game it supports (the core knows no game itself).
//! - [`library`]: a game's setup: mods (`Mod.toml`), profiles and their load order (`Load order.toml`).
//! - [`files`], [`error`]: safe, readable files and the core's error type.
//! - [`logging`]: the log setup shared by the core and the interface.
//! - [`nexus`]: the Nexus Mods account (signed in through Nexus's OAuth), its API requests, nxm links.
//! - [`desktop`]: makes the window behave like a desktop app (no browser shortcuts or menus; Windows' window menu).
//! - [`setup`]: the WebView2 check before start-up.
//! - [`shell`]: Stroma in Windows' shell: Nexus Mods' links, "Install with Stroma" on archives.
//! - [`handoff`]: one Stroma's window handing over to the next (Restart to Update) without a gap.
//! - [`update`]: VS Code's updates: checks, background downloads, Restart to Update.

mod anticheat;
mod backup;
mod clash_news;
mod clock;
mod commands;
mod conflicts;
mod crash;
mod desktop;
mod error;
mod files;
mod folder_dll;
mod game_log;
mod games;
mod handoff;
mod libraries;
mod library;
mod locations;
mod logging;
mod loot;
mod maximize_button;
mod mod_settings;
mod mover;
mod net;
mod nexus;
mod notice;
mod other_managers;
mod own_saves;
mod plugin_files;
mod plugin_saves;
mod plugins;
mod profile_folders;
mod progress;
mod question;
mod recycle_bin;
mod rule_files;
mod running;
mod session;
mod setup;
mod shell;
mod steam_options;
mod steam_start;
mod steps;
mod storage;
#[cfg(test)]
mod testing;
mod tool_order;
mod tools;
mod uninstall;
mod update;
mod user_data;
mod virtual_folder;

use tauri::Manager;

use user_data::UserData;

/// Builds and runs the application. Called from `main.rs`; returns when the last window closes.
///
/// # Panics
///
/// Panics if Tauri cannot start (no WebView2 runtime, or a broken `tauri.conf.json`). There is nothing to recover
/// at that point, and the panic message reaches the log and the console.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == uninstall::ARG) {
        // (the uninstaller's question: no window, nothing made)
        if !uninstall::run(UserData::locate().ok().as_ref()) {
            std::process::exit(uninstall::CANCELLED);
        }
        return;
    }
    if args.first().is_some_and(|a| a == steam_start::ARG) {
        return steam_start::run(UserData::locate().ok().as_ref(), &args[1..]); // (by Steam: no window)
    }
    if args.iter().any(|a| a == notice::ARG) {
        return notice::run(&args); // (a game started outside Stroma: its notice, no window of Stroma's)
    }
    if args.iter().any(|a| a == notice::ASK_ARG) {
        // (such a game updated since its mods were last played: the folder DLL waits for the answer)
        std::process::exit(notice::ask(&args) as i32);
    }
    if args.iter().any(|a| a == shell::ARG) {
        return shell::run(&args); // (the setup's tasks and the uninstaller: no window)
    }
    // Nexus Mods links for games Stroma doesn't manage go on to the program that had the links before (shell.rs):
    // started with only those, Stroma stays closed.
    if args.iter().any(|a| a.get(..6).is_some_and(|s| s.eq_ignore_ascii_case("nxm://"))) {
        let domains = UserData::locate().map_or_default(|data| games::nexus_domains(&data));
        args = shell::pass_on_others(args, &domains);
        if args.is_empty() {
            return;
        }
    }
    // Without WebView2 there is no window.
    if setup::check_webview2() == setup::Outcome::Quit {
        return;
    }
    // The user data folder comes first: the log goes into it. If its folders can't be made, Stroma still starts,
    // logging to the app's own log folder, and every command that needs it says why.
    let user_data = UserData::locate().and_then(|data| {
        error::set_root(&data.dir);
        data.create_folders().map(|()| data)
    });
    let log_folder = user_data.as_ref().ok().map(UserData::logs);
    // One Stroma per user data folder, as VS Code: a second start brings the running one to the front and quits (one
    // taking over in Restart to Update starts beside it on purpose).
    let instance = desktop::instance_key(user_data.as_ref().ok());
    let taking_over = args.iter().any(|a| a.starts_with(handoff::ARG));
    if desktop::hand_to_running(&instance, (!taking_over).then_some(&args)) {
        return;
    }
    // (the installer's AppMutex, StromaSetup.iss; development builds aren't installs)
    if !cfg!(debug_assertions) {
        desktop::mark_running("StromaUser");
    }

    logging::log_panics();
    tauri::Builder::default()
        .plugin(logging::plugin(log_folder))
        // (for the core's own use: the interface opens links through open_link, which takes web addresses only, so
        // the plugin's script that opens every target="_blank" link, and the interface's permission, are left out)
        .plugin(tauri_plugin_opener::Builder::new().open_js_links_on_click(false).build())
        .manage(handoff::Incoming::from_args())
        .manage(progress::Tasks::default())
        .manage(question::Questions::default())
        .manage(commands::PendingInstalls::default())
        .manage(virtual_folder::Folders::default())
        .invoke_handler(handlers())
        .setup(move |app| {
            let handle = app.handle().clone();
            start(app, user_data);
            // (last: what a second start is given needs the state and the window)
            desktop::listen_for_instances(&instance, move |args| on_second_start(&handle, &args));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                on_exit(app);
            }
        });
}

/// Every command the window can call.
#[allow(clippy::too_many_lines)] // (a list, one line each)
fn handlers() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        desktop::open_devtools,
        desktop::show_window_menu,
        commands::library_notices,
        commands::tools,
        commands::save_tools,
        commands::take_tool_mod,
        commands::pick_tool,
        commands::installed_tools,
        commands::run_tool,
        commands::mod_program,
        commands::run_program,
        commands::reveal_tool,
        commands::find_libraries,
        commands::add_library,
        commands::dismiss_notice,
        commands::games,
        commands::home,
        commands::game_art,
        commands::game_candidates,
        commands::known_games,
        commands::add_game,
        commands::set_mods_outside,
        commands::set_game_color,
        commands::steam_launch_line,
        commands::open_steam_launch_options,
        commands::preview_steam_options,
        commands::set_steam_options,
        commands::pick_own_folder,
        commands::game_view,
        commands::conflicts,
        commands::game_folder,
        commands::game_folders,
        commands::find_game_files,
        commands::reveal_game_file,
        commands::editor_file,
        commands::editor_file_path,
        commands::reveal_editor_file,
        commands::save_editor_file,
        commands::set_rule,
        commands::remove_rules,
        commands::add_rules,
        commands::profile_rules,
        commands::rule_files,
        commands::ignore_conflicts,
        commands::plugin_files,
        commands::save_needs,
        commands::plugin_advice,
        commands::set_plugins_enabled,
        commands::move_plugin_below,
        commands::take_over_plugins,
        commands::plugins_left,
        commands::unfinished_downloads,
        commands::move_plugins,
        commands::use_tool_order,
        commands::game_update,
        commands::take_given,
        commands::double_click_time,
        commands::nexus_links,
        commands::nexus_limits,
        commands::nexus_adult,
        commands::nexus_refresh,
        commands::download_nxm,
        commands::set_mod_enabled,
        commands::move_entries,
        commands::undo,
        commands::save_mod_list,
        commands::revert_mod_list,
        commands::settle_mods,
        commands::rename_mod,
        commands::delete_mods,
        commands::move_game_mods,
        commands::reveal_game_mod,
        commands::unused_mods,
        commands::mod_files,
        commands::hide_mod_files,
        commands::new_mod_file,
        commands::rename_mod_file,
        commands::paste_mod_files,
        commands::replaced_in_mod,
        commands::add_to_mod,
        commands::copied_files,
        commands::delete_mod_files,
        commands::set_mod_notes,
        commands::mod_text,
        commands::save_mod_text,
        commands::new_mod,
        commands::output_to_mod,
        commands::output_replaces,
        commands::delete_for_good,
        commands::misplaced_mods,
        commands::put_mods_right,
        commands::settle_replaced,
        commands::replaced_saves,
        commands::delete_output,
        commands::mod_picture,
        commands::page_picture,
        commands::reveal_mod_file,
        commands::reveal_mod,
        commands::reveal_conflict,
        commands::paths_in_mods,
        commands::dismiss_update_note,
        commands::dismiss_outdated,
        commands::search_fault,
        commands::set_mod_updates,
        commands::answer_update,
        commands::ask_update_again,
        commands::set_mod_tool,
        commands::nexus_find_game,
        commands::nexus_tracked,
        commands::nexus_track,
        commands::nexus_endorsed,
        commands::nexus_endorse,
        commands::reveal_download,
        commands::delete_download,
        commands::add_separator,
        commands::rename_separator,
        commands::remove_separators,
        commands::switch_profile,
        commands::create_profile,
        commands::rename_profile,
        commands::delete_profile,
        commands::set_own_folders,
        commands::copy_saves,
        commands::reveal_own_folder,
        commands::saves_view,
        commands::saves_made,
        commands::save_action,
        commands::install_mods,
        commands::finish_install,
        commands::sort_files,
        commands::lay_out_install,
        commands::unpack_in_install,
        commands::cancel_install,
        commands::fomod_state,
        commands::fomod_image,
        commands::change_options,
        commands::choose_parts,
        commands::nexus_lookup,
        commands::downloads,
        commands::nexus_pages,
        commands::note_requirements,
        commands::needed_mods,
        commands::page_renames,
        commands::ignore_relation,
        commands::ignore_requirement,
        commands::nexus_description,
        commands::set_nexus_page,
        commands::collections,
        commands::collection,
        commands::collection_plan,
        commands::nexus_mods,
        commands::nexus_history,
        commands::nexus_read_history,
        commands::nexus_stop_history,
        commands::put_mods_before,
        commands::installed_collections,
        commands::record_collection,
        commands::collection_revision,
        commands::nexus_files,
        commands::fitting_files,
        commands::download_updates,
        commands::choose_downloads_folder,
        commands::reset_downloads_folder,
        commands::open_downloads_folder,
        commands::open_link,
        commands::storage,
        commands::storage_sizes,
        commands::mod_sizes,
        commands::open_library_folder,
        commands::locations,
        commands::reveal_location,
        commands::open_terminal,
        commands::remove_game,
        commands::forget_library,
        commands::back_up_game,
        commands::back_up_games,
        commands::check_lite,
        commands::set_drive_default,
        commands::pick_backup,
        commands::import_backup,
        commands::look_for_restore,
        commands::pick_restore_files,
        commands::restore_mods,
        commands::other_setups,
        commands::pick_other_setup,
        commands::plan_import,
        commands::import_setup,
        commands::import_report,
        commands::moved_setups,
        commands::stop_move,
        commands::end_trial,
        commands::trial_needs,
        commands::move_back,
        commands::archive_check,
        commands::compare_archives,
        commands::keep_differences,
        commands::move_game,
        commands::cancel_task,
        commands::check_game_files,
        commands::clean_up_game_files,
        commands::take_out_vortex,
        commands::found_files,
        commands::put_back_found,
        commands::delete_found,
        commands::reveal_found,
        commands::backups_made,
        commands::forget_backup,
        commands::reveal_backup,
        commands::game_in_backup,
        commands::make_mod_from_found,
        commands::launch_game,
        commands::play_vanilla,
        commands::running_games,
        commands::stop_waiting,
        commands::progress_tasks,
        commands::ui_state,
        commands::save_ui_state,
        commands::settings,
        commands::set_setting,
        commands::own_themes,
        commands::open_themes_folder,
        commands::make_theme,
        commands::change_theme,
        commands::delete_theme,
        commands::keybindings,
        commands::edit_keybindings,
        commands::log_lines,
        commands::game_logs,
        commands::game_log,
        commands::open_log_file,
        commands::log_level,
        commands::set_log_level,
        commands::open_logs_folder,
        commands::open_questions,
        commands::answer_question,
        commands::about,
        commands::settings_problems,
        commands::cut_moves,
        commands::moved_games,
        commands::nexus_account,
        commands::nexus_sign_in,
        commands::nexus_use_api_key,
        commands::nexus_cancel_sign_in,
        commands::nexus_sign_out,
        commands::update_state,
        commands::check_for_updates,
        commands::download_update,
        commands::restart_to_update,
        commands::window_ready,
        commands::place_maximize_button,
    ]
}

/// Quitting: the games' locks let go (their files deleted), and an update that is ready goes in place for the next
/// start (update.rs).
fn on_exit(app: &tauri::AppHandle) {
    games::all_is_done();
    if let Some(state) = app.try_state::<commands::AppState>() {
        state.let_go();
    }
    if let Some(updater) = app.try_state::<update::Updater>() {
        updater.apply_on_quit();
    }
}

/// Start-up once Tauri runs: the window, the log, the user data's state, its watched files, updates, tools and Nexus
/// Mods.
fn start(app: &mut tauri::App, user_data: error::Result<UserData>) {
    // The window first: it shows at once, where it was left; the rest of start-up comes after.
    // (VS Code's size for an empty window until a library is known: the first start)
    let window_file = user_data.as_ref().ok().map(UserData::window_file);
    let found = user_data.as_ref().map_or_default(libraries::known);
    let from = app.state::<handoff::Incoming>().window();
    let window =
        setup::open_window(|| desktop::open_main_window(app.handle(), window_file.clone(), found.is_empty(), from));
    desktop::make_app_like(&window);
    handoff::show_by_then(app.handle(), &window);
    logging::log_startup(app);
    {
        // (each new line to the Output view; the lines before the window was up it reads with log_lines)
        use tauri::Emitter;
        let handle = app.handle().clone();
        let needs = app.handle().clone();
        games::on_needs(move || drop(needs.emit("games-changed", ())));
        logging::on_line(move |line| {
            let _ = handle.emit("log-line", line);
        });
    }
    match &user_data {
        Ok(_) => {
            let missing = found.iter().filter(|f| f.library.is_none()).count();
            let libraries = if found.len() == 1 { "library" } else { "libraries" };
            log::info!("user data ready: {} known {libraries}, {missing} not found", found.len());
        }
        Err(e) => log::error!("no user data: {e}"),
    }
    let themes = user_data.as_ref().ok().map(user_data::UserData::themes);
    let files = user_data.as_ref().ok().map(|data| {
        [
            (data.settings_file(), commands::settings_file_changed as fn(&tauri::AppHandle)),
            (data.keybindings_file(), commands::keybindings_file_changed),
        ]
    });
    app.manage(commands::CutMoves::default());
    if let Ok(data) = &user_data {
        // (before anybody opens a game: one whose move was cut short may be in both places)
        commands::settle_moves(app.handle(), data);
        update::start(app, data.updates(), |app| app.state::<commands::AppState>().update_mode());
        tools::start(app, data.tools());
        running::watch(app.handle(), data.clone());
        let data = data.clone();
        std::thread::spawn(move || {
            // (not while a drive with games isn't connected: one of theirs may name an old DLL)
            if let Some(installs) = games::steam::all_installs() {
                folder_dll::clear_old(&data, &installs);
            }
        });
    }
    app.manage(commands::AppState::new(user_data));
    // (a library's marker double-clicked in Explorer: Stroma started with its path)
    let args: Vec<String> = std::env::args().skip(1).collect();
    commands::open_paths(app.handle(), &args);
    let mut watches = Vec::new();
    for (path, changed) in files.into_iter().flatten() {
        let handle = app.handle().clone();
        match user_data::settings::watch(&path, move || changed(&handle)) {
            Ok(watch) => watches.push(watch),
            Err(e) => log::warn!("{} edited outside Stroma won't be noticed: {e}", error::shown(&path)),
        }
    }
    if let Some(themes) = themes {
        use tauri::Emitter;
        let handle = app.handle().clone();
        match user_data::settings::watch_in(&themes, |_| true, move || drop(handle.emit("themes-changed", ()))) {
            Ok(watch) => watches.push(watch),
            Err(e) => log::warn!("changes in {} won't be noticed: {e}", error::shown(&themes)),
        }
    }
    app.manage(std::sync::Mutex::new(watches));
    match nexus::Nexus::new() {
        Ok(nexus) => {
            // (the status bar's API item follows each answer's limits)
            let handle = app.handle().clone();
            nexus.watch_limits(move |limits| {
                let _ = tauri::Emitter::emit(&handle, "nexus-limits", limits);
            });
            // (the account's badge: Nexus refused the sign-in, or took it again)
            let handle = app.handle().clone();
            nexus.watch_refused(move |refused| {
                let _ = tauri::Emitter::emit(&handle, "nexus-refused", refused);
            });
            app.manage(nexus);
        }
        Err(e) => log::error!("no Nexus Mods: {e}"),
    }
}

/// Stroma was started again while this one runs: as VS Code with `window.openWithoutArgumentsInNewWindow` off (Stroma
/// has one window), this one comes to the front, restored if minimized, and opens what the start was given.
fn on_second_start(app: &tauri::AppHandle, args: &[String]) {
    log::info!("started again ({} argument(s)): coming to the front", args.len());
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    commands::open_paths(app, args);
}
