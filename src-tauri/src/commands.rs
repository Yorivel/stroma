//! The commands the interface calls (`invoke("name", args)` in TypeScript), and the state they share. Each command
//! is thin: it calls the module that does the work and turns errors into messages the interface can show
//! ([`answer`]).
//!
//! The mod list commands work on a game's active profile and answer with the whole [`GameView`] afterwards, so the
//! interface always shows what is saved.

#![expect(clippy::needless_pass_by_value, reason = "Tauri hands commands their state and arguments by value")]

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;

use crate::error::{Error, Result};
use crate::files::{Document, FolderName};
use crate::folder_dll::Plays;
use crate::games::steam::{self, SteamApp};
use crate::games::{self, Candidate, Game, ManagedGame};
use crate::library::check::{Judge, Look, Trouble};
use crate::library::fomod::{self, FileState};
use crate::library::install::Staged;
use crate::library::layout::Layout;
use crate::library::load_order::{Choice, Entry, LoadOrder, SyncReport};
use crate::library::mod_info::{ModInfo, Part, Parts, PartsChoice as _, PartsKind};
use crate::nexus::lookup::Found;
use crate::nexus::{AccountView, Nexus};
use crate::running::Launching;
use crate::user_data::keybindings::{self, Keybinding};
use crate::user_data::placement::{self, Notice};
use crate::user_data::settings::{self, Settings};
use crate::user_data::ui_state::UiState;
use crate::user_data::UserData;
use stroma_game_api::Start;

/// What the commands share, kept by Tauri for the app's lifetime.
pub struct AppState {
    /// This PC's user data folder, or why there is none (every command that needs it then says so).
    user_data: std::result::Result<UserData, String>,
    /// Stroma's settings, written back whenever a command changes them.
    settings: Mutex<Settings>,
    /// What didn't fit in Settings.toml when it was read (one line each), for the interface to show once.
    settings_problems: Vec<String>,
    /// What didn't fit the last time it was read again (a reading with the same problems doesn't repeat them).
    reload_problems: Mutex<Vec<String>>,
    /// Keybindings.toml's entries (the user's shortcuts over the command table's), and what didn't fit in it.
    keybindings: Mutex<KeybindingsView>,
    /// The installed Steam games, read on first use and again when the "Add a Game" list opens.
    steam: Mutex<Option<Arc<[SteamApp]>>>,
    /// The games this Stroma has changed or shown this run, by id: their locks, held until it quits (games/lock.rs).
    locks: Mutex<HashMap<String, crate::games::lock::GameLock>>,
    /// Handing over to the next Stroma (Restart to Update): the locks are let go and none is taken, so the next one
    /// can open the games at once (it found them held by this one before, 0.25.3 -> 0.25.4).
    leaving: std::sync::atomic::AtomicBool,
    /// What Stroma was started with for the interface (links, archives), until it takes them (`take_given`).
    given: Mutex<Given>,
}

impl AppState {
    /// Lets go of every game's lock (quitting).
    pub fn let_go(&self) {
        lock(&self.locks).clear();
    }

    /// Handing over to the next Stroma (`leaving`), or staying after all (it quit before taking over): leaving lets
    /// go of every lock and takes none; staying takes them again as the games are used.
    pub fn hand_over(&self, leaving: bool) {
        self.leaving.store(leaving, std::sync::atomic::Ordering::SeqCst);
        if leaving {
            self.let_go();
        }
    }

    /// Takes `game`'s lock for this Stroma, unless it is handing over to the next one.
    fn take_lock(&self, data: &UserData, game: &ManagedGame) -> Result<crate::games::lock::GameLock> {
        if self.leaving.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(Error::refused("game", game.name.as_str(), "Stroma is restarting to update"));
        }
        crate::games::lock::GameLock::take(
            &game.setup.dir,
            game.name.as_str(),
            &crate::games::lock::Holder::this(&data.dir),
        )
    }

    /// Holds `game`'s lock for the rest of the run (taken on first use), so no other Stroma changes it meanwhile.
    ///
    /// # Errors
    ///
    /// Refused, naming the holder, while another Stroma has the game.
    fn hold(&self, data: &UserData, game: &ManagedGame) -> Result<()> {
        if let std::collections::hash_map::Entry::Vacant(free) = lock(&self.locks).entry(game.id.to_string()) {
            free.insert(self.take_lock(data, game)?);
        }
        Ok(())
    }

    /// Opens the game `id` and lets `change` work on it, holding its lock only meanwhile unless this run holds it
    /// already: for a change the user didn't ask for, which shouldn't keep the game from another Stroma.
    fn held_for(&self, data: &UserData, id: &str, change: impl FnOnce(&mut ManagedGame) -> Result<()>) -> Result<()> {
        let locks = lock(&self.locks); // (kept: a command wanting the lock meanwhile waits)
        let mut game = ManagedGame::open(data, id)?;
        let _held = (!locks.contains_key(id)).then(|| self.take_lock(data, &game)).transpose()?;
        change(&mut game)
    }

    /// The state for this run's user data (its settings read now).
    pub fn new(user_data: Result<UserData>) -> Self {
        let (settings, settings_problems) =
            user_data.as_ref().map_or_default(|data| Settings::load(&data.settings_file()));
        crate::logging::set_level(settings.log_level.filter());
        for problem in &settings_problems {
            log::warn!("{problem}");
        }
        let (entries, problems) = user_data.as_ref().map_or_default(|data| keybindings::load(&data.keybindings_file()));
        for problem in &problems {
            log::warn!("{problem}");
        }
        Self {
            keybindings: Mutex::new(KeybindingsView { entries, problems }),
            user_data: user_data.map_err(|e| e.to_string()),
            settings: Mutex::new(settings),
            settings_problems,
            reload_problems: Mutex::default(),
            steam: Mutex::default(),
            locks: Mutex::default(),
            leaving: std::sync::atomic::AtomicBool::new(false),
            given: Mutex::default(),
        }
    }

    /// `update-mode` as Settings.toml has it now.
    pub fn update_mode(&self) -> settings::UpdateMode {
        lock(&self.settings).update_mode
    }

    fn user_data(&self) -> Result<&UserData> {
        self.user_data.as_ref().map_err(|reason| Error::NoUserData { reason: reason.clone() })
    }

    fn settings(&self) -> MutexGuard<'_, Settings> {
        lock(&self.settings)
    }

    /// The installed Steam games: read again when `refresh` is set, else as read last.
    fn steam_apps(&self, refresh: bool) -> Arc<[SteamApp]> {
        let mut cache = lock(&self.steam);
        match &*cache {
            Some(apps) if !refresh => Arc::clone(apps),
            _ => {
                let apps: Arc<[SteamApp]> = steam::installed_apps().into();
                *cache = Some(Arc::clone(&apps));
                apps
            }
        }
    }
}

/// Locks a mutex. A command that panicked while holding it can't have left it half changed (every change is made on
/// a copy and swapped in), so a poisoned lock is used as it is.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The state as Tauri hands it to a command.
type State<'a> = tauri::State<'a, AppState>;

/// What a command answers: the result, or the message the interface shows.
type Answer<T> = std::result::Result<T, String>;

/// Turns a core result into a command's answer; an error is logged (at its [`Error::level`]) and becomes its message.
fn answer<T>(result: Result<T>) -> Answer<T> {
    result.map_err(|e| {
        log::log!(e.level(), "{}", e.log_line());
        e.to_string()
    })
}

// --- User data and libraries

/// Opens what Stroma was started with (Explorer's double-click, or a second start handing over its arguments): a
/// library's marker (`Library.stromalibrary`) adds that library; a "Mod Manager Download" link (`nxm://`, #10) waits
/// for the interface to download it. Tells the interface (`library-added` with the folder, `open-failed` with why
/// not, `nxm-links`); other arguments (`--handoff`) are left alone.
pub fn open_paths(app: &tauri::AppHandle, args: &[String]) {
    use tauri::{Emitter, Manager};
    let links: Vec<String> =
        args.iter().filter(|a| a.get(..6).is_some_and(|s| s.eq_ignore_ascii_case("nxm://"))).cloned().collect();
    // (the archive menu's `--install "<archive>"`, shell.rs)
    let archives: Vec<String> =
        args.windows(2).filter(|w| w[0] == crate::shell::INSTALL_ARG).map(|w| w[1].clone()).collect();
    if !links.is_empty() || !archives.is_empty() {
        let state = app.state::<AppState>();
        {
            let mut given = lock(&state.given);
            given.links.extend(links);
            given.archives.extend(archives);
        }
        let _ = app.emit("given", ());
    }
    let markers = args.iter().map(std::path::Path::new).filter(|p| {
        p.file_name().is_some_and(|n| crate::files::same_name(&n.to_string_lossy(), crate::libraries::MARKER))
    });
    for marker in markers {
        let Some(dir) = marker.parent() else { continue };
        let state = app.state::<AppState>();
        let hwnd = app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map_or(0, |h| h.0 as isize);
        let added = state.user_data().and_then(|data| add_library_asking(data, hwnd, dir));
        let _ = match answer(added) {
            Ok(Some(library)) => app.emit("library-added", library.dir.display().to_string()),
            Ok(None) => Ok(()),
            Err(message) => app.emit("open-failed", message),
        };
    }
}

/// Adds the library at `dir`; a copy of a known library (the same id) is asked about first: kept as a separate
/// library (a new id), or not added. None when not added.
fn add_library_asking(
    data: &UserData,
    hwnd: isize,
    dir: &std::path::Path,
) -> Result<Option<crate::libraries::Library>> {
    if let Some(original) = crate::libraries::copy_of(data, dir) {
        let separate = crate::desktop::ask(
            hwnd,
            crate::desktop::DialogKind::Info,
            &format!("'{}' is a copy of the library {}.", dir.display(), original.dir.display()),
            &format!(
                "Stroma can keep the copy as a library of its own, its games as separate games. To use it instead of \
                 {} (it moved), remove or rename that one first.",
                original.dir.display()
            ),
            &["Keep It as a &Separate Library"],
            0,
        );
        if separate != Some(0) {
            return Ok(None);
        }
        crate::libraries::Library::open(dir)?.make_separate()?;
    }
    crate::libraries::add(data, dir).map(Some)
}

