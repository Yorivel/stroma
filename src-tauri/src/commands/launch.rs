//! Launching a game (M3, session.rs).

use super::*;

/// What a launch answers.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Launch {
    /// Steam was asked to start it; `games-running` says when it runs, `game-ended` when it has ended.
    Started {
        /// What of its mods couldn't be used (the log has them too).
        notes: Vec<String>,
        /// What isn't as Steam installed it in the game's folder.
        folder: Folder,
    },
    /// The vanilla check was cancelled, so it wasn't started.
    Cancelled,
    /// The game was updated since its mods were last played, so it wasn't started: the user is asked first.
    Updated {
        /// The update.
        update: crate::games::version::Updated,
    },
    /// The game's folder isn't as Steam installed it, so it wasn't started: the user is asked first, once
    /// (`vanilla::Verified::accept`).
    NotVanilla {
        /// What the check found.
        report: crate::games::vanilla::Report,
        /// Another program's file where Stroma's folder DLL goes, moved out when the user plays anyway.
        in_the_way: Option<String>,
    },
}

/// What a launch tells of a game's folder it didn't stop at.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    /// What is new in a folder the user plays as it is.
    new: Vec<String>,
    /// Steam has no list of the installed build's files here, so it wasn't checked (told once per build).
    unchecked: bool,
}

/// The vanilla check of a launch. A folder that isn't as Steam installed it is asked about before the first launch, and
/// played as it is once the user said so (`anyway`); the one file in the way of the folder DLL moves out then.
/// Err: what the launch answers instead.
fn check_folder(
    app: &tauri::AppHandle,
    data: &UserData,
    managed: &ManagedGame,
    steam_app: &SteamApp,
    steam: &std::path::Path,
    anyway: bool,
) -> Result<std::result::Result<Folder, Launch>> {
    use crate::games::vanilla::{self, Verified};
    let name = managed.name.as_str();
    let report = check_files(app, data, name, steam_app, steam, false);
    crate::progress::done(app, VANILLA_TASK);
    let record = data.verified_file(steam_app.app_id);
    let read = || Verified::read_or_default(&record).of_build(steam_app.build_id.as_ref());
    let mut report = match report {
        Ok(Some(report)) => report,
        Ok(None) => return Ok(Err(Launch::Cancelled)),
        // (Steam's cache was cleared: nothing to compare with is no reason not to play)
        Err(e @ Error::NotFound { what: vanilla::RECORD, .. }) => {
            log::warn!("{name}: started without checking its folder: {e}");
            let mut verified = read();
            let build = steam_app.build_id.clone().unwrap_or_default();
            let unchecked = verified.unrecorded.replace(build.clone()) != Some(build);
            if unchecked {
                verified.write(&record)?;
            }
            return Ok(Ok(Folder { unchecked, ..Folder::default() }));
        }
        Err(e) => return Err(e),
    };
    let dll = managed.plugin().and_then(stroma_game_api::GamePlugin::folder_dll);
    let in_the_way = match dll {
        Some(dll) if crate::folder_dll::in_the_way(&managed.setup, &steam_app.folder, dll)? => Some(dll.path),
        _ => None,
    };
    if let Some(path) = in_the_way {
        if !report.extra.iter().any(|p| crate::files::name_key(p) == crate::files::name_key(path)) {
            report.extra.insert(0, path.to_owned()); // (over Stroma's own, which the check leaves out)
        }
        if !anyway {
            return Ok(Err(Launch::NotVanilla { report, in_the_way: Some(path.to_owned()) }));
        }
        let into = found_folder(&managed.setup.dir);
        vanilla::move_out(&steam_app.folder, std::iter::once(&path.to_owned()), &into)?;
        log::info!("{name}: moved {path} to {}: Stroma's folder DLL goes there", into.display());
        report.extra.retain(|p| crate::files::name_key(p) != crate::files::name_key(path));
    }
    let mut verified = read();
    let was = verified.accepted.clone();
    let Some(new) = verified.accept(&report, anyway) else {
        return Ok(Err(Launch::NotVanilla { report, in_the_way: None }));
    };
    if verified.accepted != was {
        verified.write(&record)?;
    }
    if !report.is_vanilla() {
        log::info!("{name}: played though its folder isn't as Steam installed it");
    }
    Ok(Ok(Folder { new, unchecked: false }))
}

