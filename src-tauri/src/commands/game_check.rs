//! The vanilla check (#41, games/vanilla.rs).

use super::*;

/// The status bar's task while a game's files are checked.
pub(super) const VANILLA_TASK: &str = "vanilla-check";
/// The status bar's task while a launch makes the mods ready.
pub(super) const PREPARE_TASK: &str = "prepare-mods";

/// The game's Steam install (with its depots), Steam's folder and the game opened: what the vanilla check needs.
pub(super) fn vanilla_target(
    state: &AppState,
    game: &str,
) -> Result<(UserData, ManagedGame, SteamApp, std::path::PathBuf)> {
    let data = state.user_data()?.clone();
    let managed = ManagedGame::open(&data, game)?;
    if let Some(dll) = managed.plugin().and_then(stroma_game_api::GamePlugin::folder_dll) {
        crate::folder_dll::bring_up_to_date(&data, &managed.setup, dll);
        if crate::folder_dll::outdated(&managed.setup) {
            managed.keep_index_current();
        }
    }
    let app = installed(state, &managed, true)?;
    let steam = steam::steam_folder().ok_or_else(|| Error::not_found("Steam", "on this PC"))?;
    Ok((data, managed, app, steam))
}

/// Where Steam installed `managed` (`fresh`: Steam's list read again first).
pub(super) fn installed(state: &AppState, managed: &ManagedGame, fresh: bool) -> Result<SteamApp> {
    let app_id = managed.steam_app_id().ok_or_else(|| Error::not_found("Steam game", managed.name.as_str()))?;
    state
        .steam_apps(fresh)
        .iter()
        .find(|a| a.app_id == app_id)
        .cloned()
        .ok_or_else(|| Error::not_found("installed Steam game", managed.name.as_str()))
}

/// The conflicts among the enabled mods of a game's profile (`profile`, else the one in use; M4, `conflicts.rs`): per mod, the files it wins
/// and loses and against whom.
#[tauri::command]
pub async fn conflicts(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    profile: Option<String>,
) -> Answer<Vec<crate::conflicts::ModConflicts>> {
    use tauri::{Emitter, Manager};
    let found = (|| {
        let data = state.user_data()?.clone();
        let mut managed = ManagedGame::open(&data, &game)?;
        if let Some(profile) = &profile {
            managed.show_profile(profile)?;
        }
        let folder = installed(&state, &managed, false)?.folder;
        Ok::<_, Error>((managed, folder))
    })();
    let (managed, folder) = answer(found)?;
    // (the game's list of its own paths, when its plugin names one: fetched the first time, the view read again after)
    let list = managed.plugin().and_then(|p| p.packed_names()).cloned();
    let names = list.as_ref().map(|list| (app.state::<crate::tools::Tools>().names_file(list), list.file.clone()));
    if let Some(list) = list.filter(|_| names.as_ref().is_some_and(|(file, _)| !file.is_file())) {
        let (app, name) = (app.clone(), managed.name.to_string());
        tauri::async_runtime::spawn(async move {
            match app.state::<crate::tools::Tools>().fetch_names(&app, &name, &list).await {
                Ok(()) => drop(app.emit("packed-names", ())),
                Err(e) => log::warn!("{} (tried again when the Conflicts view is read)", e.log_line()),
            }
        });
    }
    let found = tauri::async_runtime::spawn_blocking(move || {
        let (order, _) = managed.load_order()?;
        let names =
            names.as_ref().filter(|(file, _)| file.is_file()).map(|(file, list)| (file.as_path(), list.as_str()));
        crate::conflicts::find(&managed.setup, &order, &folder, managed.plugin(), names)
    })
    .await
    .map_err(|e| e.to_string())?;
    answer(found)
}

/// The entries of folder `path` ('' for the game's folder) of a game's profile (`profile`, else the one in use) as the
/// game sees it, the mods merged in (#78, `virtual_folder.rs`). `fresh`: the profile or its mods changed since the
/// last listing, so its index is compiled again.
#[tauri::command]
pub async fn game_folder(
    state: State<'_>,
    folders: tauri::State<'_, crate::virtual_folder::Folders>,
    game: String,
    profile: Option<String>,
    path: String,
    fresh: bool,
) -> Answer<Vec<crate::virtual_folder::Entry>> {
    let found = (|| {
        let data = state.user_data()?.clone();
        let mut managed = ManagedGame::open(&data, &game)?;
        if let Some(profile) = &profile {
            managed.show_profile(profile)?;
        }
        let folder = installed(&state, &managed, false)?.folder;
        Ok::<_, Error>((managed, folder))
    })();
    let (managed, folder) = answer(found)?;
    let folders = folders.inner().clone();
    let listed = tauri::async_runtime::spawn_blocking(move || {
        let profile = managed.profile().to_owned();
        let plugin = managed.plugin();
        let compiled = folders.get(&game, &profile, fresh, || {
            let (order, _) = managed.load_order()?;
            crate::virtual_folder::Compiled::new(&game, &profile, &managed.setup, &order, &folder, plugin)
        })?;
        compiled.list(&path)
    })
    .await
    .map_err(|e| e.to_string())?;
    answer(listed)
}