/// "Find Libraries": adds the libraries where Stroma makes them on this PC's drives that it doesn't know yet (a new
/// PC, a reinstall); their folders.
#[tauri::command]
pub async fn find_libraries(state: State<'_>) -> Answer<Vec<String>> {
    let data = answer(state.user_data())?.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let found = crate::libraries::find_likely(&data);
        found.into_iter().map(|l| l.dir.display().to_string()).collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// "Add Library...": a folder picked in Windows' folder picker is added: the library it is or holds (a drive picked:
/// its `StromaLibrary`). A folder that isn't one is refused: libraries are made where a game's mods go (Add Game).
/// The library's folder; None when cancelled.
#[tauri::command]
pub async fn add_library(window: tauri::WebviewWindow, state: State<'_>) -> Answer<Option<String>> {
    let data = answer(state.user_data())?.clone();
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    tauri::async_runtime::spawn_blocking(move || {
        let Some(dir) = crate::desktop::pick_folder(hwnd, "Add Library", std::path::Path::new("")) else {
            return Ok(None);
        };
        let Some(target) = crate::libraries::picked(&dir) else {
            return Err(format!(
                "'{}' isn't a Stroma library: there's no {} in it.",
                dir.display(),
                crate::libraries::MARKER
            ));
        };
        answer(add_library_asking(&data, hwnd, &target).map(|l| l.map(|l| l.dir.display().to_string())))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The notices about where the libraries were put that the user hasn't dismissed.
#[tauri::command]
pub fn library_notices(state: State) -> Answer<Vec<Notice>> {
    answer(state.user_data().map(|data| {
        let dismissed = state.settings().dismissed_notices.clone();
        let notices: Vec<Notice> = crate::libraries::available(data)
            .iter()
            .flat_map(|library| placement::notices(&library.dir, &dismissed))
            .collect();
        for n in &notices {
            log::info!("placement notice: {}", n.id);
        }
        notices
    }))
}

/// How the app was left (State.toml), to open the same way; the defaults when there is none.
#[tauri::command]
pub fn ui_state(state: State) -> Answer<UiState> {
    answer(state.user_data().map(|data| UiState::read_or_default(&data.state_file())))
}

/// Remembers how the app is now (State.toml). The interface calls this shortly after something changes.
#[tauri::command]
pub fn save_ui_state(state: State, ui: UiState) -> Answer<()> {
    answer(state.user_data().and_then(|data| ui.tidied().write(&data.state_file())))
}

/// What didn't fit in Settings.toml at start-up (one line each; its default is used for each).
#[tauri::command]
pub fn settings_problems(state: State) -> Vec<String> {
    state.settings_problems.clone()
}

/// The settings, which ones are set, their defaults and the list describing them: what the Settings page shows, and
/// the values the rest of the interface follows (the colour theme, what opens at start-up).
#[tauri::command]
pub fn settings(state: State) -> SettingsView {
    SettingsView::of(&state.settings())
}

/// What [`settings`] and [`set_setting`] answer, and `settings-changed` carries.
#[derive(Debug, Clone, Serialize)]
pub struct SettingsView {
    /// The settings as they are.
    values: SettingValues,
    /// The ones Settings.toml sets: shown as modified (VS Code's "modified" is "set in the file").
    set: Vec<String>,
    /// Each setting's default.
    defaults: SettingValues,
    /// Every setting, in the page's order: Settings.toml's, then the ones kept in Windows (shell.rs).
    list: Vec<settings::SettingInfo>,
}

/// Settings.toml's settings and the ones kept in Windows, as one set of values for the page.
#[derive(Debug, Clone, Serialize)]
struct SettingValues {
    #[serde(flatten)]
    file: Settings,
    #[serde(flatten)]
    windows: crate::shell::State,
}

impl SettingsView {
    fn of(settings: &Settings) -> Self {
        let set = settings.set.iter().cloned().collect();
        let off = crate::shell::State { links: false, archive_menu: false };
        Self {
            values: SettingValues { file: settings.clone(), windows: crate::shell::state() },
            set,
            defaults: SettingValues { file: Settings::default(), windows: off },
            list: settings::LIST.iter().chain(crate::shell::SETTINGS).copied().collect(),
        }
    }
}

/// One setting changed (the Settings page, "Preferences: Color Theme", the Home page's View menu): remembered in
/// Settings.toml, only its own line (its default takes the line out). Answers with the settings as they are now.
#[tauri::command]
pub fn set_setting(state: State, key: String, value: toml::Value) -> Answer<SettingsView> {
    answer(set_one(&state, &key, value))
}

fn set_one(state: &AppState, key: &str, value: toml::Value) -> Result<SettingsView> {
    // (the ones kept in Windows: shell.rs; the interface asked before taking another program's links)
    let on = value.as_bool() == Some(true);
    match key {
        "windows-nexus-links" if on => crate::shell::take_links()?,
        "windows-nexus-links" => crate::shell::give_back_links()?,
        "windows-archive-menu" => crate::shell::set_archive_menu(on)?,
        _ => {
            let changed = state.settings().with(key, value)?;
            change_settings(state, |s| *s = changed)?;
        }
    }
    log::info!("setting changed: {key}");
    Ok(SettingsView::of(&state.settings()))
}

/// Asks before something that can't simply be undone, in Windows' own dialog (see [`crate::desktop::ask`]); which of
/// `buttons` was chosen, none for Cancel. The interface's `choose` and `confirm` (`$lib/tauri`) call it.
#[tauri::command]
pub async fn ask(
    window: tauri::WebviewWindow,
    kind: crate::desktop::DialogKind,
    message: String,
    detail: String,
    buttons: Vec<String>,
) -> Option<usize> {
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let shown = move || {
        let buttons: Vec<&str> = buttons.iter().map(String::as_str).collect();
        crate::desktop::ask(hwnd, kind, &message, &detail, &buttons, 0)
    };
    tauri::async_runtime::spawn_blocking(shown).await.ok().flatten()
}

/// The Settings editor's "Open Settings (TOML)": Settings.toml in the app Windows opens `.toml` files with, or
/// Windows' "How do you want to open this file?" when there is none (as Explorer does). Written first when it doesn't
/// exist yet, so it opens with its notes.
#[tauri::command]
pub async fn open_settings_file(window: tauri::WebviewWindow, state: State<'_>) -> Answer<()> {
    match settings_file_written(&state) {
        Ok(path) => open_in_windows(window, path).await,
        Err(e) => answer(Err(e)),
    }
}

// --- The Storage page (#39, storage.rs)

/// The libraries this PC knows, with their drives and games counted.
#[tauri::command]
pub async fn storage(state: State<'_>) -> Answer<Vec<crate::storage::LibraryView>> {
    let data = answer(state.user_data())?.clone();
    tauri::async_runtime::spawn_blocking(move || crate::storage::libraries(&data)).await.map_err(|e| e.to_string())
}

/// The sizes of a game's mods in bytes, by name: the mod list's Size column (every file walked, off the main thread).
#[tauri::command]
pub async fn mod_sizes(state: State<'_>, game: String) -> Answer<std::collections::BTreeMap<String, u64>> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    let sizes = tauri::async_runtime::spawn_blocking(move || crate::storage::mod_sizes(&managed));
    answer(sizes.await.map_err(|e| e.to_string())?)
}

/// The room a game takes (every file walked, off the main thread).
#[tauri::command]
pub async fn storage_sizes(state: State<'_>, game: String) -> Answer<crate::storage::Sizes> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    tauri::async_runtime::spawn_blocking(move || crate::storage::sizes(&data, &managed))
        .await
        .map_err(|e| e.to_string())
}

/// "Forget Library...": asks first (Windows' dialog), then this PC no longer lists the library; its files stay.
/// Refused while one of its games is held by this Stroma (open in it). Whether it was forgotten.
#[tauri::command]
pub async fn forget_library(window: tauri::WebviewWindow, state: State<'_>, library: String) -> Answer<bool> {
    let data = answer(state.user_data())?.clone();
    let dir = crate::libraries::known(&data)
        .into_iter()
        .find(|f| f.id == library)
        .map(|f| f.library.map_or(f.was_at, |l| l.dir));
    let dir = answer(dir.ok_or_else(|| Error::not_found("library", library.as_str())))?;
    if lock(&state.locks).keys().any(|game| game.starts_with(&format!("{library}/"))) {
        return Err(Error::refused("library", dir.display().to_string(), "one of its games is open").to_string());
    }
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let message = format!("Forget the library {}?", dir.display());
    let detail = "Stroma stops listing it and its games. Nothing is deleted: Add Library... or opening its \
                  Library.stromalibrary brings it back."
        .to_owned();
    let asked = tauri::async_runtime::spawn_blocking(move || {
        crate::desktop::ask(hwnd, crate::desktop::DialogKind::Info, &message, &detail, &["&Forget"], 0)
    })
    .await
    .map_err(|e| e.to_string())?;
    if asked.is_none() {
        return Ok(false);
    }
    answer(crate::libraries::forget(&data, &library))?;
    Ok(true)
}

/// "Remove from Stroma...": asks first (the mods and profiles go, the downloads in the game's own folder go too or
/// stay), then takes the game out (`ManagedGame::remove`); the game itself stays installed. Whether it was removed.
#[tauri::command]
pub async fn remove_game(window: tauri::WebviewWindow, state: State<'_>, game: String) -> Answer<bool> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    answer(state.hold(&data, &managed))?;
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let downloads = managed.setup.downloads_dir();
    let has_downloads = crate::files::size_of(&downloads) > 0;
    let library = managed.setup.dir.parent().map_or_default(std::path::Path::to_path_buf);
    let (mods, profiles) =
        (crate::storage::count(&managed.setup.mods_dir()), crate::storage::count(&managed.setup.profiles_dir()));
    let name = managed.name.to_string();
    let message = format!("Remove {name} from Stroma?");
    let detail = format!(
        "Its {mods} {} and {profiles} {} in {} go to the Recycle Bin{}. The game itself stays installed.",
        if mods == 1 { "mod" } else { "mods" },
        if profiles == 1 { "profile" } else { "profiles" },
        library.display(),
        if has_downloads { ", and its downloads too unless you keep them" } else { "" },
    );
    let buttons: &[&str] =
        if has_downloads { &["&Remove Mods and Downloads", "Remove Mods, &Keep Downloads"] } else { &["&Remove"] };
    let asked = tauri::async_runtime::spawn_blocking({
        let buttons: Vec<String> = buttons.iter().map(|b| (*b).to_owned()).collect();
        move || {
            let buttons: Vec<&str> = buttons.iter().map(String::as_str).collect();
            crate::desktop::ask(hwnd, crate::desktop::DialogKind::Warning, &message, &detail, &buttons, 0)
        }
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(choice) = asked else { return Ok(false) };
    // (its lock file is in the folder: given up first)
    lock(&state.locks).remove(&managed.id.to_string());
    let removed = tauri::async_runtime::spawn_blocking(move || managed.remove(&data, choice == 1))
        .await
        .map_err(|e| e.to_string())?;
    answer(removed)?;
    Ok(true)
}

/// Opens a library's folder (or the folder of its game `game`) in Explorer.
#[tauri::command]
pub async fn open_library_folder(
    window: tauri::WebviewWindow,
    state: State<'_>,
    library: String,
    game: Option<String>,
) -> Answer<()> {
    let data = answer(state.user_data())?.clone();
    let found = answer(crate::libraries::find(&data, &library))?;
    let dir = match game {
        Some(name) => found.dir.join(answer(FolderName::new(&name))?),
        None => found.dir,
    };
    open_in_windows(window, dir).await
}

// --- The Explorer view (locations.rs)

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

// --- Backups (#39, backup.rs)

/// The long tasks the interface can cancel (a backup, an import), by id: each one's flag.
static CANCELS: Mutex<Vec<(String, Arc<std::sync::atomic::AtomicBool>)>> = Mutex::new(Vec::new());

/// A cancellable task running: its flag in [`CANCELS`], taken out when dropped.
struct Cancellable(String, Arc<std::sync::atomic::AtomicBool>);

impl Cancellable {
    fn start(id: String) -> Self {
        let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        lock(&CANCELS).push((id.clone(), flag.clone()));
        Self(id, flag)
    }
}

impl Drop for Cancellable {
    fn drop(&mut self) {
        lock(&CANCELS).retain(|(id, _)| *id != self.0);
    }
}

/// Cancels the task `id` (its notification's Cancel).
#[tauri::command]
pub fn cancel_task(id: String) {
    if let Some((_, flag)) = lock(&CANCELS).iter().find(|(t, _)| *t == id) {
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// A progress callback for a channel: sends `[done, total]` when the per mille changes (not per buffer).
fn progress_to(channel: tauri::ipc::Channel<(u64, u64)>) -> impl FnMut(u64, u64) {
    let mut last = u64::MAX;
    move |done, total| {
        let now = (done * 1000).checked_div(total).unwrap_or(1000);
        if now != last {
            last = now;
            let _ = channel.send((done, total));
        }
    }
}

/// "Back Up...": Windows' save dialog (`<game> <date>.zip` in Documents to start), then the backup (task id
/// `backup:<game>`, its progress on `progress`). The file written; None when not saved or cancelled.
#[tauri::command]
pub async fn back_up_game(
    window: tauri::WebviewWindow,
    state: State<'_>,
    game: String,
    profiles: bool,
    downloads: bool,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<Option<String>> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    answer(state.hold(&data, &managed))?;
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let today = crate::library::install::now().date.map_or_default(|d| d.to_string());
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>> {
        let start =
            std::env::var_os("USERPROFILE").map_or_default(|home| std::path::PathBuf::from(home).join("Documents"));
        let name = format!("{} {today}.zip", managed.name);
        let title = format!("Back Up {}", managed.name);
        let Some(to) = crate::desktop::save_file(hwnd, &title, &start, &name, ("Zip Archives", &["zip"])) else {
            return Ok(None);
        };
        let task = Cancellable::start(format!("backup:{game}"));
        let include = crate::backup::Include { profiles, downloads };
        let done = crate::backup::back_up(&data, &managed, include, &to, &task.1, &mut progress_to(progress))?;
        Ok(done.then(|| to.display().to_string()))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// "Move to Library...": moves the game into the library `library`, or a folder of the user's own `own` (made a
/// library first, as Add Game's own folder), as `ManagedGame::move_to` (task id `move:<game>`, its progress on
/// `progress`). The game's new id, or None if cancelled.
#[tauri::command]
pub async fn move_game(
    state: State<'_>,
    game: String,
    library: Option<String>,
    own: Option<String>,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<Option<String>> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    answer(state.hold(&data, &managed))?; // (refused when another Stroma has it)
    let to = answer(match (library, own) {
        (Some(id), _) => crate::libraries::find(&data, &id),
        (None, Some(dir)) => crate::libraries::own_folder(&data, std::path::Path::new(&dir)),
        (None, None) => Err(Error::not_found("library", "to move to")),
    })?;
    // (its lock file is in the folder: given up for the move)
    lock(&state.locks).remove(&managed.id.to_string());
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>> {
        let task = Cancellable::start(format!("move:{game}"));
        let mut report = progress_to(progress);
        managed.move_to(&data, &to, &task.1, &mut report)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// "Import Backup...": Windows' file picker for a backup; the file and the game it holds (its folder name), or None
/// when nothing was picked.
#[tauri::command]
pub async fn pick_backup(window: tauri::WebviewWindow) -> Answer<Option<(String, String)>> {
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<(String, String)>> {
        let Some(file) = crate::desktop::pick_files(hwnd, "Import Backup", ("Stroma Backups", &["zip"]), "&Import")
            .into_iter()
            .next()
        else {
            return Ok(None);
        };
        let game = crate::backup::game_in(&file)?;
        Ok(Some((file.display().to_string(), game.to_string())))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// Imports the backup `file` into the library `library` (task id `import:<file>`, its progress on `progress`). The
/// game's id, or None if cancelled.
#[tauri::command]
pub async fn import_backup(
    state: State<'_>,
    file: String,
    library: String,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<Option<String>> {
    let data = answer(state.user_data())?.clone();
    let found = answer(crate::libraries::find(&data, &library))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>> {
        let task = Cancellable::start(format!("import:{file}"));
        let name = crate::backup::import(std::path::Path::new(&file), &found, &task.1, &mut progress_to(progress))?;
        Ok(name.map(|n| crate::games::GameId { library: found.id.clone(), folder: n }.to_string()))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

// --- The vanilla check (#41, games/vanilla.rs)

/// The status bar's task while a game's files are checked.
const VANILLA_TASK: &str = "vanilla-check";
/// The status bar's task while a launch makes the mods ready.
const PREPARE_TASK: &str = "prepare-mods";

/// The game's Steam install (with its depots), Steam's folder and the game opened: what the vanilla check needs.
fn vanilla_target(state: &AppState, game: &str) -> Result<(UserData, ManagedGame, SteamApp, std::path::PathBuf)> {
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
fn installed(state: &AppState, managed: &ManagedGame, fresh: bool) -> Result<SteamApp> {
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
    links: Vec<String>,
    archives: Vec<String>,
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
    fn start(app_id: u32, name: &str) -> Result<Self> {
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
fn check_files(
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

// --- Launching a game (M3, session.rs)

/// What a launch answers.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Launch {
    /// Steam was asked to start it; `games-running` says when it runs, `game-ended` when it has ended.
    Started {
        /// What of its mods couldn't be used (the log has them too).
        notes: Vec<String>,
    },
    /// The vanilla check was cancelled, so it wasn't started.
    Cancelled,
    /// The game was updated since its mods were last played, so it wasn't started: the user is asked first.
    Updated {
        /// The update.
        update: crate::games::version::Updated,
    },
    /// The game's folder isn't as Steam installed it, so it wasn't started (the vanilla check's report).
    NotVanilla {
        /// What the check found.
        report: crate::games::vanilla::Report,
    },
}

/// Runs a game modded (docs/ROADMAP.md, "How Stroma runs Crimson Desert"): a session left by a crash is ended first,
/// then the game's folder must be as Steam installed it (the quick vanilla check) and the mods are compiled. A game
/// with a folder DLL (#44, `folder_dll.rs`) gets it, and the virtual file system serves the mods; another has what
/// its plugin puts into the folder put there for a session. Then Steam starts the game, or Stroma its exe
/// (`running.rs`; the virtual file system serves the mods then too), and when it has ended, a session ends: `game-ended` says what went to Game Output. A game updated since its mods were last played
/// is only started when the user says so (`updated`). `prepare-progress` (per mille, and what is being done) says how far its mods are.
#[tauri::command]
pub async fn launch_game(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    profile: Option<String>,
    updated: bool,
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
    let profile = managed.profile().to_string();
    let prepared = tauri::async_runtime::spawn_blocking({
        let (app, name) = (app.clone(), name.clone());
        let (data, managed, steam_app) = (data.clone(), managed.clone(), steam_app.clone());
        let (setup, folder) = (managed.setup.clone(), steam_app.folder.clone());
        // (Err: what the launch answers instead of starting the game)
        move || -> Result<std::result::Result<Vec<String>, Launch>> {
            let (order, _) = managed.load_order()?;
            if !updated {
                if let Some(update) = crate::games::version::updated(&managed.setup, &order, &steam_app, plugin)? {
                    log::info!("{name}: updated since its mods were last played: {} -> {}", update.from, update.to);
                    return Ok(Err(Launch::Updated { update }));
                }
            }
            if let Some(ended) = session::end(&setup)? {
                log::warn!("{name}: the last session hadn't ended (a crash?); ended now: {ended:?}");
            }
            let report = check_files(&app, &data, &name, &steam_app, &steam, false);
            crate::progress::done(&app, VANILLA_TASK);
            let Some(report) = report? else { return Ok(Err(Launch::Cancelled)) };
            if !report.is_vanilla() {
                return Ok(Err(Launch::NotVanilla { report }));
            }
            let dll = plugin.folder_dll();
            let by_exe = matches!(plugin.start(), Start::Exe { .. });
            if dll.is_none() && !by_exe {
                let built = session::build(&setup, &order, &folder, Some(plugin))?;
                unserved(&name, built.unserved.len(), built.unserved.first())?;
                session::deploy(&setup, &folder, &built)?;
                log::info!(
                    "{name}: {} file(s) put into the game, {} served by its loader",
                    built.deployed.len(),
                    built.served
                );
                return Ok(Ok(Vec::new()));
            }
            let ready = prepare_mods(&app, &name, &setup, &order, &folder, plugin)?;
            if let Some(dll) = dll {
                crate::folder_dll::install(&data, &setup, &folder, dll, Plays::Launched)?;
            }
            crate::games::version::accept(&setup, &steam_app, plugin)?;
            managed.keep_index_current(); // (for the starts outside Stroma after it)
            log::info!("{name}: {} file(s) served by the virtual file system", ready.index.files().count());
            Ok(Ok(ready.notes))
        }
    })
    .await
    .map_err(|e| e.to_string())?;
    let notes = match answer(prepared)? {
        Ok(notes) => notes,
        Err(instead) => return Ok(instead),
    };
    let started = match plugin.start() {
        Start::Store => launching.start(&app, Some(&profile)),
        Start::Exe { arguments } => launching.start_exe(&app, data.clone(), &profile, None, || {
            crate::folder_dll::start_exe(&data, &managed.setup, &steam_app.folder, plugin, arguments)
        }),
    };
    answer(started)?;
    Ok(Launch::Started { notes })
}

/// Builds the index of the mods the game (or a tool, #65) runs with ([`crate::folder_dll::LAUNCH_INDEX`]), telling
/// its progress as "Preparing Mods" (`prepare-progress` and the status bar); its notes are logged.
fn prepare_mods(
    app: &tauri::AppHandle,
    name: &str,
    setup: &crate::library::GameSetup,
    order: &LoadOrder,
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
    let progress = |done: f32, doing: &str| told.tell(done, doing);
    let launched = crate::folder_dll::LAUNCH_INDEX;
    let ready = crate::session::prepare(setup, order, folder, Some(plugin), launched, &progress);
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

/// Play Vanilla (#44): the game without its mods (its folder DLL starts nothing, as its note says for this run); a
/// session left by a crash is ended first. `games-running` and `game-ended` as for a launch.
#[tauri::command]
pub async fn play_vanilla(app: tauri::AppHandle, state: State<'_>, game: String) -> Answer<()> {
    let (data, managed, steam_app, _) = answer(vanilla_target(&state, &game))?;
    answer(state.hold(&data, &managed))?;
    let launching = answer(Launching::new(&managed, steam_app.app_id))?;
    let name = managed.name.as_str();
    if let Some(ended) = answer(crate::session::end(&managed.setup))? {
        log::warn!("{name}: the last session hadn't ended (a crash?); ended now: {ended:?}");
    }
    if let Some(dll) = managed.plugin().and_then(stroma_game_api::GamePlugin::folder_dll) {
        answer(crate::folder_dll::refresh(&data, &managed.setup, dll, Plays::Vanilla))?;
    }
    answer(launching.start(&app, None))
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

/// A new `Found in Game Folder\<date>\` in the game's library folder (` (2)` and on when one exists already).
fn found_folder(game_dir: &std::path::Path) -> std::path::PathBuf {
    let date = crate::library::install::now().date.map_or_else(|| "found".to_owned(), |d| d.to_string());
    let base = game_dir.join("Found in Game Folder");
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
fn is_web_address(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    rest.is_some_and(|rest| {
        rest.starts_with(|c: char| c.is_alphanumeric())
            && !rest.contains(|c: char| c.is_whitespace() || c.is_control() || "\"<>\\".contains(c))
    })
}

/// Opens `path` as Explorer does on a double-click (a folder in Explorer), off the main thread.
async fn open_in_windows(window: tauri::WebviewWindow, path: std::path::PathBuf) -> Answer<()> {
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
async fn reveal_in_windows(path: std::path::PathBuf) -> Answer<()> {
    let shown = tauri::async_runtime::spawn_blocking({
        let path = path.clone();
        move || crate::desktop::reveal(&path)
    })
    .await
    .unwrap_or_else(|e| Err(std::io::Error::other(e.to_string())));
    answer(shown.map_err(crate::error::io("show", path)))
}

// --- The log (the Output view)

/// This run's log lines so far; new ones come as `log-line` events.
#[tauri::command]
pub fn log_lines() -> Vec<crate::logging::LogLine> {
    crate::logging::lines()
}

/// The Output view's gear ("Set Log Level..."): the level logged now (its menu ticks it).
#[tauri::command]
pub fn log_level() -> settings::LogLevel {
    let now = crate::logging::level();
    settings::LogLevel::ALL.into_iter().find(|l| l.filter() == now).unwrap_or_default()
}

/// One of the gear's levels: logged from now on, until Stroma closes.
#[tauri::command]
pub fn set_log_level(level: settings::LogLevel) {
    crate::logging::set_level(level.filter());
}

/// The Output view's "Open Log File": `stroma.log` in the app Windows opens `.log` files with.
#[tauri::command]
pub async fn open_log_file(window: tauri::WebviewWindow, state: State<'_>) -> Answer<()> {
    match state.user_data() {
        Ok(data) => open_in_windows(window, data.logs().join(crate::logging::FILE)).await,
        Err(e) => answer(Err(e)),
    }
}

/// The Output view's "Open Logs Folder": `%APPDATA%\Stroma\Logs` in Explorer (the file and the older ones, to send).
#[tauri::command]
pub async fn open_logs_folder(window: tauri::WebviewWindow, state: State<'_>) -> Answer<()> {
    match state.user_data() {
        Ok(data) => open_in_windows(window, data.logs()).await,
        Err(e) => answer(Err(e)),
    }
}

/// Settings.toml changed on disk (edited by hand while Stroma runs, or Stroma's own save): it is read again and, if
/// that changed the settings, the interface gets them (`settings-changed`); what doesn't fit is told once
/// (`settings-problems`).
pub fn settings_file_changed(app: &tauri::AppHandle) {
    use tauri::{Emitter, Manager};
    let state = app.state::<AppState>();
    let Ok(data) = state.user_data() else { return };
    let (changed, problems) = {
        let mut settings = state.settings();
        let (read, problems) = Settings::reload(&data.settings_file(), &settings);
        let changed = (read != *settings).then(|| read.clone());
        *settings = read;
        (changed, problems)
    };
    if let Some(settings) = changed {
        log::info!("Settings.toml changed outside Stroma: read again");
        if let Err(e) = app.emit("settings-changed", SettingsView::of(&settings)) {
            log::warn!("settings-changed: {e}");
        }
    }
    let mut last = lock(&state.reload_problems);
    if problems != *last {
        let new: Vec<&String> = problems.iter().filter(|p| !last.contains(p)).collect();
        for problem in &new {
            log::warn!("{problem}");
        }
        if !new.is_empty() {
            if let Err(e) = app.emit("settings-problems", &new) {
                log::warn!("settings-problems: {e}");
            }
        }
        *last = problems;
    }
}

// --- Keyboard shortcuts (Keybindings.toml)

/// What [`keybindings`] and [`edit_keybindings`] answer, and `keybindings-changed` carries: the file's entries, and a
/// line for each that didn't fit (the interface shows each once).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct KeybindingsView {
    entries: Vec<Keybinding>,
    problems: Vec<String>,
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
fn settings_file_written(state: &AppState) -> Result<std::path::PathBuf> {
    let path = state.user_data()?.settings_file();
    if !path.exists() {
        state.settings().write(&path)?;
    }
    Ok(path)
}

/// Changes the settings and writes what changed (only that, in place); on a copy, so a failed write leaves them as
/// they were.
fn change_settings(state: &AppState, change: impl FnOnce(&mut Settings)) -> Result<()> {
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

fn dismiss(state: &AppState, id: String) -> Result<()> {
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

// --- Games

/// The managed games.
#[tauri::command]
pub fn games(state: State) -> Answer<Vec<Game>> {
    answer(state.user_data().and_then(|data| games::managed(data, &state.steam_apps(false))))
}

/// A game on the Home page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeGame {
    game: Game,
    profiles: Vec<ProfileView>,
    /// How many mods it has (on or off), as the profile in use lists them.
    mods: usize,
    /// How many mods a game update left a note on.
    notes: usize,
    /// When it was last played, however it was started (seconds since 1970).
    last_played: Option<u64>,
}

/// The managed games as the Home page shows them. Read only: no game is taken hold of or brought in step.
#[tauri::command]
pub async fn home(app: tauri::AppHandle) -> Answer<Vec<HomeGame>> {
    tauri::async_runtime::spawn_blocking(move || {
        let state: State = tauri::Manager::state(&app);
        let data = answer(state.user_data())?;
        let apps = state.steam_apps(true); // (when each was last played)
        let games = answer(games::managed(data, &apps))?;
        Ok(games.into_iter().map(|game| home_game(data, &apps, game)).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// One game of [`home`]; what can't be read is logged and shows as none.
fn home_game(data: &UserData, apps: &[SteamApp], game: Game) -> HomeGame {
    let last_played = apps.iter().find(|a| a.app_id == game.app_id).and_then(|a| a.last_played);
    let read = ManagedGame::open(data, &game.id).and_then(|g| {
        let mods = g.setup.saved_load_order(&FolderName::new(&game.profile)?)?;
        let mods = mods.entries.iter().filter(|e| matches!(e, Entry::Mod { .. })).count();
        Ok((profile_views(&g)?, mods, crate::games::update::notes(&g.setup)?.len()))
    });
    let (profiles, mods, notes) = read.unwrap_or_else(|e| {
        log::warn!("home, {}: {e}", game.name);
        (Vec::new(), 0, 0)
    });
    HomeGame { game, profiles, mods, notes, last_played }
}

/// A game's picture from Steam's own cache, as it is there (empty: Steam has none).
#[tauri::command]
pub async fn game_art(app_id: u32, art: steam::Art) -> tauri::ipc::Response {
    let read = tauri::async_runtime::spawn_blocking(move || {
        let file = steam::art(&steam::steam_folder()?, app_id, art)?;
        std::fs::read(file).ok()
    });
    tauri::ipc::Response::new(read.await.ok().flatten().unwrap_or_default())
}

/// The installed games that could be added (Steam is asked again: a game may have been installed meanwhile).
#[tauri::command]
pub fn game_candidates(state: State) -> Answer<Vec<Candidate>> {
    answer(state.user_data().and_then(|data| games::candidates(data, &state.steam_apps(true))))
}

/// Adds an installed Steam game: its mods in `own` (a folder of the user's own) or, without one, its drive's library.
#[tauri::command]
pub fn add_game(state: State, app_id: u32, own: Option<String>) -> Answer<Game> {
    let own = own.map(std::path::PathBuf::from);
    answer(
        state
            .user_data()
            .and_then(|data| games::add_steam_game(data, &state.steam_apps(false), app_id, own.as_deref())),
    )
}

/// Where a game's mods go unless the user picks a folder of their own: its drive's library, for Add Game's question.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePlace {
    /// `D:\StromaLibrary`.
    dir: String,
    /// Free space on that drive, in bytes; None when Windows doesn't say.
    free: Option<u64>,
}

/// [`GamePlace`] for the installed Steam game `app_id`.
#[tauri::command]
pub fn game_place(state: State, app_id: u32) -> Answer<GamePlace> {
    let apps = state.steam_apps(false);
    let app = apps.iter().find(|a| a.app_id == app_id);
    answer(app.ok_or_else(|| Error::not_found("installed Steam game", app_id.to_string())).map(|app| {
        let dir = crate::user_data::placement::default_library(&app.folder);
        GamePlace { free: crate::desktop::disk_space(&dir).map(|s| s.free), dir: dir.display().to_string() }
    }))
}

/// Windows' folder picker for a folder of the user's own to keep a game's mods in; None when cancelled.
#[tauri::command]
pub async fn pick_own_folder(window: tauri::WebviewWindow, game: String) -> Answer<Option<String>> {
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    tauri::async_runtime::spawn_blocking(move || {
        let title = format!("Choose a Folder for {game}'s Mods");
        crate::desktop::pick_folder(hwnd, &title, std::path::Path::new("")).map(|d| d.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())
}

// --- Tools (#65, core: library::tools)

/// A game's tools for the Tools view: its own program first (the plugin's; None without one), then `Tools.toml`'s.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsView {
    /// The game's own program, as the tools file writes one (`%GAME%\\...`).
    game_exe: Option<String>,
    tools: Vec<crate::library::tools::Tool>,
}

/// The game's tools.
#[tauri::command]
pub async fn tools(state: State<'_>, game: String) -> Answer<ToolsView> {
    let data = answer(state.user_data())?.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<ToolsView> {
        let managed = ManagedGame::open(&data, &game)?;
        let game_exe = managed
            .plugin()
            .map(|p| format!("{}\\{}", crate::library::tools::GAME_PREFIX, p.game().exe.replace('/', "\\")));
        Ok(ToolsView { game_exe, tools: crate::library::tools::tools(&managed.setup)? })
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// Writes the game's tools (the Tools view's edits, in their order).
#[tauri::command]
pub async fn save_tools(state: State<'_>, game: String, tools: Vec<crate::library::tools::Tool>) -> Answer<()> {
    let data = answer(state.user_data())?.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<()> {
        let managed = ManagedGame::open(&data, &game)?;
        crate::library::tools::save(&managed.setup, &tools)?;
        log::info!("{game}: {} tool(s) saved", tools.len());
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// Windows' file picker for a tool's program; the program as the tools file writes it (`%GAME%\\...`, a path in the
/// game's library folder, or in full), None if cancelled.
#[tauri::command]
pub async fn pick_tool(window: tauri::WebviewWindow, state: State<'_>, game: String) -> Answer<Option<String>> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    let folder = installed(&state, &managed, false).map_or_else(|_| std::path::PathBuf::new(), |app| app.folder);
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    tauri::async_runtime::spawn_blocking(move || {
        let title = format!("Add a Tool for {}", managed.name.as_str());
        let picked = crate::desktop::pick_files(hwnd, &title, ("Programs", &["exe", "bat", "cmd"]), "&Add");
        picked.first().map(|exe| crate::library::tools::written(&managed.setup, &folder, exe))
    })
    .await
    .map_err(|e| e.to_string())
}

/// Shows the program of tool `index` (None: the game's own) in Explorer.
#[tauri::command]
pub async fn reveal_tool(state: State<'_>, game: String, index: Option<usize>) -> Answer<()> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    let folder = answer(installed(&state, &managed, false))?.folder;
    let exe = match index {
        None => managed.plugin().map(|p| folder.join(p.game().exe)),
        Some(i) => answer(crate::library::tools::tools(&managed.setup))?
            .get(i)
            .map(|t| crate::library::tools::resolve(&managed.setup, &folder, &t.exe)),
    };
    let exe = answer(exe.ok_or_else(|| Error::not_found("tool", &game)))?;
    reveal_in_windows(exe).await
}

/// Runs tool `index` of the game's tools file (the game's own program is Launch, not this).
#[tauri::command]
pub async fn run_tool(app: tauri::AppHandle, state: State<'_>, game: String, index: usize) -> Answer<Vec<String>> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let tools = answer(crate::library::tools::tools(&managed.setup))?;
    let tool = answer(tools.get(index).cloned().ok_or_else(|| Error::not_found("tool", index.to_string())))?;
    run_program(app, state, game, tool).await
}

/// A program among a mod's files as a tool (named after it, seeing the mods): what its Run and Add to Tools use. A tool
/// mod whose files go into the game starts in its folder there (a mod's files sit as the game sees them), and its
/// program at its place there too ([`run_program`]: it exists there only through the VFS).
#[tauri::command]
pub fn mod_program(state: State, game: String, name: String, path: String) -> Answer<crate::library::tools::Tool> {
    answer(state.user_data().and_then(|data| {
        let setup = ManagedGame::open(data, &game)?.setup;
        let folder = setup.existing_mod(&name)?;
        let exe = setup.mods_dir().join(&folder).join(&path);
        let stem = exe.file_stem().map_or_else(|| path.clone(), |s| s.to_string_lossy().into_owned());
        let game = crate::library::tools::GAME_PREFIX;
        let start_in = if setup.mod_info(&folder).tool == Some(crate::library::mod_info::ToolFiles::Game) {
            path.rsplit_once('\\').map_or_else(|| game.to_owned(), |(place, _)| format!("{game}\\{place}"))
        } else {
            String::new()
        };
        Ok(crate::library::tools::Tool {
            name: stem,
            // (in the library, never in the game's folder: no game folder needed)
            exe: crate::library::tools::written(&setup, std::path::Path::new(""), &exe),
            arguments: String::new(),
            start_in,
            sees_mods: true,
            output: String::new(),
        })
    }))
}

/// Runs a tool, listed or not (a mod's program). One that sees the mods gets the profile's mods prepared as for a
/// launch and runs through Stroma's file system; the notes of preparing them are answered. It takes the game's place
/// while it runs (#56, `running.rs`): the window locks, the game can't start under it, and its process is followed
/// until it has ended (`game-ended`, with the tool's name, says what it wrote to Game Output). One that doesn't see the
/// mods just starts, beside anything.
#[tauri::command]
pub async fn run_program(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    tool: crate::library::tools::Tool,
) -> Answer<Vec<String>> {
    use stroma_game_api::Start;
    let (data, managed, steam_app, _) = answer(vanilla_target(&state, &game))?;
    let resolve = |path: &str| crate::library::tools::resolve(&managed.setup, &steam_app.folder, path);
    let exe = resolve(&tool.exe);
    if !exe.is_file() {
        return Err(
            Error::refused("Tool", &tool.name, format!("its program isn't there ({})", exe.display())).to_string()
        );
    }
    let start_in =
        if tool.start_in.trim().is_empty() { exe.parent().map(Into::into) } else { Some(resolve(&tool.start_in)) };
    let start_in = start_in.unwrap_or_else(|| steam_app.folder.clone());
    let arguments = crate::library::tools::split_arguments(&tool.arguments);
    let name = managed.name.to_string();
    if !tool.sees_mods {
        answer(
            std::process::Command::new(&exe)
                .args(&arguments)
                .current_dir(&start_in)
                .spawn()
                .map_err(crate::error::io("start", &exe)),
        )?;
        log::info!("{name}: tool {} started without the mods ({})", tool.name, exe.display());
        return Ok(Vec::new());
    }
    let plugin = answer(managed.plugin().ok_or_else(|| {
        Error::refused("Tool", &tool.name, format!("Stroma has no plugin for {name} yet, so its mods can't be served"))
    }))?;
    if plugin.folder_dll().is_none() && !matches!(plugin.start(), Start::Exe { .. }) {
        return Err(Error::refused(
            "Tool",
            &tool.name,
            format!("{name}'s mods are put into its folder rather than served, so a tool can't see them yet; turn off Sees the Mods to run it as it is"),
        )
        .to_string());
    }
    // (its mods are prepared again for the tool: not under the game playing them)
    if let Some(busy) = crate::running::busy(&game, &name) {
        let reason = format!("{busy}: a tool that sees the mods starts once it has ended (or turn off Sees the Mods)");
        return Err(Error::refused("Tool", &tool.name, reason).to_string());
    }
    let output = if tool.output.is_empty() {
        managed.setup.output_dir()
    } else {
        let folder = answer(managed.setup.existing_mod(&tool.output).map_err(|_| {
            Error::refused("Tool", &tool.name, format!("its output mod {} isn't there any more", tool.output))
        }))?;
        managed.setup.mods_dir().join(folder)
    };
    answer(state.hold(&data, &managed))?;
    let launching = answer(Launching::new(&managed, steam_app.app_id))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<String>> {
        let (order, _) = managed.load_order()?;
        let ready = prepare_mods(&app, &name, &managed.setup, &order, &steam_app.folder, plugin)?;
        let profile = managed.profile().to_owned();
        // (a program the mods put into the game, a tool mod's "Into the Game", starts at its place there)
        let place = ready
            .index
            .files()
            .find(|p| p.source.as_os_str().eq_ignore_ascii_case(exe.as_os_str()))
            .map(|p| steam_app.folder.join(&p.path));
        if let Some(place) = &place {
            log::info!("{name}: tool {} runs at its place in the game, {}", tool.name, place.display());
        }
        // (no start folder: its own, there)
        let start_in = match place.as_deref().and_then(std::path::Path::parent) {
            Some(own) if tool.start_in.trim().is_empty() => own.to_owned(),
            _ => start_in,
        };
        launching.start_exe(&app, data.clone(), &profile, Some(&tool.name), || {
            let run = crate::folder_dll::ToolRun {
                exe: &exe,
                arguments: &arguments,
                start_in: &start_in,
                output: &output,
                place: place.as_deref(),
            };
            crate::folder_dll::start_tool(&data, &managed.setup, &steam_app.folder, run)
        })?;
        Ok(ready.notes)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

// --- A game's mod list

/// A profile, for the side bar.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileView {
    name: String,
    /// How many mods it has on; `None` when its load order can't be read (that is logged).
    enabled_count: Option<usize>,
}

/// One line of the mod list.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    /// The mod's folder name, or the separator's label.
    name: String,
    is_separator: bool,
    enabled: bool,
    /// 1 = loaded first; separators have none.
    priority: Option<usize>,
    version: Option<String>,
    /// The mod's folder is gone.
    missing: bool,
    /// A mod's modules or variants, and which of them this profile uses.
    parts: Option<PartsView>,
    /// The game update that touched files it replaces, until its files change or the note is dismissed (#11).
    update_note: Option<crate::games::update::Note>,
    /// Its Nexus Mods page (from its `Mod.toml`).
    nexus_id: Option<u64>,
    /// What Stroma does with its updates (`Mod.toml`; none: shows them).
    updates: Option<crate::library::mod_info::Updates>,
    /// Who made it.
    author: Option<String>,
    /// When it was installed, as `Mod.toml` has it (it sorts as text).
    installed: Option<String>,
    /// The user's notes on it.
    notes: Option<String>,
    /// Why the game gets nothing from it, when it doesn't (#55).
    trouble: Option<Trouble>,
    /// A tool mod: where its files go (#65).
    tool: Option<crate::library::mod_info::ToolFiles>,
    /// The mods the user lets it win over inside packed files (#58).
    wins_over: Vec<String>,
    /// Whether Change Options... can ask its installer's questions again (#61): none, it has no installer; false, its
    /// archive is gone.
    options: Option<bool>,
    /// What its Nexus page lists as required, each as it stands in this profile.
    requirements: Vec<RequirementView>,
}

/// A requirement of a mod's ([`crate::library::mod_info::Requirement`]) as it stands in a profile.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequirementView {
    name: String,
    nexus_id: Option<u64>,
    url: Option<String>,
    notes: Option<String>,
    dlc: bool,
    /// Its author's note calls it optional ([`crate::library::mod_info::Requirement::optional`]): it never warns.
    optional: bool,
    state: Stands,
    /// The installed mod from its page (the first, in the load order), when there is one.
    installed: Option<String>,
}

/// Where a requirement stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stands {
    /// A mod from its page is on.
    Met,
    /// Mods from its page are installed, all switched off in the profile.
    Off,
    /// Nothing from its page is installed.
    Missing,
    /// Switched off, and the user said not to warn about it.
    Ignored,
    /// Switched off, but this mod has every file of it itself (a mod built on another one that ships it whole).
    Included,
    /// Not a page of the game's on Nexus Mods (a DLC, or a page elsewhere): listed, never checked.
    Unchecked,
}

/// Where each of `info`'s requirements stands, given the profile's mods from each page (`pages`: page id -> whether
/// one is on, and the first mod); `includes` says whether this mod has every file of the named one itself.
fn requirement_views(
    info: &ModInfo,
    pages: &std::collections::HashMap<u64, (bool, String)>,
    includes: impl Fn(&str) -> bool,
) -> Vec<RequirementView> {
    info.requirement
        .iter()
        .filter(|r| r.nexus_id.is_none() || r.nexus_id != info.nexus_id)
        .map(|r| {
            let page = r.nexus_id.and_then(|id| pages.get(&id));
            // (only a switched-off one warns, so only it can be ignored: pages list alternatives and related mods
            // as required too, so one that isn't installed is only listed)
            let state = match (r.nexus_id, page) {
                (None, _) => Stands::Unchecked,
                (Some(_), Some((true, _))) => Stands::Met,
                (Some(_), Some((false, name))) if includes(name) => Stands::Included,
                (Some(id), Some((false, _))) if info.ignored_requirements.contains(&id) => Stands::Ignored,
                (Some(_), Some((false, _))) => Stands::Off,
                (Some(_), None) => Stands::Missing,
            };
            RequirementView {
                name: r.name.clone(),
                nexus_id: r.nexus_id,
                url: r.url.clone(),
                notes: r.notes.clone(),
                dlc: r.dlc,
                optional: r.optional(),
                state,
                installed: page.map(|p| p.1.clone()),
            }
        })
        .collect()
}

/// A mod's parts for the mod list and the install dialog.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartsView {
    kind: PartsKind,
    list: Vec<Part>,
    /// What is used (in this profile; installing, the starting choice).
    choice: Choice,
}

impl PartsView {
    fn of(parts: Parts, choice: Option<&Choice>) -> Self {
        let choice = parts.resolve(choice);
        Self { kind: parts.kind, list: parts.list, choice }
    }
}

/// Everything the mod list shows for a game.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    game: Game,
    profiles: Vec<ProfileView>,
    entries: Vec<EntryView>,
    /// How many files `Game Output` holds.
    output: usize,
}

/// The mod list's lines for a load order; `info_of` reads a mod's `Mod.toml` (only asked for mods that are there),
/// `trouble_of` says why it is broken, `includes(a, b)` whether mod `a` has every file of mod `b` itself, and `notes`
/// are the game updates' notes by mod.
fn entry_views(
    order: &LoadOrder,
    report: &SyncReport,
    info_of: impl Fn(&FolderName) -> ModInfo,
    trouble_of: impl Fn(&FolderName, &ModInfo) -> Option<Trouble>,
    includes: impl Fn(&str, &str) -> bool,
    notes: &std::collections::BTreeMap<String, crate::games::update::Note>,
) -> Vec<EntryView> {
    // (each mod's Mod.toml read once; the pages the profile's mods come from, for their requirements)
    let infos: Vec<Option<ModInfo>> = order
        .entries
        .iter()
        .map(|e| match e {
            Entry::Mod { name, .. } if !report.missing.iter().any(|m| m == name.as_str()) => Some(info_of(name)),
            _ => None,
        })
        .collect();
    let mut pages: std::collections::HashMap<u64, (bool, String)> = std::collections::HashMap::new();
    for (e, info) in order.entries.iter().zip(&infos) {
        if let (Entry::Mod { name, enabled, .. }, Some(id)) = (e, info.as_ref().and_then(|i| i.nexus_id)) {
            let page = pages.entry(id).or_insert_with(|| (false, name.to_string()));
            page.0 |= *enabled;
        }
    }
    let mut priority = 0;
    order
        .entries
        .iter()
        .zip(infos)
        .map(|(e, info)| match e {
            Entry::Separator { label } => EntryView {
                name: label.clone(),
                is_separator: true,
                enabled: true,
                priority: None,
                version: None,
                missing: false,
                parts: None,
                update_note: None,
                nexus_id: None,
                updates: None,
                author: None,
                installed: None,
                notes: None,
                trouble: None,
                tool: None,
                wins_over: Vec::new(),
                options: None,
                requirements: Vec::new(),
            },
            Entry::Mod { name, enabled, choice, wins_over } => {
                priority += 1;
                let missing = info.is_none();
                let info = info.unwrap_or_default();
                EntryView {
                    trouble: if missing { None } else { trouble_of(name, &info) },
                    requirements: requirement_views(&info, &pages, |other| includes(name.as_str(), other)),
                    name: name.to_string(),
                    is_separator: false,
                    enabled: *enabled,
                    priority: Some(priority),
                    parts: info.parts().map(|p| PartsView::of(p, choice.as_ref())),
                    version: info.version,
                    missing,
                    update_note: notes.get(name.as_str()).cloned(),
                    nexus_id: info.nexus_id,
                    updates: info.updates,
                    author: info.author,
                    installed: info.installed.map(|d| d.to_string()),
                    notes: info.notes,
                    tool: info.tool,
                    options: (!info.fomod.is_empty())
                        .then(|| info.source.as_deref().is_some_and(|s| std::path::Path::new(s).is_file())),
                    wins_over: wins_over.clone(),
                }
            }
        })
        .collect()
}

/// Whether mod `outer` has every file the game gets from mod `inner` at the same place (`inner` has some).
fn mod_includes(setup: &crate::library::GameSetup, outer: &str, inner: &str) -> bool {
    let files = |name: &str| -> std::collections::HashSet<String> {
        setup.mod_files(name).map_or_else(
            |_| std::collections::HashSet::new(),
            |list| list.into_iter().filter(|f| !f.dir && !f.hidden).map(|f| f.path.to_lowercase()).collect(),
        )
    };
    let inner = files(inner);
    !inner.is_empty() && inner.is_subset(&files(outer))
}

/// Who says what the game does with its mods' files.
fn judge<'a>(apps: &'a [SteamApp], game: &ManagedGame) -> Judge<'a> {
    let app = apps.iter().find(|a| Some(a.app_id) == game.steam_app_id());
    Judge { plugin: game.plugin(), game: app.map(|a| a.folder.as_path()) }
}

/// The view of an opened game.
fn view(data: &UserData, apps: &[SteamApp], game: &ManagedGame) -> Result<GameView> {
    // (The active profile first: bringing it in step with the mod folders may save it, which the counts then see.)
    let (order, report) = game.load_order()?;
    let notes = crate::games::update::notes(&game.setup).unwrap_or_else(|e| {
        log::warn!("{e}");
        std::collections::BTreeMap::new()
    });
    let judge = judge(apps, game);
    let trouble_of = |name: &FolderName, info: &ModInfo| judge.trouble(&game.setup.mods_dir().join(name), info);
    let includes = |outer: &str, inner: &str| mod_includes(&game.setup, outer, inner);
    let entries = entry_views(&order, &report, |name| game.setup.mod_info(name), trouble_of, includes, &notes);
    let output = game.setup.output_files().map_or(0, |files| files.iter().filter(|f| !f.dir).count());
    Ok(GameView { game: game.summary(data, apps)?, profiles: profile_views(game)?, entries, output })
}

/// A game's profiles, each with how many mods it has on.
fn profile_views(game: &ManagedGame) -> Result<Vec<ProfileView>> {
    let view = |p: FolderName| {
        let enabled_count = match game.setup.saved_load_order(&p) {
            Ok(order) => Some(order.enabled_count()),
            Err(e) => {
                log::warn!("{e}");
                None
            }
        };
        ProfileView { name: p.into(), enabled_count }
    };
    Ok(game.setup.profile_names()?.into_iter().map(view).collect())
}

/// Opens a game on `profile` (a tab's, #29; none: the one in use), lets `change` work on it, and answers with its view
/// afterwards. Every command answering with a game's view takes that `profile`.
fn change_game(
    state: &AppState,
    name: &str,
    profile: Option<&str>,
    change: impl FnOnce(&mut ManagedGame) -> Result<()>,
) -> Answer<GameView> {
    answer(state.user_data().and_then(|data| {
        let mut game = ManagedGame::open(data, name)?;
        if let Some(profile) = profile {
            game.show_profile(profile)?;
        }
        state.hold(data, &game)?;
        change(&mut game)?;
        game.keep_index_current();
        view(data, &state.steam_apps(false), &game)
    }))
}

/// Changes the active profile's load order with `edit` and saves it (logged as `what`), then answers with the view.
fn edit_order(
    state: &AppState,
    name: &str,
    profile: Option<&str>,
    what: &str,
    edit: impl FnOnce(&mut LoadOrder) -> Result<()>,
) -> Answer<GameView> {
    change_game(state, name, profile, |game| {
        let (mut order, _) = game.load_order()?;
        edit(&mut order)?;
        game.save_load_order(&order)?;
        log::info!("{}, {}: {what}", game.name, game.profile());
        Ok(())
    })
}

/// The mod list of a game's profile: `profile` (a tab's, #29), else the one in use.
#[tauri::command]
pub fn game_view(state: State, game: String, profile: Option<String>) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |_| Ok(()))
}

/// Turns mods on or off (one, the ones selected, or a separator's), saved once.
#[tauri::command]
pub fn set_mod_enabled(
    state: State,
    game: String,
    profile: Option<String>,
    names: Vec<String>,
    enabled: bool,
) -> Answer<GameView> {
    let what = format!("{} {}", names.join(", "), if enabled { "on" } else { "off" });
    edit_order(&state, &game, profile.as_deref(), &what, |o| names.iter().try_for_each(|n| o.set_enabled(n, enabled)))
}

/// Lets a mod win over the mods `over` inside packed files, or leaves it to the game's order again (`win` off; #58).
#[tauri::command]
pub fn let_mod_win(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    over: Vec<String>,
    win: bool,
) -> Answer<GameView> {
    let what = format!("{name} {} {}", if win { "wins over" } else { "no longer wins over" }, over.join(", "));
    edit_order(&state, &game, profile.as_deref(), &what, |o| o.set_wins_over(&name, &over, win))
}

/// Renames a mod: its folder and its entry in every profile.
#[tauri::command]
pub fn rename_mod(state: State, game: String, profile: Option<String>, old: String, new: String) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        crate::games::index_is_current();
        let renamed = g.setup.rename_mod(&old, &new)?;
        crate::games::update::rename(&g.setup, &old, renamed.as_str())
    })
}

/// Dismisses the game update's note on a mod (#11; its menu's Dismiss Update Note).
#[tauri::command]
pub fn dismiss_update_note(state: State, game: String, profile: Option<String>, name: String) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| crate::games::update::dismiss(&g.setup, &name))
}

/// Sets what Stroma does with a mod's updates (its menu's Auto Update and Ignore Updates; none: shows them).
#[tauri::command]
pub fn set_mod_updates(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    updates: Option<crate::library::mod_info::Updates>,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| g.setup.set_mod_updates(&name, updates))
}

/// Marks a mod as a tool, with where its files go, or (None) as an ordinary mod again (#65).
#[tauri::command]
pub fn set_mod_tool(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    tool: Option<crate::library::mod_info::ToolFiles>,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| g.setup.set_mod_tool(&name, tool))
}

/// A mod's files and folders, for the mod window (none: `Game Output`'s).
#[tauri::command]
pub async fn mod_files(
    state: State<'_>,
    game: String,
    name: Option<String>,
) -> Answer<Vec<crate::library::mod_files::FileView>> {
    let setup = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?.setup;
    let list = move || name.map_or_else(|| setup.output_files(), |name| setup.mod_files(&name));
    answer(tauri::async_runtime::spawn_blocking(list).await.map_err(|e| e.to_string())?)
}

/// [`change_game`] for a change to files the game reads: refused while it runs.
fn change_files(
    state: &AppState,
    game: &str,
    profile: Option<&str>,
    change: impl FnOnce(&mut ManagedGame) -> Result<()>,
) -> Answer<GameView> {
    change_game(state, game, profile, |g| {
        if crate::running::is_running(game) {
            let reason = "it is running: close it first".to_owned();
            return Err(Error::Refused { what: "Game", name: g.name.to_string(), reason });
        }
        crate::games::index_is_current();
        change(g)
    })
}

/// Hides files or folders of a mod from the game, or shows them again (the mod window's eyes).
#[tauri::command]
pub fn hide_mod_files(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    paths: Vec<String>,
    hidden: bool,
) -> Answer<GameView> {
    change_files(&state, &game, profile.as_deref(), |g| g.setup.hide_mod_files(&name, &paths, hidden))
}

/// Keeps the user's notes on a mod.
#[tauri::command]
pub fn set_mod_notes(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    notes: String,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| g.setup.set_mod_notes(&name, &notes))
}

/// Moves files of `Game Output` (none: all) into a mod: an installed one, or a new one called `name` (`new`).
#[tauri::command]
pub fn output_to_mod(
    state: State,
    game: String,
    profile: Option<String>,
    paths: Vec<String>,
    name: String,
    new: bool,
) -> Answer<GameView> {
    change_files(&state, &game, profile.as_deref(), |g| {
        if new {
            // (on, after every other mod: the game gets the files as it did from `Game Output`)
            let made = g.setup.output_as_mod(&paths, &name)?;
            let (mut order, _) = g.load_order()?;
            order.set_enabled(made.as_str(), true)?;
            g.save_load_order(&order)
        } else {
            g.setup.output_into_mod(&paths, &g.setup.existing_mod(&name)?)
        }
    })
}

/// Reads a mod's text file for the editor (the copy the game uses: `library/mod_texts.rs`).
#[tauri::command]
pub async fn mod_text(
    state: State<'_>,
    game: String,
    name: String,
    path: String,
) -> Answer<crate::library::mod_texts::TextView> {
    let setup = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?.setup;
    let read = move || setup.mod_text(&name, &path);
    answer(tauri::async_runtime::spawn_blocking(read).await.map_err(|e| e.to_string())?)
}

/// Saves a mod's text file. Answers with its new stamp; none: it changed on the disk since `stamp`, and wasn't saved.
#[tauri::command]
pub fn save_mod_text(
    state: State,
    game: String,
    name: String,
    path: String,
    text: String,
    encoding: crate::library::mod_texts::Encoding,
    stamp: Option<String>,
) -> Answer<Option<String>> {
    let mut saved = None;
    change_files(&state, &game, None, |g| {
        saved = g.setup.save_mod_text(&name, &path, &text, encoding, stamp.as_deref())?;
        Ok(())
    })?;
    Ok(saved)
}

/// Deletes files of `Game Output` (none: all), to the Recycle Bin. The interface asks first.
#[tauri::command]
pub fn delete_output(state: State, game: String, profile: Option<String>, paths: Vec<String>) -> Answer<GameView> {
    change_files(&state, &game, profile.as_deref(), |g| g.setup.delete_output(&paths))
}

/// Shows a file of a mod (none: of `Game Output`) in Explorer, selected; no path: the folder itself.
#[tauri::command]
pub async fn reveal_mod_file(state: State<'_>, game: String, name: Option<String>, path: String) -> Answer<()> {
    let file = answer(state.user_data().and_then(|data| {
        let setup = ManagedGame::open(data, &game)?.setup;
        let dir = match name {
            Some(name) => setup.mods_dir().join(setup.existing_mod(&name)?),
            None => setup.output_dir(),
        };
        Ok(if path.is_empty() { dir } else { dir.join(path) })
    }))?;
    reveal_in_windows(file).await
}

/// Deletes a mod (to the Recycle Bin) and its entry in every profile. The interface asks first.
#[tauri::command]
pub fn delete_mod(state: State, game: String, profile: Option<String>, name: String) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        crate::games::index_is_current();
        g.setup.delete_mod(&name)
    })
}

/// Shows a mod's folder in Explorer, selected (no mod: the `Mods` folder itself).
#[tauri::command]
pub async fn reveal_mod(state: State<'_>, game: String, name: Option<String>) -> Answer<()> {
    let dir = answer(state.user_data().and_then(|data| {
        let setup = ManagedGame::open(data, &game)?.setup;
        Ok(match name {
            Some(name) => setup.mods_dir().join(setup.existing_mod(&name)?),
            None => setup.mods_dir(),
        })
    }))?;
    reveal_in_windows(dir).await
}

/// Shows a conflict's file in Explorer: mod `name`'s copy of the game's file `path` (the Conflicts view's Reveal in
/// File Explorer).
#[tauri::command]
pub async fn reveal_conflict(
    state: State<'_>,
    game: String,
    profile: Option<String>,
    name: String,
    path: String,
) -> Answer<()> {
    let file = answer((|| {
        let mut managed = ManagedGame::open(state.user_data()?, &game)?;
        if let Some(profile) = &profile {
            managed.show_profile(profile)?;
        }
        let (order, _) = managed.load_order()?;
        crate::conflicts::source(&managed.setup, &order, &name, &path)
            .ok_or_else(|| Error::NotFound { what: "file", name: format!("{name}\\{path}") })
    })())?;
    reveal_in_windows(file).await
}

/// Moves an entry (positions in the list as it is).
#[tauri::command]
pub fn move_entry(state: State, game: String, profile: Option<String>, from: usize, to: usize) -> Answer<GameView> {
    edit_order(&state, &game, profile.as_deref(), &format!("entry {from} moved to {to}"), |o| o.move_entry(from, to))
}

/// Adds a separator at a position.
#[tauri::command]
pub fn add_separator(
    state: State,
    game: String,
    profile: Option<String>,
    label: String,
    at: usize,
) -> Answer<GameView> {
    edit_order(&state, &game, profile.as_deref(), &format!("separator {label} added at {at}"), |o| {
        o.add_separator(&label, at)
    })
}

/// Renames a separator.
#[tauri::command]
pub fn rename_separator(
    state: State,
    game: String,
    profile: Option<String>,
    old: String,
    new: String,
) -> Answer<GameView> {
    edit_order(&state, &game, profile.as_deref(), &format!("separator {old} renamed {new}"), |o| {
        o.rename_separator(&old, &new)
    })
}

/// Removes a separator (its mods stay where they are).
#[tauri::command]
pub fn remove_separator(state: State, game: String, profile: Option<String>, label: String) -> Answer<GameView> {
    edit_order(&state, &game, profile.as_deref(), &format!("separator {label} removed"), |o| o.remove_separator(&label))
}

/// Switches the active profile.
#[tauri::command]
pub fn switch_profile(state: State, game: String, profile: String) -> Answer<GameView> {
    change_game(&state, &game, None, |g| g.switch_profile(&profile))
}

/// Creates a profile (empty, or a copy of another) and switches to it.
#[tauri::command]
pub fn create_profile(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    copy_of: Option<String>,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| g.create_profile(&name, copy_of.as_deref()))
}

/// Renames a profile (and keeps it active if it was).
#[tauri::command]
pub fn rename_profile(
    state: State,
    game: String,
    profile: Option<String>,
    old: String,
    new: String,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| g.rename_profile(&old, &new))
}

/// Deletes a profile; when it was active, another one becomes active first.
#[tauri::command]
pub fn delete_profile(state: State, game: String, profile: String) -> Answer<GameView> {
    change_game(&state, &game, None, |g| g.delete_profile(&profile))
}

/// What an install did: the game's view afterwards, how many mods were installed, and the archives waiting for an
/// answer (mods with parts: which to use; mods the game would get nothing from: where their files go).
#[derive(Debug, Serialize)]
pub struct InstallReport {
    view: GameView,
    installed: usize,
    pending: Vec<PendingView>,
    /// Files hidden from the game in the mods replaced that the new ones don't have, by mod.
    unhidden: std::collections::BTreeMap<String, Vec<String>>,
}

/// An archive unpacked and waiting for the user's answer (`finish_install` / `cancel_install`).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingView {
    id: u64,
    title: String,
    version: Option<String>,
    author: Option<String>,
    description: Option<String>,
    /// The archive's full path.
    archive: String,
    /// What the install dialog asks: which of its parts to use.
    parts: Option<PartsView>,
    /// What the window that sorts its files starts with (#55); none: they don't need it.
    sort: Option<SortView>,
    /// What its FOMOD installer asks (#61); none: it has none, or it was answered.
    fomod: Option<fomod::Question>,
    /// The installed mod it replaces, when that is known.
    replaces: Option<String>,
}

/// An archive's files and how they are laid out, for the user to sort.
#[derive(Debug, Serialize)]
pub struct SortView {
    files: Vec<crate::library::mod_files::FileView>,
    layout: Layout,
    look: Look,
}

/// What a layout comes to (`lay_out_install`).
#[derive(Debug, Serialize)]
pub struct Laid {
    look: Look,
    parts: Option<PartsView>,
}

/// An archive waiting, and the installed mod it replaces when that is known.
type Waiting = (Staged, Option<FolderName>);

/// The archives waiting for an answer, by id; a dropped one removes its staging folder.
#[derive(Default)]
pub struct PendingInstalls {
    staged: Mutex<HashMap<u64, Waiting>>,
    /// What Nexus Mods said of each (`nexus_lookup`), for `Mod.toml` and the picture.
    found: Mutex<HashMap<u64, Found>>,
    next: AtomicU64,
}

impl PendingInstalls {
    /// Keeps an archive until it is answered; `sort`: its files are to be sorted first.
    fn add(&self, staged: Staged, replaces: Option<FolderName>, sort: bool) -> Result<PendingView> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let sort = sort
            .then(|| {
                let (layout, look) = (staged.layout().clone(), staged.look().clone());
                Ok::<_, Error>(SortView { files: staged.files()?, layout, look })
            })
            .transpose()?;
        let view = PendingView {
            id,
            title: replaces.as_ref().map_or_else(|| staged.title(), ToString::to_string),
            version: staged.info.version.clone(),
            author: staged.info.author.clone(),
            description: staged.info.description.clone(),
            archive: staged.archive().display().to_string(),
            parts: parts_of(&staged),
            fomod: staged.question(),
            sort,
            replaces: replaces.as_ref().map(ToString::to_string),
        };
        lock(&self.staged).insert(id, (staged, replaces));
        Ok(view)
    }

    /// A waiting archive and what Nexus Mods said of it, taken out.
    fn take(&self, id: u64) -> Option<(Waiting, Option<Found>)> {
        let found = lock(&self.found).remove(&id);
        lock(&self.staged).remove(&id).map(|staged| (staged, found))
    }

    /// A waiting archive's path.
    fn archive(&self, id: u64) -> Option<std::path::PathBuf> {
        lock(&self.staged).get(&id).map(|(s, _)| s.archive().to_owned())
    }

    /// Works on a waiting archive.
    fn with<T>(&self, id: u64, work: impl FnOnce(&mut Staged) -> Result<T>) -> Result<T> {
        let mut staged = lock(&self.staged);
        work(&mut staged.get_mut(&id).ok_or_else(|| Error::not_found("install", id.to_string()))?.0)
    }

    fn picture_url(&self, id: u64) -> Option<String> {
        lock(&self.found).get(&id).and_then(|f| f.picture_url.clone())
    }
}

/// The parts of a staged mod, as every profile starts with them.
fn parts_of(staged: &Staged) -> Option<PartsView> {
    staged.info.parts().map(|parts| PartsView::of(parts, None))
}

// --- Downloads (#10)

/// The Downloads view's contents: the game's downloads folder and the downloads in it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadsView {
    /// The folder.
    pub folder: String,
    /// Whether the user chose it (else the game's own `Downloads\`).
    pub chosen: bool,
    pub downloads: Vec<crate::library::downloads::Download>,
}

fn downloads_view(data: &UserData, game: &ManagedGame) -> Result<DownloadsView> {
    let (dir, chosen) = game.downloads_dir(data);
    let downloads = crate::library::downloads::list(&dir, &game.setup)?;
    Ok(DownloadsView { folder: dir.display().to_string(), chosen, downloads })
}

/// The game's downloads.
#[tauri::command]
pub async fn downloads(state: State<'_>, game: String) -> Answer<DownloadsView> {
    let data = answer(state.user_data())?.clone();
    tauri::async_runtime::spawn_blocking(move || {
        answer(ManagedGame::open(&data, &game).and_then(|g| downloads_view(&data, &g)))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Finds a game without a plugin on Nexus Mods by its store's name and keeps the answer in its `Game.toml`; answers its
/// name there (none: Nexus has no such game). A game that has one already isn't asked about.
#[tauri::command]
pub async fn nexus_find_game(state: State<'_>, nexus: NexusState<'_>, game: String) -> Answer<Option<String>> {
    let data = answer(state.user_data())?;
    let managed = answer(ManagedGame::open(data, &game))?;
    if let Some(domain) = managed.nexus_domain() {
        return Ok(Some(domain.to_owned()));
    }
    let apps = state.steam_apps(false);
    let app = apps.iter().find(|a| Some(a.app_id) == managed.steam_app_id());
    let name = app.map_or(managed.name.as_str(), |a| a.name.as_str());
    let Some(found) = answer(crate::nexus::games::find(nexus.client(), name).await)? else {
        log::info!("{}: Nexus Mods has no game named like {name}", managed.name);
        return Ok(None);
    };
    let domain = found.domain.clone();
    answer(state.held_for(data, &game, |g| g.set_nexus_game(found)))?;
    Ok(Some(domain))
}

/// The Nexus Mods pages of the game's downloads (`ids`): kept from earlier this run, or all asked again (`fresh`).
#[tauri::command]
pub async fn nexus_pages(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    ids: Vec<u64>,
    fresh: bool,
) -> Answer<Vec<crate::nexus::pages::Page>> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let Some(domain) = managed.nexus_domain() else { return Ok(Vec::new()) };
    answer(nexus.pages(domain, &ids, fresh).await)
}

/// Copies what each installed mod's Nexus page lists as required into its `Mod.toml` (the pages read this run, else
/// asked of Nexus), for the mod list's warnings. Answers whether any changed (the mod list is then read again); a
/// page Nexus doesn't answer leaves what the mod had.
#[tauri::command]
pub async fn note_requirements(state: State<'_>, nexus: NexusState<'_>, game: String) -> Answer<bool> {
    let data = answer(state.user_data())?.clone();
    let name = game.clone();
    let (domain, mods) = answer(
        tauri::async_runtime::spawn_blocking(move || -> Result<_> {
            let g = ManagedGame::open(&data, &name)?;
            let mods: Vec<(String, u64, Vec<crate::library::mod_info::Requirement>)> = g
                .setup
                .mod_names()?
                .into_iter()
                .filter_map(|n| {
                    let info = g.setup.mod_info(&n);
                    Some((n.to_string(), info.nexus_id?, info.requirement))
                })
                .collect();
            Ok((g.nexus_domain().map(str::to_owned), mods))
        })
        .await
        .map_err(|e| e.to_string())?,
    )?;
    let Some(domain) = domain.filter(|_| !mods.is_empty()) else { return Ok(false) };
    let mut ids: Vec<u64> = mods.iter().map(|m| m.1).collect();
    ids.sort_unstable();
    ids.dedup();
    let pages = answer(nexus.pages(&domain, &ids, false).await)?;
    let changed: Vec<_> = mods
        .into_iter()
        .filter_map(|(name, id, had)| {
            let page = pages.iter().find(|p| p.mod_id == id)?;
            (page.requirements != had).then(|| (name, page.requirements.clone()))
        })
        .collect();
    if changed.is_empty() {
        return Ok(false);
    }
    log::info!("{game}: requirements changed for {} mod(s)", changed.len());
    let data = answer(state.user_data())?.clone();
    answer(
        tauri::async_runtime::spawn_blocking(move || -> Result<bool> {
            let g = ManagedGame::open(&data, &game)?;
            for (name, requirements) in changed {
                g.setup.edit_mod_info(&name, |info| info.requirement = requirements)?;
            }
            Ok(true)
        })
        .await
        .map_err(|e| e.to_string())?,
    )
}

/// Ignores a requirement of a mod's (or warns about it again): its Nexus page goes into, or out of, the mod's
/// `ignored-requirements`.
#[tauri::command]
pub fn ignore_requirement(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    nexus_id: u64,
    ignore: bool,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        g.setup.edit_mod_info(&name, |info| {
            info.ignored_requirements.retain(|&id| id != nexus_id);
            if ignore {
                info.ignored_requirements.push(nexus_id);
            }
        })
    })
}

/// The whole description of a Nexus Mods page of the game (`BBCode`), for the mod window; the interface keeps it.
#[tauri::command]
pub async fn nexus_description(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    mod_id: u64,
) -> Answer<Option<String>> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let Some(domain) = managed.nexus_domain() else { return Ok(None) };
    answer(crate::nexus::pages::description(nexus.client(), domain, mod_id).await)
}

/// A mod the signed-in account tracks on Nexus Mods (#47), and the installed mods from its page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedMod {
    mod_id: u64,
    /// The installed mods whose `Mod.toml` names this page (their folder names).
    installed: Vec<String>,
}

/// The game's mods the account tracks on Nexus Mods (the Downloads view's Tracked section, #47): read once a run, or
/// again when `fresh`. None: no one is signed in, or the game isn't on Nexus Mods.
#[tauri::command]
pub async fn nexus_tracked(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    fresh: bool,
) -> Answer<Option<Vec<TrackedMod>>> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let (Some(domain), setup) = (managed.nexus_domain(), &managed.setup) else { return Ok(None) };
    if nexus.view().account.is_none() {
        return Ok(None);
    }
    let tracked = answer(nexus.tracked(fresh).await)?;
    let pages: Vec<(String, Option<u64>)> =
        answer(setup.mod_names())?.into_iter().map(|n| (n.to_string(), setup.mod_info(&n).nexus_id)).collect();
    Ok(Some(
        tracked
            .into_iter()
            .filter(|t| t.domain_name == domain)
            .map(|t| TrackedMod {
                mod_id: t.mod_id,
                installed: pages.iter().filter(|(_, id)| *id == Some(t.mod_id)).map(|(n, _)| n.clone()).collect(),
            })
            .collect(),
    ))
}

/// The game's mods the account endorsed on Nexus Mods (their page ids; the mod list's marks, #47). None: no one is
/// signed in, or the game isn't on Nexus Mods.
#[tauri::command]
pub async fn nexus_endorsed(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    fresh: bool,
) -> Answer<Option<Vec<u64>>> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let Some(domain) = managed.nexus_domain() else { return Ok(None) };
    if nexus.view().account.is_none() {
        return Ok(None);
    }
    let found = answer(nexus.endorsements(fresh).await)?;
    Ok(Some(found.into_iter().filter(|e| e.domain_name == domain && e.endorsed()).map(|e| e.mod_id).collect()))
}

/// Endorses (`endorse`) a mod page of the game on Nexus Mods, or abstains; `version`: the installed mod's.
#[tauri::command]
pub async fn nexus_endorse(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    mod_id: u64,
    version: Option<String>,
    endorse: bool,
) -> Answer<()> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let domain = answer(managed.nexus_domain().ok_or(Error::NotFound { what: "Nexus Mods game", name: game }))?;
    answer(nexus.endorse(domain, mod_id, version.as_deref(), endorse).await)
}

/// Tracks (`track`) or untracks a mod page of the game on Nexus Mods (#47).
#[tauri::command]
pub async fn nexus_track(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    mod_id: u64,
    track: bool,
) -> Answer<()> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let domain = answer(managed.nexus_domain().ok_or(Error::NotFound { what: "Nexus Mods game", name: game }))?;
    answer(nexus.track(domain, mod_id, track).await)
}

/// A Nexus Mods page's files, newest first (the mod page's Changelog).
#[tauri::command]
pub async fn nexus_files(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    mod_id: u64,
) -> Answer<Vec<crate::nexus::files::ModFile>> {
    let Some(game_id) = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?.nexus_game_id()
    else {
        return Ok(Vec::new());
    };
    let mut files = answer(nexus.files(game_id, &[mod_id], false).await)?.remove(&mod_id).unwrap_or_default();
    files.sort_by_key(|f| std::cmp::Reverse(f.date));
    Ok(files)
}

/// An installed download's update, by Nexus's files (`nexus/files.rs`).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadUpdate {
    /// The download's key.
    pub key: String,
    /// The installed mod it was checked for, and what it does with its updates.
    pub mod_name: String,
    pub updates: Option<crate::library::mod_info::Updates>,
    /// The installed file it was checked for.
    pub installed_file: u64,
    pub update: crate::nexus::files::Update,
    /// The update's file, when there is one.
    pub file: Option<crate::nexus::files::ModFile>,
}

/// The updates of the installed downloads whose Nexus file is known (all asked of Nexus again when `fresh`).
#[tauri::command]
pub async fn download_updates(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    fresh: bool,
) -> Answer<Vec<DownloadUpdate>> {
    use crate::library::mod_info::Updates;
    use crate::nexus::files::{update_for, Update};
    if let Err(e) = identify_files(&state, &nexus, &game).await {
        log::warn!("{game}: mods' Nexus files not looked up: {e}");
    }
    let data = answer(state.user_data())?.clone();
    let (game_id, list, choices) = tauri::async_runtime::spawn_blocking(move || {
        answer(ManagedGame::open(&data, &game).and_then(|g| {
            // (each mod's update choice, from its Mod.toml)
            let choices: std::collections::HashMap<String, _> =
                g.setup.mod_names()?.into_iter().map(|n| (n.to_string(), g.setup.mod_info(&n).updates)).collect();
            Ok((g.nexus_game_id(), downloads_view(&data, &g)?.downloads, choices))
        }))
    })
    .await
    .map_err(|e| e.to_string())??;
    let updates_of = |name: &str| choices.get(name).copied().flatten();
    let Some(game_id) = game_id else { return Ok(Vec::new()) };
    // (the installed downloads with a page, and their mods with a known file)
    let checked: Vec<_> = list
        .into_iter()
        .filter_map(|d| {
            let mods: Vec<_> = d.installed.into_iter().filter_map(|m| Some((m.file_id?, m.name))).collect();
            Some((d.key, d.mod_id?, mods)).filter(|(_, _, mods)| !mods.is_empty())
        })
        .collect();
    let ids: Vec<u64> = checked.iter().map(|c| c.1).collect();
    let files = answer(nexus.files(game_id, &ids, fresh).await)?;
    Ok(checked
        .into_iter()
        .filter_map(|(key, mod_id, mods)| {
            let page = files.get(&mod_id).map_or(&[][..], Vec::as_slice);
            // (one per page: a mod of it that has an update, before one that hasn't or whose updates are ignored)
            let (update, (installed_file, mod_name)) =
                mods.into_iter().map(|m| (update_for(page, m.0), m)).min_by_key(|(update, (_, name))| {
                    !matches!(update, Update::Available { .. }) || updates_of(name) == Some(Updates::Ignore)
                })?;
            let file = match &update {
                Update::Available { file_id } => page.iter().find(|f| f.file_id == *file_id).cloned(),
                _ => None,
            };
            Some(DownloadUpdate { key, updates: updates_of(&mod_name), mod_name, installed_file, update, file })
        })
        .collect())
}

/// The archives looked up by [`identify_files`] that Nexus didn't know, this run of Stroma: (path, size, changed).
static ASKED: Mutex<std::collections::BTreeSet<(std::path::PathBuf, u64, u64)>> =
    Mutex::new(std::collections::BTreeSet::new());

/// A mod installed with its Nexus page but not its file (from an imported list, or an archive without notes) can't be
/// checked for updates, which follow files ([`crate::nexus::files`]): its archive, still in the downloads, is looked
/// up on Nexus by its MD5, and the file found (on the mod's own page) goes into its `Mod.toml`. Once: an archive
/// Nexus doesn't know is asked again only after Stroma restarts.
async fn identify_files(state: &State<'_>, nexus: &NexusState<'_>, game: &str) -> Result<()> {
    use crate::nexus::lookup;
    type Unknown = (String, u64, (std::path::PathBuf, u64, u64), String);
    let data = state.user_data()?.clone();
    let name = game.to_owned();
    let (domain, unknown) = tauri::async_runtime::spawn_blocking(move || -> Result<(Option<String>, Vec<Unknown>)> {
        let g = ManagedGame::open(&data, &name)?;
        let Some(domain) = g.nexus_domain().map(str::to_owned) else { return Ok((None, Vec::new())) };
        let mut unknown = Vec::new();
        for mod_name in g.setup.mod_names()? {
            let info = g.setup.mod_info(&mod_name);
            let (Some(page), None, Some(source)) = (info.nexus_id, info.nexus_file_id, info.source) else { continue };
            let path = std::path::PathBuf::from(source);
            let Ok(meta) = std::fs::metadata(&path) else { continue };
            let changed = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
            let key = (path, meta.len(), changed.map_or(0, |d| d.as_secs()));
            if lock(&ASKED).contains(&key) {
                continue;
            }
            match lookup::md5_of(&key.0) {
                Ok(md5) => unknown.push((mod_name.to_string(), page, key, md5)),
                Err(e) => log::warn!("{e}"),
            }
        }
        Ok((Some(domain), unknown))
    })
    .await
    .map_err(|e| Error::nexus("looking up a file", e.to_string()))??;
    let Some(domain) = domain.filter(|_| !unknown.is_empty()) else { return Ok(()) };
    let md5s: Vec<String> = unknown.iter().map(|u| u.3.clone()).collect();
    let hits = lookup::all_by_hashes(nexus.client(), &md5s, &domain).await?;
    let mut found = Vec::new();
    for ((mod_name, page, key, _), hits) in unknown.into_iter().zip(hits) {
        match hits.iter().find(|f| f.mod_id == page).and_then(|f| f.file_id) {
            Some(file) => found.push((mod_name, file)),
            None => drop(lock(&ASKED).insert(key)),
        }
    }
    log::info!("{game}: {} mod(s) without their Nexus file; found by MD5: {}", md5s.len(), found.len());
    let data = state.user_data()?.clone();
    let name = game.to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let g = ManagedGame::open(&data, &name)?;
        for (mod_name, file) in found {
            g.setup.edit_mod_info(&mod_name, |info| info.nexus_file_id = Some(file))?;
        }
        Ok(())
    })
    .await
    .map_err(|e| Error::nexus("looking up a file", e.to_string()))?
}