/// Runs a game modded (docs/ROADMAP.md, "How Stroma runs Crimson Desert"): a session left by a crash is ended first,
/// then the game's folder is compared with what Steam installed (the quick vanilla check, [`check_folder`]: `anyway`
/// is the user's word to play it as it is) and the mods are compiled. A game
/// with a folder DLL (#44, `folder_dll.rs`) gets it, and the virtual file system serves the mods; another has what
/// its plugin puts into the folder put there for a session. Then Steam starts the game, or Stroma its exe
/// (`running.rs`; the virtual file system serves the mods then too), and when it has ended, a session ends: `game-ended` says what went to Game Output. A game updated since its mods were last played
/// is only started when the user says so (`updated`). `prepare-progress` (per mille, and what is being done) says how far its mods are.
#[tauri::command]
pub async fn launch_game(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    state: State<'_>,
    game: String,
    profile: Option<String>,
    updated: bool,
    anyway: bool,
) -> Answer<Launch> {
    use crate::session;
    let (data, mut managed, steam_app, steam) = answer(vanilla_target(&state, &game))?;
    if let Some(profile) = &profile {
        answer(managed.show_profile(profile))?;
    }
    answer(state.hold(&data, &managed))?;
    let name = managed.name.to_string();
    let plugin = answer(
        managed
            .plugin()
            .ok_or_else(|| Error::refused("Game", &name, "Stroma has no plugin for it yet, so it can't run it")),
    )?;
    let launching = answer(Launching::new(&managed, steam_app.app_id))?;
    // (#59: a game added before its anti-cheat was known, or before Stroma warned, is warned about once)
    if managed.anti_cheat_accepted().is_none() {
        if let Some(risk) = crate::anticheat::risk(steam_app.app_id, &steam_app.folder) {
            if !super::game_list::accepts_anti_cheat(&window, &name, &risk).await? {
                return Ok(Launch::Cancelled);
            }
            answer(managed.accept_anti_cheat(&risk.what))?;
        }
    }
    let profile = managed.profile().to_string();
    let prepared = tauri::async_runtime::spawn_blocking({
        let (app, name) = (app.clone(), name.clone());
        let (data, managed, steam_app) = (data.clone(), managed.clone(), steam_app.clone());
        let (setup, folder) = (managed.setup.clone(), steam_app.folder.clone());
        // (Err: what the launch answers instead of starting the game)
        move || -> Result<std::result::Result<(Vec<String>, Folder), Launch>> {
            let (order, _) = managed.load_order()?;
            let profile_dir = setup.profiles_dir().join(managed.profile());
            if !updated {
                if let Some(update) = crate::games::version::updated(&managed.setup, &order, &steam_app, plugin)? {
                    log::info!("{name}: updated since its mods were last played: {} -> {}", update.from, update.to);
                    return Ok(Err(Launch::Updated { update }));
                }
            }
            if let Some(ended) = session::end(&setup)? {
                log::warn!("{name}: the last session hadn't ended (a crash?); ended now: {ended:?}");
            }
            let checked = match check_folder(&app, &data, &managed, &steam_app, &steam, anyway)? {
                Ok(checked) => checked,
                Err(instead) => return Ok(Err(instead)),
            };
            // (from here on no edit is at work: the order as the last one left it, and its files stay until they are listed)
            let _alone = alone(&managed.id.to_string());
            let (order, _) = managed.load_order()?;
            let dll = plugin.folder_dll();
            let by_exe = matches!(plugin.start(), Start::Exe { .. });
            if dll.is_none() && !by_exe {
                let built = session::build(&setup, &order, &profile_dir, &folder, Some(plugin))?;
                unserved(&name, built.unserved.len(), built.unserved.first())?;
                session::deploy(&setup, &folder, &built)?;
                log::info!(
                    "{name}: {} file(s) put into the game, {} served by its loader",
                    built.deployed.len(),
                    built.served
                );
                return Ok(Ok((Vec::new(), checked)));
            }
            let ready = match prepare_mods(&app, &name, &setup, &order, &profile_dir, &folder, plugin) {
                Err(Error::Stopped) => return Ok(Err(Launch::Cancelled)),
                ready => ready?,
            };
            // (a game with a folder DLL gets its mods through it however it starts: put in for this run, and taken out
            // again when it ends unless the player wants mods outside Stroma, #75: `running::ended`, `follow`)
            if let Some(dll) = dll {
                crate::folder_dll::install(&data, &setup, &folder, dll, Plays::Launched)?;
            }
            crate::games::version::accept(&setup, &steam_app, plugin)?;
            managed.keep_index_current(); // (for the starts outside Stroma after it)
            log::info!("{name}: {} file(s) served by the virtual file system", ready.index.files().count());
            Ok(Ok((ready.notes, checked)))
        }
    })
    .await
    .map_err(|e| e.to_string())?;
    // (the folder DLL may be set to this launch already: with nothing started, it goes back to what the player wants)
    let put_back = |e| {
        crate::running::play_default(&data, &managed);
        e
    };
    let (notes, checked) = match answer(prepared.map_err(put_back))? {
        Ok(ready) => ready,
        Err(instead) => return Ok(instead),
    };
    let started = match plugin.start() {
        Start::Store => launching.start(&app, Some(&profile)),
        Start::Exe { arguments } => launching.start_exe(&app, data.clone(), &profile, None, || {
            crate::folder_dll::start_exe(&data, &managed.setup, &steam_app.folder, plugin, arguments)
        }),
    };
    answer(started.map_err(put_back))?;
    Ok(Launch::Started { notes, folder: checked })
}

