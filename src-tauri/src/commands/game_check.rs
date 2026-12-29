//! The vanilla check (#41, games/vanilla.rs).

use super::*;
use crate::library::rules::Rule;
use crate::rule_files::RuleFile;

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
/// The game `game` with its profile `profile` shown (none: the one in use), and the folder it is installed in.
pub(super) fn open_at(
    state: &AppState,
    game: &str,
    profile: Option<&str>,
) -> Result<(ManagedGame, std::path::PathBuf)> {
    let data = state.user_data()?;
    let mut managed = ManagedGame::open(data, game)?;
    if let Some(profile) = profile {
        managed.show_profile(profile)?;
    }
    let folder = installed(state, &managed, false)?.folder;
    Ok((managed, folder))
}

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
) -> Answer<crate::conflicts::Found> {
    use tauri::{Emitter, Manager};
    let (managed, folder) = answer(open_at(&state, &game, profile.as_deref()))?;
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

/// The files a conflict rule is about, and who would win them with it (#89): for its window, before it is saved. `instead`: the
/// rule it takes the place of.
#[tauri::command]
pub async fn rule_files(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    profile: Option<String>,
    rule: Rule,
    instead: Option<Rule>,
) -> Answer<Vec<RuleFile>> {
    use tauri::Manager;
    let (managed, folder) = answer(open_at(&state, &game, profile.as_deref()))?;
    let list = managed.plugin().and_then(|p| p.packed_names());
    let names = list.map(|list| (app.state::<crate::tools::Tools>().names_file(list), list.file.clone()));
    let found = tauri::async_runtime::spawn_blocking(move || {
        let (order, _) = managed.load_order()?;
        let names =
            names.as_ref().filter(|(file, _)| file.is_file()).map(|(file, list)| (file.as_path(), list.as_str()));
        let over = (folder.as_path(), managed.plugin().map(|p| p as &dyn stroma_game_api::GamePlugin));
        crate::rule_files::files(&managed.setup, &order, over, names, &rule, instead.as_ref())
    })
    .await
    .map_err(|e| e.to_string())?;
    answer(found)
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

/// Another program's file where the game's folder DLL goes, as a path in the game's folder; it is among the report's
/// extra files then (the check leaves that place out).
pub(super) fn in_the_way(
    managed: &ManagedGame,
    steam_app: &SteamApp,
    report: &mut crate::games::vanilla::Report,
) -> Result<Option<&'static str>> {
    let Some(dll) = managed.plugin().and_then(stroma_game_api::GamePlugin::folder_dll) else { return Ok(None) };
    if !crate::folder_dll::in_the_way(&managed.setup, &steam_app.folder, dll)? {
        return Ok(None);
    }
    if !report.extra.iter().any(|p| crate::files::same_name(p, dll.path)) {
        report.extra.insert(0, dll.path.to_owned());
    }
    Ok(Some(dll.path))
}

/// What Stroma was started with (or a second start handed over) for the interface to do: "Mod Manager Download"
/// links to download, archives to install ("Install with Stroma"), games Steam starts through it.
#[derive(Debug, Default, Serialize)]
pub struct Given {
    pub(super) links: Vec<String>,
    pub(super) archives: Vec<String>,
    /// The ids of games to launch.
    pub(super) games: Vec<String>,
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
/// folder (task id `download:<game>`, its progress on `progress`). The file's path; None when cancelled or
/// paused (`cancel_task`).
#[tauri::command]
pub async fn download_nxm(
    app: tauri::AppHandle,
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
    answer(state.stays_put(&managed))?;
    let (dir, _) = managed.downloads_dir(&data);
    let credential = answer(nexus.credential().await)?;
    // (whose download it is, also when someone else signs in meanwhile)
    let account = nexus.view().account.and_then(|a| a.id);
    let id = format!("download:{game}:{}", file.file_id); // (one per file: several run at once)
    let task = Cancellable::start(id.clone());
    log::info!("downloading file {} of mod {} for {}", file.file_id, file.mod_id, managed.name);
    match answer(download::file(nexus.client(), &credential, &file, &dir, &task.1, progress_to(progress)).await)? {
        download::Done::Saved(path) => {
            log::info!("downloaded {}", path.display());
            if let Some(account) = account {
                super::browse::note_download(app, &data, &account, file.game.clone(), file.mod_id);
            }
            Ok(Some(path.display().to_string()))
        }
        download::Done::Stopped(part) => {
            backups::stopped(&id, part);
            Ok(None)
        }
    }
}

/// A download an earlier run of Stroma left unfinished: paused, or cut off with it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftDownload {
    game: String,
    /// The game's name on Nexus Mods.
    domain: String,
    mod_id: u64,
    file_id: u64,
    /// The file's name there.
    name: Option<String>,
    /// The bytes that came, and those of the whole file.
    have: u64,
    size: Option<u64>,
}

/// The downloads earlier runs left unfinished, in every game's downloads: paused from here on (`cancel_task` with
/// `download:<game>:<file id>` lets go of one).
#[tauri::command(async)]
pub fn unfinished_downloads(state: State) -> Answer<Vec<LeftDownload>> {
    let data = answer(state.user_data())?;
    let mut left = Vec::new();
    for managed in crate::games::all(data) {
        let Some(domain) = managed.nexus_domain() else { continue };
        let found = crate::nexus::download::unfinished(&managed.downloads_dir(data).0, domain).unwrap_or_else(|e| {
            log::warn!("{}: its unfinished downloads can't be read: {e}", managed.name);
            Vec::new()
        });
        for one in found {
            let id = format!("download:{}:{}", managed.id, one.file_id);
            if Cancellable::any(&id) {
                continue; // (it is on its way)
            }
            log::info!("{}: file {} is downloaded in part ({} bytes)", managed.name, one.file_id, one.have);
            backups::left(&id, one.part);
            left.push(LeftDownload {
                game: managed.id.to_string(),
                domain: domain.to_owned(),
                mod_id: one.mod_id,
                file_id: one.file_id,
                name: one.name,
                have: one.have,
                size: one.size,
            });
        }
    }
    Ok(left)
}

/// Whether Steam updated a game since Stroma last saw it (M6, #11; `games/update.rs`): the mods that replace files the
/// update changed or removed, told once per update and logged file by file. None: the same build as last time, the
/// first build seen, or no Steam record to compare (logged).
#[tauri::command]
pub async fn game_update(state: State<'_>, game: String) -> Answer<Option<crate::games::update::Update>> {
    let (data, managed, steam_app, steam) = answer(vanilla_target(&state, &game))?;
    let checked = tauri::async_runtime::spawn_blocking(move || -> Result<_> {
        use crate::games::packed_marks;
        let name = managed.name.as_str();
        let expected = match crate::games::vanilla::expected(&steam, &steam_app) {
            Ok(expected) => expected,
            Err(e) => {
                log::info!("update check, {name}: {e}");
                return Ok(None);
            }
        };
        let record = data.build_file(steam_app.app_id);
        let build = steam_app.build_id.as_deref();
        let packed = managed.plugin().map(|p| packed_marks::changed(&managed.setup, p, &steam_app.folder, build));
        // (packs that can't be read: the loose files are compared all the same)
        let packed = packed.transpose().unwrap_or_else(|e| {
            log::warn!("update check, {name}: its packs: {e}");
            None
        });
        let update =
            crate::games::update::check(&record, build, &expected, packed.unwrap_or_default(), &managed.setup)?;
        if let Some(u) = &update {
            log::info!("update check, {name}: build {} -> {}, {} files changed or removed", u.from, u.to, u.files);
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
    let mut verified = Verified::read_or_default(&record).of_build(steam_app.build_id.as_ref());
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
    let plugin = crate::games::plugin_for(steam_app.app_id);
    if let Some(official) = plugin.and_then(stroma_game_api::GamePlugin::official) {
        let apps = crate::games::steam::installed_apps();
        let left = crate::games::official::leave_out(&mut report, &steam_app.folder, official, steam, &apps);
        log::info!("vanilla check, {name}: {left} official files that Steam's record of the game doesn't have");
    }
    // (Stroma's folder DLL and its note: #44)
    if let Some(dll) = plugin.and_then(stroma_game_api::GamePlugin::folder_dll) {
        let ours = crate::folder_dll::game_paths(&steam_app.folder, dll);
        report.extra.retain(|p| !ours.iter().any(|o| crate::files::name_key(o) == crate::files::name_key(p)));
    }
    report.sort_out(&steam_app.folder);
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