/// "Change Downloads Folder...": Windows' folder picker, starting in the folder in use; the one picked becomes the
/// game's downloads folder on this PC (its own `Downloads\` picked: back to that). Cancelled: nothing changes.
#[tauri::command]
pub async fn choose_downloads_folder(
    window: tauri::WebviewWindow,
    state: State<'_>,
    game: String,
) -> Answer<DownloadsView> {
    let data = answer(state.user_data())?.clone();
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    tauri::async_runtime::spawn_blocking(move || {
        answer(ManagedGame::open(&data, &game).and_then(|g| {
            let (start, _) = g.downloads_dir(&data);
            if let Some(dir) = crate::desktop::pick_folder(hwnd, "Change Downloads Folder", &start) {
                g.set_downloads_dir(&data, Some(dir))?;
            }
            downloads_view(&data, &g)
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// "Reset Downloads Folder": back to the game's own `Downloads\` folder on this PC.
#[tauri::command]
pub fn reset_downloads_folder(state: State<'_>, game: String) -> Answer<DownloadsView> {
    answer(state.user_data().and_then(|data| {
        let g = ManagedGame::open(data, &game)?;
        g.set_downloads_dir(data, None)?;
        downloads_view(data, &g)
    }))
}

/// "Open Downloads Folder": the game's downloads folder in Explorer (made first when it isn't there yet).
#[tauri::command]
pub async fn open_downloads_folder(window: tauri::WebviewWindow, state: State<'_>, game: String) -> Answer<()> {
    let dir = answer(state.user_data().and_then(|data| {
        let (dir, _) = ManagedGame::open(data, &game)?.downloads_dir(data);
        crate::files::create_dirs([&dir])?;
        Ok(dir)
    }))?;
    open_in_windows(window, dir).await
}

/// Shows one of a game's downloads (`file`, in its downloads folder) in Explorer, selected.
#[tauri::command]
pub async fn reveal_download(state: State<'_>, game: String, file: String) -> Answer<()> {
    let path = answer(state.user_data().and_then(|data| {
        let (dir, _) = ManagedGame::open(data, &game)?.downloads_dir(data);
        Ok(dir.join(FolderName::new(&file)?))
    }))?;
    reveal_in_windows(path).await
}

/// Deletes one download's archives (to the Recycle Bin, with their notes). The interface asks first.
#[tauri::command]
pub fn delete_download(state: State, game: String, files: Vec<String>) -> Answer<()> {
    answer(state.user_data().and_then(|data| {
        let (dir, _) = ManagedGame::open(data, &game)?.downloads_dir(data);
        crate::library::downloads::delete(&dir, &files)
    }))
}

/// Which Nexus Mods file a waiting archive is (the install dialog asks as it opens): by its MD5 when Nexus can be
/// reached and knows it, else what the download's notes or file name say (`nexus/lookup.rs`). None: nothing says.
#[tauri::command]
pub async fn nexus_lookup(
    state: State<'_>,
    nexus: NexusState<'_>,
    pending: tauri::State<'_, PendingInstalls>,
    game: String,
    id: u64,
) -> Answer<Option<Found>> {
    use crate::nexus::lookup;
    let archive = pending.archive(id).ok_or_else(|| Error::not_found("install", id.to_string()).to_string())?;
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let domain = managed.nexus_domain();
    let mut found = None;
    if let Some(domain) = domain {
        let path = archive.clone();
        let md5 =
            tauri::async_runtime::spawn_blocking(move || lookup::md5_of(&path)).await.map_err(|e| e.to_string())?;
        match md5 {
            Ok(md5) => match lookup::by_hash(nexus.client(), &md5, domain).await {
                Ok(hit) => found = hit,
                Err(e) => log::warn!("{e}"),
            },
            Err(e) => log::warn!("{e}"),
        }
    }
    let found = found.or_else(|| lookup::offline(&archive));
    if let Some(f) = &found {
        lock(&pending.found).insert(id, f.clone());
    }
    Ok(found)
}

/// Installs mods (#5): archives dropped on the window (`files`), or, without `files`, those picked in Windows' file
/// picker (VS Code's Install from VSIX...: "Install Mod from File", several at once, "&Install"). An archive named as
/// an installed mod asks Replace or Keep Both; Cancel skips it. Answers none installed when the picker was closed.
/// rar archives take 7-Zip: fetched first when it isn't there yet (`tools.rs`).
/// `replace`: an update of that installed mod, which the archive replaces without asking (its parts as chosen).
#[tauri::command]
pub async fn install_mods(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    game: String,
    profile: Option<String>,
    files: Option<Vec<String>>,
    replace: Option<String>,
) -> Answer<InstallReport> {
    use tauri::Manager;
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let archives: Vec<std::path::PathBuf> = match files {
        Some(files) => files.into_iter().map(Into::into).collect(),
        None => tauri::async_runtime::spawn_blocking(move || {
            crate::desktop::pick_files(
                hwnd,
                "Install Mod from File",
                ("Mod Archives", crate::library::install::ARCHIVES),
                "&Install",
            )
        })
        .await
        .map_err(|e| e.to_string())?,
    };
    let seven_zip = seven_zip_for(&app, archives.iter().map(std::path::PathBuf::as_path)).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let (mut installed, mut pending) = (0, Vec::new());
        let mut unhidden = std::collections::BTreeMap::new();
        let waiting = app.state::<PendingInstalls>();
        let apps = app.state::<AppState>().steam_apps(false);
        let view = change_game(&app.state::<AppState>(), &game, profile.as_deref(), |g| {
            // (ended once all are in, or one failed: the progress shows for the whole run)
            let _done = Finally(|| crate::progress::done(&app, INSTALL_TASK));
            for (n, archive) in archives.iter().enumerate() {
                report_install(&app, archive, (n + 1, archives.len()));
                let old = replace.as_deref().map(|old| g.setup.existing_mod(old)).transpose()?;
                let mut staged = stage_one(g, &apps, archive, seven_zip.as_deref(), old.as_ref())?;
                let page = g.nexus_domain().zip(staged.info.nexus_id);
                let known = page.and_then(|(domain, id)| app.state::<Nexus>().page_name(domain, id));
                staged.page_name = known.or(staged.page_name.take());
                crate::games::index_is_current();
                if staged.question().is_some() {
                    pending.push(waiting.add(staged, old, false)?);
                } else if staged.look().trouble.is_some() {
                    pending.push(waiting.add(staged, old, true)?);
                } else if let Some(name) = old {
                    // (an update: it takes the mod's place, its parts as each profile chose them)
                    let Some(drop) = edits_to_drop(hwnd, g, &staged, &name) else { continue };
                    let gone = g.setup.finish(staged, &name, &drop)?;
                    unhidden.extend((!gone.is_empty()).then(|| (name.to_string(), gone)));
                    log::info!("{}: updated {name} from {}", g.name, archive.display());
                    installed += 1;
                } else if staged.info.parts().is_some() {
                    pending.push(waiting.add(staged, None, false)?);
                } else if place(hwnd, g, staged, None, &mut unhidden)? {
                    installed += 1;
                }
            }
            Ok(())
        })?;
        Ok(InstallReport { view, installed, pending, unhidden })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 7-Zip, fetched when it isn't there yet, if one of `archives` needs it.
async fn seven_zip_for(
    app: &tauri::AppHandle,
    mut archives: impl Iterator<Item = &std::path::Path>,
) -> Answer<Option<std::path::PathBuf>> {
    use tauri::Manager;
    if !archives.any(crate::library::install::needs_seven_zip) {
        return Ok(None);
    }
    Ok(Some(answer(app.state::<crate::tools::Tools>().seven_zip(app).await)?))
}

/// Gets a mod's files ready for the user to sort (#55): those of `archive` ("Choose Files..." on a download), or of the
/// installed mod `name` ("Fix Files...": its archive's, or its own when that is gone), which it then replaces.
#[tauri::command]
pub async fn sort_files(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    archive: Option<String>,
    name: Option<String>,
) -> Answer<PendingView> {
    use tauri::Manager;
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let name = answer(name.map(|name| managed.setup.existing_mod(&name)).transpose())?;
    let source = archive.clone().or_else(|| managed.setup.mod_info(name.as_ref()?).source);
    let seven_zip = seven_zip_for(&app, source.iter().map(std::path::Path::new)).await?;
    let apps = state.steam_apps(false);
    tauri::async_runtime::spawn_blocking(move || {
        let waiting = app.state::<PendingInstalls>();
        answer((|| {
            let staged = if let (None, Some(name)) = (&archive, &name) {
                managed.setup.stage_again(name, judge(&apps, &managed), seven_zip.as_deref())?
            } else {
                let archive = std::path::PathBuf::from(archive.unwrap_or_default());
                stage_one(&managed, &apps, &archive, seven_zip.as_deref(), None)?
            };
            waiting.add(staged, name, true)
        })())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Lays a waiting archive out as the user sorted it, and answers what the game gets from it so.
#[tauri::command]
pub async fn lay_out_install(app: tauri::AppHandle, game: String, id: u64, layout: Layout) -> Answer<Laid> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let apps = state.steam_apps(false);
        answer((|| {
            let managed = ManagedGame::open(state.user_data()?, &game)?;
            app.state::<PendingInstalls>().with(id, |staged| {
                staged.lay_out(&layout, judge(&apps, &managed))?;
                Ok(Laid { look: staged.look().clone(), parts: parts_of(staged) })
            })
        })())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Unpacks an archive among a waiting archive's files (a folder of its name takes its place), and answers the files.
#[tauri::command]
pub async fn unpack_in_install(
    app: tauri::AppHandle,
    id: u64,
    path: String,
) -> Answer<Vec<crate::library::mod_files::FileView>> {
    use tauri::Manager;
    let seven_zip = seven_zip_for(&app, [std::path::Path::new(&path)].into_iter()).await?;
    tauri::async_runtime::spawn_blocking(move || {
        answer(app.state::<PendingInstalls>().with(id, |staged| {
            staged.unpack_inside(&path, seven_zip.as_deref())?;
            staged.files()
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Installs an archive that waited for an answer, laid out as it is now (or by its installer's `answers`), with the
/// parts chosen (every profile starts with them; none: its profiles' own choice, or all). An installed mod of its name
/// asks Replace or Keep Both, as `install_mods`, unless it is known to replace one.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // (each is the command's own argument, as the interface sends it)
pub async fn finish_install(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    game: String,
    profile: Option<String>,
    id: u64,
    choice: Option<Choice>,
    answers: Option<Vec<fomod::Answer>>,
) -> Answer<InstallReport> {
    use tauri::Manager;
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    // (the mod page's picture, when Nexus named one: a failed download leaves the mod without it, logged)
    let picture = match app.state::<PendingInstalls>().picture_url(id) {
        Some(url) => match fetch_picture(&url).await {
            Ok(picture) => Some(picture),
            Err(e) => {
                log::warn!("the mod's picture couldn't be downloaded: {e}");
                None
            }
        },
        None => None,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let taken = app.state::<PendingInstalls>().take(id).ok_or_else(|| Error::not_found("install", id.to_string()));
        let mut installed = 0;
        let mut unhidden = std::collections::BTreeMap::new();
        let view = change_game(&app.state::<AppState>(), &game, profile.as_deref(), |g| {
            let ((mut staged, replaces), found) = taken?;
            if let Some(answers) = &answers {
                staged.answer_fomod(answers, judge(&app.state::<AppState>().steam_apps(false), g))?;
            }
            report_install(&app, staged.archive(), (1, 1));
            let _done = Finally(|| crate::progress::done(&app, INSTALL_TASK));
            if let Some(found) = found {
                staged.info.nexus_id = Some(found.mod_id);
                staged.info.nexus_file_id = found.file_id.or(staged.info.nexus_file_id);
                staged.info.version = staged.info.version.take().or(found.file_version);
                staged.page_name = found.mod_name.or(staged.page_name.take());
            }
            if let Some((name, bytes)) = picture {
                staged.add_file(&name, &bytes)?;
                staged.info.picture = Some(name);
            }
            let placed = match replaces {
                Some(name) if g.setup.has_mod(&name) => {
                    if crate::running::is_running(&game) {
                        return Err(Error::refused("Game", g.name.as_str(), "it is running: close it first"));
                    }
                    crate::games::index_is_current();
                    put(hwnd, g, staged, &name, choice, &mut unhidden)?
                }
                _ => place(hwnd, g, staged, choice, &mut unhidden)?,
            };
            installed = usize::from(placed);
            Ok(())
        })?;
        Ok(InstallReport { view, installed, pending: Vec::new(), unhidden })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Downloads a mod page's picture: its file name in the mod (`Mod picture.<ext>`, the extension the address has) and
/// its bytes.
async fn fetch_picture(url: &str) -> std::result::Result<(String, Vec<u8>), String> {
    let ext = url
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .filter(|e| ["png", "jpg", "jpeg", "webp", "gif"].contains(&e.as_str()))
        .unwrap_or_else(|| "png".into());
    let client = crate::net::client().map_err(|e| e.to_string())?;
    let bytes = crate::net::download(&client, url, |_| {}).await.map_err(|e| e.without_url().to_string())?;
    Ok((format!("Mod picture.{ext}"), bytes))
}

/// What a waiting archive's installer shows for `answers`, as the user answers (#61).
#[tauri::command]
pub fn fomod_state(
    pending: tauri::State<PendingInstalls>,
    id: u64,
    answers: Vec<fomod::Answer>,
) -> Answer<fomod::State> {
    answer(pending.with(id, |staged| staged.fomod_state(&answers)))
}

/// A picture of a waiting archive's installer (its path in the archive), as a `data:` address for the dialog; none
/// when it can't be read.
#[tauri::command]
pub fn fomod_image(pending: tauri::State<PendingInstalls>, id: u64, path: String) -> Option<String> {
    use base64::Engine as _;
    let bytes = pending.with(id, |staged| staged.fomod_image(&path)).ok()?;
    let ext = path.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    let kind = match ext.as_str() {
        "jpg" | "jpeg" => "jpeg",
        "gif" | "webp" | "bmp" => ext.as_str(),
        _ => "png",
    };
    Some(format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// Change Options... (#61): unpacks the archive the installed mod `name` came from again, for its installer to ask its
/// questions anew, starting from the answers it was given; the mod is replaced once they are answered.
#[tauri::command]
pub async fn change_options(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    name: String,
) -> Answer<PendingView> {
    use tauri::Manager;
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let name = answer(managed.setup.existing_mod(&name))?;
    let source = managed.setup.mod_info(&name).source.map(std::path::PathBuf::from).filter(|s| s.is_file());
    let Some(archive) = source else {
        let reason = "the archive it was installed from is gone: download it again to change its options";
        return Err(Error::refused("Mod", name.as_str(), reason).to_string());
    };
    let seven_zip = seven_zip_for(&app, [archive.as_path()].into_iter()).await?;
    let apps = state.steam_apps(false);
    tauri::async_runtime::spawn_blocking(move || {
        answer((|| {
            let mut staged = stage_one(&managed, &apps, &archive, seven_zip.as_deref(), Some(&name))?;
            if !staged.ask_again() {
                return Err(Error::refused("Mod", name.as_str(), "its archive has no installer that asks anything"));
            }
            app.state::<PendingInstalls>().add(staged, Some(name), false)
        })())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Drops an archive that waited for the install dialog (Cancel): its unpacked files are removed.
#[tauri::command]
pub fn cancel_install(pending: tauri::State<PendingInstalls>, id: u64) {
    drop(pending.take(id));
}

/// Sets which parts of a mod the active profile uses (the mod list's checkboxes and radios, the dialog's Save).
#[tauri::command]
pub fn choose_parts(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    choice: Choice,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        let name = FolderName::new(&name)?;
        g.setup.choose_parts(&name, Some(g.profile()), choice)?;
        log::info!("{}, {}: parts of {name} chosen", g.name, g.profile());
        Ok(())
    })
}

/// Runs its closure when dropped: a progress ended however its work ends.
struct Finally<F: FnMut()>(F);

impl<F: FnMut()> Drop for Finally<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

/// Installing, in the status bar's progress (VS Code's window progress, as an extension installs).
const INSTALL_TASK: &str = "install";

/// Shows which archive is being installed: "Installing Mods: Cool Mod.zip (2 of 5)".
fn report_install(app: &tauri::AppHandle, archive: &std::path::Path, (at, of): (usize, usize)) {
    let file = archive.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    let message = if of > 1 { format!("{file} ({at} of {of})") } else { file };
    crate::progress::report(app, INSTALL_TASK, "Installing Mods", Some(message));
}

/// Unpacks and prepares one archive for `game` (refused unless it is an archive Stroma installs).
/// `of`: the installed mod it is a version of, when that is known.
fn stage_one(
    game: &ManagedGame,
    apps: &[SteamApp],
    archive: &std::path::Path,
    seven_zip: Option<&std::path::Path>,
    of: Option<&FolderName>,
) -> Result<Staged> {
    use crate::library::install;
    let file = archive.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    if !install::is_archive(archive) {
        return Err(Error::NotAnArchive { name: file, archives: install::archives_named() });
    }
    let mut staged = game.setup.stage(archive, judge(apps, game), seven_zip, of)?;
    staged.fomod_ready(file_state(game, judge(apps, game).game), judge(apps, game))?;
    Ok(staged)
}

/// What a file a mod's installer asks about is in `game` (a game path): in the game's folder or a mod that is on in
/// the active profile, in a mod that is off, or nowhere.
fn file_state<'a>(game: &ManagedGame, folder: Option<&'a std::path::Path>) -> impl Fn(&str) -> FileState + 'a {
    let order = game.load_order().map_or_else(|_| LoadOrder::default(), |(order, _)| order);
    let mods: Vec<(std::path::PathBuf, bool)> = order
        .entries
        .iter()
        .filter_map(|e| match e {
            Entry::Mod { name, enabled, .. } => Some((game.setup.mods_dir().join(name), *enabled)),
            Entry::Separator { .. } => None,
        })
        .collect();
    move |path| {
        let there = |dir: &std::path::Path| dir.join(path).is_file();
        if folder.is_some_and(there) || mods.iter().any(|(dir, on)| *on && there(dir)) {
            FileState::Active
        } else if mods.iter().any(|(dir, _)| there(dir)) {
            FileState::Inactive
        } else {
            FileState::Missing
        }
    }
}

/// Before `staged` replaces the installed mod `name`: the files the user edited that the new version is to have as its
/// author made them, asked when they are in question (none: cancelled).
fn edits_to_drop(hwnd: isize, game: &ManagedGame, staged: &Staged, name: &FolderName) -> Option<Vec<String>> {
    const SHOWN: usize = 10;
    if !game.setup.has_mod(name) {
        return Some(Vec::new());
    }
    let same = staged.same_as(&game.setup.mod_info(name));
    let files = game.setup.edits_in_question(name, &staged.root(), same);
    if files.is_empty() {
        return Some(files);
    }
    let list = files.iter().take(SHOWN).cloned().collect::<Vec<_>>().join("\n");
    let more = if files.len() > SHOWN { format!("\nand {} more", files.len() - SHOWN) } else { String::new() };
    let why = if same { "" } else { "\n\nThe new version has other ones, so yours may not fit it." };
    let chosen = crate::desktop::ask(
        hwnd,
        crate::desktop::DialogKind::Warning,
        &format!("Do you want to keep the files you edited in '{name}'?"),
        &format!("{list}{more}{why}"),
        &["&Keep Mine", "&Use the Mod's"],
        0,
    )?;
    Some(if chosen == 0 { Vec::new() } else { files })
}

/// Puts a staged mod into `game`, asking first when its name is taken, or an installed mod came from the same download
/// under another name (Windows' task dialog, as VS Code's explorer asks before replacing a file); `choice`: the parts every profile starts with. Whether it was installed (false:
/// Cancel).
fn place(
    hwnd: isize,
    game: &ManagedGame,
    staged: Staged,
    choice: Option<Choice>,
    unhidden: &mut std::collections::BTreeMap<String, Vec<String>>,
) -> Result<bool> {
    let mut name = staged.name()?;
    let taken = if game.setup.has_mod(&name) { Some(name.clone()) } else { game.setup.same_download(&staged)? };
    if let Some(old) = taken {
        let other = game.setup.free_mod_name(&name)?;
        let chosen = crate::desktop::ask(
            hwnd,
            crate::desktop::DialogKind::Warning,
            &format!("The mod '{old}' is already installed. Do you want to replace it?"),
            &format!(
                "Replace keeps its place in the load order and whether it is on; its files go to the Recycle Bin. \
                 Keep Both installs this one as '{other}'."
            ),
            &["&Replace", "&Keep Both"],
            0,
        );
        match chosen {
            Some(0) => name = old,
            Some(_) => name = other,
            None => return Ok(false),
        }
    }
    crate::games::index_is_current();
    put(hwnd, game, staged, &name, choice, unhidden)
}

/// Puts a staged mod into `game` as `name`, in place of the one there. Whether it was (false: Cancel when asked about
/// the files edited in that one).
fn put(
    hwnd: isize,
    game: &ManagedGame,
    staged: Staged,
    name: &FolderName,
    choice: Option<Choice>,
    unhidden: &mut std::collections::BTreeMap<String, Vec<String>>,
) -> Result<bool> {
    let archive = staged.archive().to_owned();
    let Some(drop) = edits_to_drop(hwnd, game, &staged, name) else { return Ok(false) };
    let gone = game.setup.finish(staged, name, &drop)?;
    unhidden.extend((!gone.is_empty()).then(|| (name.to_string(), gone)));
    if let Some(choice) = choice {
        game.setup.choose_parts(name, None, choice)?;
    }
    log::info!("{}: installed {name} from {}", game.name, archive.display());
    Ok(true)
}

/// The work going on in the background now, for the status bar (later changes come as `progress` events).
#[tauri::command]
pub fn progress_tasks(tasks: tauri::State<crate::progress::Tasks>) -> Vec<crate::progress::Task> {
    tasks.list()
}

/// The Nexus Mods state as Tauri hands it to a command.
type NexusState<'a> = tauri::State<'a, Nexus>;

/// The Nexus Mods account: whether this build can sign in, who is signed in, a sign-in waiting.
#[tauri::command]
pub fn nexus_account(nexus: NexusState) -> AccountView {
    nexus.view()
}

/// "Sign in with Nexus Mods": opens Nexus's sign-in in the browser and answers once it sends the user back (or the
/// sign-in is cancelled, declined or times out).
#[tauri::command]
pub async fn nexus_sign_in(app: tauri::AppHandle, nexus: NexusState<'_>) -> Answer<AccountView> {
    use tauri_plugin_opener::OpenerExt as _;
    let open = |url: &str| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|e| Error::nexus("signing in", format!("the browser couldn't be opened: {e}")))
    };
    answer(nexus.sign_in(open).await)
}

/// "Use a Nexus Mods API Key...": checks the key with Nexus and keeps it (the fallback until Nexus registers Stroma).
#[tauri::command]
pub async fn nexus_use_api_key(key: String, nexus: NexusState<'_>) -> Answer<AccountView> {
    answer(nexus.use_api_key(&key).await)
}

/// Checks the kept sign-in with Nexus at start (the interface asks once, while signed in): the account as Nexus has it
/// now, and the API's limits with the answer. Nexus out of reach is only logged (starting offline says nothing).
#[tauri::command]
pub async fn nexus_refresh(nexus: NexusState<'_>) -> Answer<crate::nexus::AccountView> {
    match nexus.refresh().await {
        Ok(view) => return Ok(view),
        Err(Error::Nexus { reason, .. }) if reason == crate::nexus::client::REFUSED => {
            log::warn!("Nexus Mods refused the kept sign-in");
        }
        Err(e) => log::warn!("Nexus Mods: the sign-in wasn't checked: {e}"),
    }
    Ok(nexus.view()) // (a refused sign-in: `refused` in it)
}

/// The Nexus Mods API's limits as the last answer gave them (`nexus-limits` events follow each change).
#[tauri::command]
pub fn nexus_limits(nexus: NexusState) -> crate::nexus::client::Limits {
    nexus.limits()
}

/// Cancel on a waiting sign-in.
#[tauri::command]
pub fn nexus_cancel_sign_in(nexus: NexusState) {
    nexus.cancel_sign_in();
}

/// "Sign Out".
#[tauri::command]
pub async fn nexus_sign_out(nexus: NexusState<'_>) -> Answer<AccountView> {
    answer(nexus.sign_out().await)
}

// --- Updates (update.rs)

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

/// "Check for Updates...": finding none says so in Windows' dialog, as VS Code's.
#[tauri::command]
pub async fn check_for_updates(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    updater: UpdaterState<'_>,
) -> Answer<()> {
    let found = answer(updater.check(&app).await)?;
    if !found {
        let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
        tauri::async_runtime::spawn_blocking(move || {
            crate::desktop::tell(
                hwnd,
                crate::desktop::DialogKind::Info,
                "There are currently no updates available.",
                "",
            );
        });
    }
    Ok(())
}

/// The update button while an update is available but not downloaded: download it.
#[tauri::command]
pub async fn download_update(app: tauri::AppHandle, updater: UpdaterState<'_>) -> Answer<()> {
    answer(updater.download(&app).await)
}

/// "Restart to Update": the new exe in place, then it starts and takes over from this window (`handoff.rs`).
#[tauri::command]
pub fn restart_to_update(app: tauri::AppHandle, window: tauri::WebviewWindow, updater: UpdaterState) -> Answer<()> {
    let exe = answer(updater.apply(&app))?;
    answer(crate::handoff::start(&app, &window, &exe, &[], true))
}

/// The page has drawn: the window shows now, and a window taken over from closes (`handoff.rs`).
#[tauri::command]
pub fn window_ready(window: tauri::WebviewWindow, incoming: tauri::State<crate::handoff::Incoming>) {
    crate::handoff::finish(&window, &incoming);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requirements_stand_by_the_profiles_mods() {
        use crate::library::mod_info::Requirement;
        let page =
            |id: u64, name: &str| Requirement { name: name.into(), nexus_id: Some(id), ..Requirement::default() };
        let info = ModInfo {
            nexus_id: Some(1),
            requirement: vec![
                page(1, "Itself"),
                page(2, "On"),
                page(3, "Off"),
                page(4, "Missing"),
                page(5, "Ignored"),
                page(6, "Included"),
                Requirement { name: "A DLC".into(), dlc: true, ..Requirement::default() },
                Requirement { notes: Some("RECOMMENDED - Speedometer".into()), ..page(3, "Recommended") },
            ],
            ignored_requirements: vec![5],
            ..ModInfo::default()
        };
        let pages = std::collections::HashMap::from([
            (2, (true, "B".to_owned())),
            (3, (false, "C".to_owned())),
            (5, (false, "E".to_owned())),
            (6, (false, "F".to_owned())),
        ]);
        let views = requirement_views(&info, &pages, |name| name == "F");
        assert_eq!(
            views.iter().map(|r| r.optional).collect::<Vec<_>>(),
            [false; 6].into_iter().chain([true]).collect::<Vec<_>>()
        );
        let got: Vec<_> = views.into_iter().take(6).map(|r| (r.name, r.state, r.installed)).collect();
        assert_eq!(
            got,
            [
                ("On".to_owned(), Stands::Met, Some("B".to_owned())),
                ("Off".to_owned(), Stands::Off, Some("C".to_owned())),
                ("Missing".to_owned(), Stands::Missing, None),
                ("Ignored".to_owned(), Stands::Ignored, Some("E".to_owned())),
                ("Included".to_owned(), Stands::Included, Some("F".to_owned())),
                ("A DLC".to_owned(), Stands::Unchecked, None),
            ],
            "its own page left out"
        );
    }

    #[test]
    fn a_mod_includes_another_when_it_has_every_file_of_it() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = crate::library::GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        for (name, files) in [
            ("Base", &["r6\\a.reds", "R6\\b.reds"][..]),
            ("Expansion", &["r6\\A.reds", "r6\\b.reds", "r6\\c.reds"]),
            ("Part", &["r6\\a.reds"]),
            ("Empty", &[]),
        ] {
            let dir = setup.mods_dir().join(name);
            std::fs::create_dir_all(dir.join("r6")).unwrap();
            for f in files {
                std::fs::write(dir.join(f), "x").unwrap();
            }
            std::fs::write(dir.join("Mod.toml"), "").unwrap();
        }
        assert!(mod_includes(&setup, "Expansion", "Base"), "case ignored, Mod.toml left out");
        assert!(!mod_includes(&setup, "Part", "Base"));
        assert!(!mod_includes(&setup, "Expansion", "Empty"), "nothing to include");
        assert!(!mod_includes(&setup, "Expansion", "Gone"));
    }

    #[test]
    fn a_stroma_handing_over_lets_go_of_its_games_and_takes_none() {
        use crate::games::tests::{id, setup, steam_app};
        let (tmp, data, library) = setup();
        let apps = [steam_app(&tmp, 1, "Test Game")];
        crate::games::add_steam_game_to(&data, &library, &apps, 1).unwrap();
        let game = ManagedGame::open(&data, &id(&library, "Test Game")).unwrap();
        let (old, next) = (AppState::new(Ok(data.clone())), AppState::new(Ok(data.clone())));
        old.hold(&data, &game).unwrap();
        assert!(next.hold(&data, &game).is_err(), "held by the old one");

        old.hand_over(true);
        let e = old.hold(&data, &game).unwrap_err().to_string();
        assert!(e.contains("restarting to update"), "{e}");
        next.hold(&data, &game).expect("the next one opens it at once");

        next.let_go();
        old.hand_over(false); // (the next one quit before taking over)
        old.hold(&data, &game).expect("the old one takes it again");
    }

    #[test]
    fn only_web_addresses_open_as_links() {
        assert!(is_web_address("https://www.nexusmods.com/skyrim/mods/1?tab=files") && is_web_address("http://a.b"));
        for url in
            ["file:///C:/a.exe", "C:\\a.exe", "https://", "https:///x", "https://a b", "steam://run/1", "https://a\\b"]
        {
            assert!(!is_web_address(url), "{url}");
        }
    }

    #[test]
    fn entry_views_number_mods_only_and_leave_missing_ones_without_a_version() {
        let name = |n: &str| FolderName::new(n).unwrap();
        let order = LoadOrder {
            entries: vec![
                Entry::Mod { name: name("A"), enabled: true, choice: None, wins_over: Vec::new() },
                Entry::Separator { label: "S".into() },
                Entry::Mod { name: name("Gone"), enabled: false, choice: None, wins_over: Vec::new() },
                Entry::Mod { name: name("B"), enabled: false, choice: None, wins_over: Vec::new() },
            ],
        };
        let report = SyncReport { missing: vec!["Gone".into()], ..SyncReport::default() };
        let notes = std::collections::BTreeMap::new();
        let views = entry_views(
            &order,
            &report,
            |n| ModInfo { version: Some(format!("{n} 1.0")), ..ModInfo::default() },
            |_, _| None,
            |_, _| false,
            &notes,
        );
        let summary: Vec<_> =
            views.iter().map(|v| (v.name.as_str(), v.priority, v.version.as_deref(), v.missing)).collect();
        assert_eq!(
            summary,
            [
                ("A", Some(1), Some("A 1.0"), false),
                ("S", None, None, false),
                ("Gone", Some(2), None, true),
                ("B", Some(3), Some("B 1.0"), false),
            ]
        );
        assert!(views[1].is_separator && views[1].enabled);
    }

    #[test]
    fn without_user_data_every_command_says_why() {
        let state = AppState::new(Err(Error::not_found("folder", "x")));
        let e = state.user_data().unwrap_err().to_string();
        assert!(e.starts_with("Stroma has no data folder") && e.contains("\"x\""), "{e}");
        assert!(dismiss(&state, "drive-root".into()).is_err());
    }

    #[test]
    fn only_known_notices_can_be_dismissed_and_the_file_comes_first() {
        let tmp = tempfile::tempdir().unwrap();
        let data = UserData { dir: tmp.path().to_owned() };
        data.create_folders().unwrap();
        let state = AppState::new(Ok(data.clone()));
        assert!(matches!(dismiss(&state, "made-up".into()), Err(Error::NotFound { .. })));
        dismiss(&state, "desktop".into()).unwrap();
        dismiss(&state, "desktop".into()).unwrap();
        assert_eq!(Settings::read_or_default(&data.settings_file()).dismissed_notices, ["desktop"]);
    }
}