/// Builds the index of the mods the game (or a tool, #65) runs with ([`crate::folder_dll::LAUNCH_INDEX`]), telling
/// its progress as "Preparing Mods" (`prepare-progress` and the status bar); its notes are logged. [`Error::Stopped`]
/// once it is cancelled (`cancel_task`).
pub(super) fn prepare_mods(
    app: &tauri::AppHandle,
    name: &str,
    setup: &crate::library::GameSetup,
    order: &LoadOrder,
    profile: &std::path::Path,
    folder: &std::path::Path,
    plugin: &dyn stroma_game_api::GamePlugin,
) -> Result<crate::session::Prepared> {
    use tauri::Emitter;
    let mut shown = None;
    let told = crate::progress::Told::new(|mille, doing| {
        let _ = app.emit("prepare-progress", (mille, doing));
        if shown.replace(mille / 10) != Some(mille / 10) {
            let how_far = format!("{name} ({}%)", mille / 10);
            crate::progress::report(app, PREPARE_TASK, "Preparing Mods", Some(how_far));
        }
    });
    let task = Cancellable::start(PREPARE_TASK.to_owned());
    let progress = |done: f32, doing: &str| {
        if task.stopped() {
            return Err(stroma_game_api::Error::Stopped);
        }
        told.tell(done, doing);
        Ok(())
    };
    let launched = crate::folder_dll::LAUNCH_INDEX;
    let ready = crate::session::prepare(setup, order, profile, folder, Some(plugin), launched, &progress);
    crate::progress::done(app, PREPARE_TASK);
    let ready = ready?;
    for note in &ready.notes {
        log::warn!("{name}: {note}");
    }
    Ok(ready)
}

/// Refused while `count` of the mods' files have no way into the game yet (`first` named).
fn unserved(name: &str, count: usize, first: Option<&(impl std::fmt::Display + ?Sized)>) -> Result<()> {
    let Some(first) = first else { return Ok(()) };
    Err(Error::refused(
        "Game",
        name,
        format!(
            "{count} of its mods' files can't reach it yet (the first: {first}): Stroma doesn't \
             know where they go, or can't use their kind (prebuilt packs). Turn their mods off to launch it"
        ),
    ))
}

/// Play Vanilla (#44): the game without its mods; its folder DLL and note are out of its folder for this run (#75),
/// back when it has ended. A session left by a crash is ended first. `games-running` and `game-ended` as for a launch.
#[tauri::command]
pub async fn play_vanilla(app: tauri::AppHandle, state: State<'_>, game: String) -> Answer<()> {
    let (data, managed, steam_app, _) = answer(vanilla_target(&state, &game))?;
    answer(state.hold(&data, &managed))?;
    let launching = answer(Launching::new(&managed, steam_app.app_id))?;
    let name = managed.name.as_str();
    if let Some(ended) = answer(crate::session::end(&managed.setup))? {
        log::warn!("{name}: the last session hadn't ended (a crash?); ended now: {ended:?}");
    }
    answer(crate::folder_dll::take_out(&managed.setup))?;
    let started = launching.start(&app, None);
    if started.is_err() {
        crate::running::play_default(&data, &managed);
    }
    answer(started)
}

/// The games starting or running now (`games-running` tells each change).
#[tauri::command]
pub fn running_games() -> Vec<crate::running::RunningGame> {
    crate::running::list()
}

/// Stops waiting for Steam to start a game (its start cancelled in Steam).
#[tauri::command]
pub async fn stop_waiting(app: tauri::AppHandle, state: State<'_>, game: String) -> Answer<bool> {
    let data = answer(state.user_data())?.clone();
    tauri::async_runtime::spawn_blocking(move || crate::running::stop_waiting(&app, &data, &game))
        .await
        .map_err(|e| e.to_string())
}