/// Shows the real file behind `path` of the game's folder (one [`game_folder`] listed for the profile last listed)
/// in File Explorer: the winning mod's copy, or the game's own.
#[tauri::command]
pub async fn reveal_game_file(
    folders: tauri::State<'_, crate::virtual_folder::Folders>,
    game: String,
    path: String,
) -> Answer<()> {
    let real = answer(folders.listed(&game, &path))?.real;
    let real = answer(real.ok_or_else(|| Error::not_found("file", path.as_str())))?;
    super::launch::reveal_in_windows(real).await
}

/// Checks the game's folder against Steam's record of the installed build, quickly or every file (`full`); the
/// status bar and the check's card show how far. What was found is logged file by file. None: cancelled.
#[tauri::command]
pub async fn check_game_files(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    full: bool,
) -> Answer<Option<crate::games::vanilla::Report>> {
    let (data, managed, steam_app, steam) = answer(vanilla_target(&state, &game))?;
    let checked = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || check_files(&app, &data, managed.name.as_str(), &steam_app, &steam, full)
    })
    .await
    .map_err(|e| e.to_string());
    crate::progress::done(&app, VANILLA_TASK);
    answer(checked?)
}

/// What Stroma was started with (or a second start handed over) for the interface to do: "Mod Manager Download"
/// links to download, archives to install ("Install with Stroma").
#[derive(Debug, Default, Serialize)]
pub struct Given {
    pub(super) links: Vec<String>,
    pub(super) archives: Vec<String>,
}

/// What Stroma was given and the interface hasn't taken yet (the `given` event says there is some).
#[tauri::command]
pub fn take_given(state: State) -> Given {
    std::mem::take(&mut *lock(&state.given))
}

/// Windows' double-click time (ms), which renaming with a second click waits out.
#[tauri::command]
pub fn double_click_time() -> u32 {
    crate::desktop::double_click_time()
}

/// Who opens Nexus Mods' links now (shell.rs): the interface names another program before taking them from it.
#[tauri::command]
pub fn nexus_links() -> crate::shell::Links {
    crate::shell::links()
}

/// Downloads the file a "Mod Manager Download" link names (#10, `nexus/download.rs`) into game `game`'s downloads
/// folder (task id `download:<game>`, its progress on `progress`). The file's path; None when cancelled.
#[tauri::command]
pub async fn download_nxm(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    link: String,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<Option<String>> {
    use crate::nexus::{download, nxm};
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    let nxm::Link::File(file) = answer(nxm::parse(&link))? else {
        return Err("Collections can't be downloaded yet.".into());
    };
    if managed.nexus_domain() != Some(file.game.as_str()) {
        return Err(format!("The link is for another game on Nexus Mods ({}), not {}.", file.game, managed.name));
    }
    let (dir, _) = managed.downloads_dir(&data);
    let credential = answer(nexus.credential().await)?;
    let task = Cancellable::start(format!("download:{game}"));
    log::info!("downloading file {} of mod {} for {}", file.file_id, file.mod_id, managed.name);
    match answer(download::file(nexus.client(), &credential, &file, &dir, &task.1, progress_to(progress)).await)? {
        download::Done::Saved(path) => {
            log::info!("downloaded {}", path.display());
            Ok(Some(path.display().to_string()))
        }
        download::Done::Cancelled => Ok(None),
    }
}

/// Whether Steam updated a game since Stroma last saw it (M6, #11; `games/update.rs`): the mods that replace files the
/// update changed or removed, told once per update and logged file by file. None: the same build as last time, the
/// first build seen, or no Steam record to compare (logged).
#[tauri::command]
pub async fn game_update(state: State<'_>, game: String) -> Answer<Option<crate::games::update::Update>> {
    let (data, managed, steam_app, steam) = answer(vanilla_target(&state, &game))?;
    let checked = tauri::async_runtime::spawn_blocking(move || -> Result<_> {
        let name = managed.name.as_str();
        let expected = match crate::games::vanilla::expected(&steam, &steam_app) {
            Ok(expected) => expected,
            Err(e) => {
                log::info!("update check, {name}: {e}");
                return Ok(None);
            }
        };
        let record = data.build_file(steam_app.app_id);
        let update = crate::games::update::check(&record, steam_app.build_id.as_deref(), &expected, &managed.setup)?;
        if let Some(u) = &update {
            log::info!("update check, {name}: build {} -> {}, {} files changed or removed", u.from, u.to, u.files);
            crate::games::update::note(&managed.setup, u)?;
            for m in &u.mods {
                for path in &m.changed {
                    log::info!("update check, {name}: {} replaces {path}, which the update changed", m.name);
                }
                for path in &m.gone {
                    log::info!("update check, {name}: {} replaces {path}, which the update removed", m.name);
                }
            }
        }
        Ok(update)
    })
    .await
    .map_err(|e| e.to_string());
    answer(checked?)
}

/// The games being checked now (Steam app ids): one check of a game at a time, as each writes its record.
static CHECKING: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// A game's check running: its place in [`CHECKING`], given up when dropped.
struct Checking(u32);

impl Checking {
    pub(super) fn start(app_id: u32, name: &str) -> Result<Self> {
        let mut running = lock(&CHECKING);
        if running.contains(&app_id) {
            return Err(Error::refused("Game", name, "its files are being checked already"));
        }
        running.push(app_id);
        Ok(Self(app_id))
    }
}

impl Drop for Checking {
    fn drop(&mut self) {
        lock(&CHECKING).retain(|id| *id != self.0);
    }
}

/// [`check_game_files`]' work, off the main thread: cancelled by `cancel_task("vanilla-check")` (None), its progress
/// in the status bar and as `vanilla-progress` (`[bytes read, bytes to read]`, at each per mille) for the check's card.
pub(super) fn check_files(
    app: &tauri::AppHandle,
    data: &UserData,
    name: &str,
    steam_app: &SteamApp,
    steam: &std::path::Path,
    full: bool,
) -> Result<Option<crate::games::vanilla::Report>> {
    use crate::games::vanilla::{self, Mode, Verified};
    use tauri::Emitter;
    let _checking = Checking::start(steam_app.app_id, name)?;
    let task = Cancellable::start(VANILLA_TASK.to_owned());
    let expected = vanilla::expected(steam, steam_app)?;
    let record = data.verified_file(steam_app.app_id);
    let mut verified = Verified::read_or_default(&record);
    if verified.build != steam_app.build_id {
        verified = Verified { build: steam_app.build_id.clone(), ..Verified::default() };
    }
    let mode = if full { Mode::Full } else { Mode::Quick };
    let (mut shown, mut sent) = (None, None);
    let checked = vanilla::check(&steam_app.folder, &expected, mode, &mut verified, &task.1, |done, total| {
        let mille = (done * 1000).checked_div(total).unwrap_or(1000);
        if sent != Some(mille) {
            sent = Some(mille);
            let _ = app.emit("vanilla-progress", (done, total));
        }
        let percent = mille / 10;
        if shown != Some(percent) {
            shown = Some(percent);
            crate::progress::report(app, VANILLA_TASK, "Checking Game Files", Some(format!("{name} ({percent}%)")));
        }
    })?;
    verified.write(&record)?;
    let Some(mut report) = checked else {
        log::info!("vanilla check, {name}: cancelled");
        return Ok(None);
    };
    // (Stroma's folder DLL and its note: #44)
    if let Some(dll) = crate::games::plugin_for(steam_app.app_id).and_then(stroma_game_api::GamePlugin::folder_dll) {
        let ours = crate::folder_dll::game_paths(&steam_app.folder, dll);
        report.extra.retain(|p| !ours.iter().any(|o| crate::files::name_key(o) == crate::files::name_key(p)));
    }
    log::info!(
        "vanilla check, {name}: {} files, {} changed, {} missing, {} extra",
        report.checked,
        report.changed.len(),
        report.missing.len(),
        report.extra.len()
    );
    for (kind, list) in [("changed", &report.changed), ("missing", &report.missing), ("extra", &report.extra)] {
        for path in list {
            log::info!("vanilla check, {name}: {kind} {path}");
        }
    }
    Ok(Some(report))
}