/// The vanilla check's clean-up, asked first: the extra and changed files move out of the game's folder into
/// `Found in Game Folder\<date>\` in its library folder (paths kept), then Steam's own repair restores the changed and
/// missing ones. How many files moved; None when not asked to.
#[tauri::command]
pub async fn clean_up_game_files(
    window: tauri::WebviewWindow,
    state: State<'_>,
    game: String,
) -> Answer<Option<usize>> {
    let (data, managed, steam_app, steam) = answer(vanilla_target(&state, &game))?;
    answer(state.hold(&data, &managed))?;
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let app = tauri::Manager::app_handle(&window).clone();
    let moved = tauri::async_runtime::spawn_blocking(move || -> Result<Option<usize>> {
        let name = managed.name.as_str();
        let report = check_files(&app, &data, name, &steam_app, &steam, false);
        crate::progress::done(&app, VANILLA_TASK);
        let Some(report) = report? else { return Ok(None) };
        if report.is_vanilla() {
            return Ok(Some(0));
        }
        let to_move = report.extra.len() + report.changed.len();
        let repair = !report.changed.is_empty() || !report.missing.is_empty();
        let into = found_folder(&managed.setup.dir);
        let ask = crate::desktop::ask(
            hwnd,
            crate::desktop::DialogKind::Warning,
            &format!("Clean up {name}'s folder?"),
            &format!(
                "{to_move} file(s) that aren't as Steam installed them move to {}, where you can put them back or \
                 make a mod of them.{}",
                into.display(),
                if repair { " Steam then restores the game's own files." } else { "" }
            ),
            &["&Clean Up"],
            0,
        );
        if ask != Some(0) {
            return Ok(None);
        }
        let moved = crate::games::vanilla::clean_up(&steam_app.folder, &report, &into)?;
        log::info!("vanilla check, {name}: moved {moved} file(s) to {}", into.display());
        if repair {
            let url = format!("steam://validate/{}", steam_app.app_id);
            crate::desktop::open_url(&url);
        }
        Ok(Some(moved))
    })
    .await
    .map_err(|e| e.to_string())?;
    answer(moved)
}

/// Make a Mod of a clean-up's folder in `Found in Game Folder` (`folder`, else the newest); answers with the mod's name.
#[tauri::command]
pub async fn make_mod_from_found(state: State<'_>, game: String, folder: Option<String>) -> Answer<String> {
    let (managed, _) = answer(super::game_check::open_at(&state, &game, None))?;
    tauri::async_runtime::spawn_blocking(move || {
        let _turn = alone(&managed.id.to_string());
        answer(managed.setup.mod_from_found(folder.as_deref()).map(|name| name.to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A new `Found in Game Folder\<date>\` in the game's library folder (` (2)` and on when one exists already).
fn found_folder(game_dir: &std::path::Path) -> std::path::PathBuf {
    let date = crate::library::install::now().date.map_or_else(|| "found".to_owned(), |d| d.to_string());
    let base = game_dir.join(crate::library::FOUND_DIR);
    let mut dir = base.join(&date);
    let mut n = 2;
    while dir.exists() {
        dir = base.join(format!("{date} ({n})"));
        n += 1;
    }
    dir
}

/// Opens a web page in the browser: a Nexus Mods page, a link in the user's notes. Only web addresses are opened, never
/// a file or a program.
#[tauri::command]
pub async fn open_link(window: tauri::WebviewWindow, url: String) -> Answer<()> {
    if !is_web_address(&url) {
        return Err(Error::refused("Link", url, "only web pages open from here").to_string());
    }
    open_in_windows(window, url.into()).await
}

/// Whether `url` is the address of a web page, and nothing else.
pub(super) fn is_web_address(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    rest.is_some_and(|rest| {
        rest.starts_with(|c: char| c.is_alphanumeric())
            && !rest.contains(|c: char| c.is_whitespace() || c.is_control() || "\"<>\\".contains(c))
    })
}

/// Opens `path` as Explorer does on a double-click (a folder in Explorer), off the main thread.
pub(super) async fn open_in_windows(window: tauri::WebviewWindow, path: std::path::PathBuf) -> Answer<()> {
    let opened = tauri::async_runtime::spawn_blocking({
        let path = path.clone();
        move || crate::desktop::open_file(&window, &path)
    })
    .await
    .unwrap_or_else(|e| Err(std::io::Error::other(e.to_string())));
    log::debug!("opened {}: {opened:?}", crate::error::shown(&path));
    answer(opened.map_err(crate::error::io("open", path)))
}

/// Shows `path` in Explorer, selected ([`crate::desktop::reveal`]).
pub(super) async fn reveal_in_windows(path: std::path::PathBuf) -> Answer<()> {
    let shown = tauri::async_runtime::spawn_blocking({
        let path = path.clone();
        move || crate::desktop::reveal(&path)
    })
    .await
    .unwrap_or_else(|e| Err(std::io::Error::other(e.to_string())));
    answer(shown.map_err(crate::error::io("show", path)))
}
