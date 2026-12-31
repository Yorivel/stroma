//! User data and libraries.

use super::*;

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
    // (Steam started a game through Stroma, steam_start.rs)
    let games: Vec<String> =
        args.windows(2).filter(|w| w[0] == crate::steam_start::PLAY_ARG).map(|w| w[1].clone()).collect();
    if !links.is_empty() || !archives.is_empty() || !games.is_empty() {
        let state = app.state::<AppState>();
        {
            let mut given = lock(&state.given);
            given.links.extend(links);
            given.archives.extend(archives);
            given.games.extend(games);
        }
        let _ = app.emit("given", ());
    }
    let markers = args.iter().map(std::path::Path::new).filter(|p| {
        p.file_name().is_some_and(|n| crate::files::same_name(&n.to_string_lossy(), crate::libraries::MARKER))
    });
    let dirs: Vec<std::path::PathBuf> = markers.filter_map(|marker| Some(marker.parent()?.to_owned())).collect();
    if dirs.is_empty() {
        return;
    }
    // (off this thread, the window's at the start: a copy is asked about in it)
    let app = app.clone();
    std::thread::spawn(move || dirs.iter().for_each(|dir| add_given(&app, dir)));
}

/// Adds the library at `dir`, which Stroma was opened with, and tells the interface.
fn add_given(app: &tauri::AppHandle, dir: &std::path::Path) {
    use tauri::{Emitter, Manager};
    let state = app.state::<AppState>();
    let user = app.get_webview_window("main").map_or(Asker::WINDOWS, |window| Asker::of(&window));
    let added = state.user_data().and_then(|data| add_library_asking(data, &user, dir));
    let _ = match answer(added) {
        Ok(Some(library)) => app.emit("library-added", library.dir.display().to_string()),
        Ok(None) => Ok(()),
        Err(message) => app.emit("open-failed", message),
    };
}

/// Adds the library at `dir`; a copy of a known library (the same id) is asked about first: kept as a separate
/// library (a new id), or not added. None when not added.
fn add_library_asking(
    data: &UserData,
    user: &Asker,
    dir: &std::path::Path,
) -> Result<Option<crate::libraries::Library>> {
    if let Some(original) = crate::libraries::copy_of(data, dir) {
        let separate = user.ask(
            DialogKind::Info,
            &format!("'{}' is a copy of the library {}.", dir.display(), original.dir.display()),
            &format!(
                "Stroma can keep the copy as a library of its own, its games as separate games. To use it instead of \
                 {} (it moved), remove or rename that one first.",
                original.dir.display()
            ),
            &["Keep It as a &Separate Library"],
            Some(0),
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
    let (user, hwnd) = (Asker::of(&window), window.hwnd().map_or(0, |h| h.0 as isize));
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
        answer(add_library_asking(&data, &user, &target).map(|l| l.map(|l| l.dir.display().to_string())))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The notices about where the libraries were put, and how Stroma runs, that the user hasn't dismissed.
#[tauri::command]
pub fn library_notices(state: State) -> Answer<Vec<Notice>> {
    answer(state.user_data().map(|data| {
        let dismissed = state.settings().dismissed_notices.clone();
        let notices: Vec<Notice> = crate::libraries::available(data)
            .iter()
            .flat_map(|library| placement::notices(&library.dir, &dismissed))
            .chain(placement::blocked_drops(crate::desktop::drops_are_blocked(), &dismissed))
            .collect();
        for n in &notices {
            log::info!("notice: {}", n.id);
        }
        notices
    }))
}

/// What became of the moves of games that were cut short, until the window has said so.
#[derive(Default)]
pub struct CutMoves {
    settled: Mutex<Vec<crate::games::CutMove>>,
    /// The ids, before and after, of the games that were in their new place alone already at the start.
    moved: Mutex<Vec<(String, String)>>,
}

/// Settles the moves of games to other drives that were cut short; the window is told of each (`moves-settled`).
pub fn settle_moves(app: &tauri::AppHandle, data: &crate::user_data::UserData) {
    let handle = app.clone();
    let settling = crate::games::settle_moves(data, move |what| {
        lock(&tauri::Manager::state::<CutMoves>(&handle).settled).push(what);
        let _ = tauri::Emitter::emit(&handle, "moves-settled", ());
    });
    lock(&tauri::Manager::state::<CutMoves>(app).moved).extend(settling.moved);
}

/// [`settle_moves`] once more: the Stroma this one took over from has quit, maybe in the middle of one.
pub fn settle_moves_again(app: &tauri::AppHandle) {
    if let Ok(data) = tauri::Manager::state::<super::AppState>(app).user_data() {
        settle_moves(app, data);
    }
}

/// The ids of the games that moved while the window was closed, before and after: what it remembers by them follows.
#[tauri::command]
pub fn moved_games(moves: tauri::State<CutMoves>) -> Vec<(String, String)> {
    std::mem::take(&mut *lock(&moves.moved))
}

/// [`CutMoves`], each given once.
#[tauri::command]
pub fn cut_moves(moves: tauri::State<CutMoves>) -> Vec<crate::games::CutMove> {
    std::mem::take(&mut *lock(&moves.settled))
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

/// The user's own themes; `themes-changed` says when there are others.
#[tauri::command]
pub fn own_themes(state: State) -> Answer<Vec<crate::user_data::themes::ThemeFile>> {
    answer(state.user_data().and_then(|data| crate::user_data::themes::all(&data.themes())))
}

/// Makes a theme: a copy of the one `from`, or an empty one. Its id.
#[tauri::command]
pub fn make_theme(state: State, name: String, based_on: String, from: Option<String>) -> Answer<String> {
    let dir = answer(state.user_data())?.themes();
    let id = answer(crate::user_data::themes::make(&dir, &name, &based_on, from.as_deref()))?;
    log::info!("theme made: {id}");
    Ok(id)
}

/// Changes single lines of a theme's file.
#[tauri::command]
pub fn change_theme(state: State, id: String, lines: Vec<crate::user_data::themes::Line>) -> Answer<()> {
    answer(state.user_data().and_then(|data| crate::user_data::themes::change(&data.themes(), &id, &lines)))
}

/// Moves a theme to the Recycle Bin.
#[tauri::command]
pub async fn delete_theme(state: State<'_>, id: String) -> Answer<()> {
    let dir = answer(state.user_data())?.themes();
    let delete = move || crate::user_data::themes::delete(&dir, &id).map(|()| log::info!("theme deleted: {id}"));
    tauri::async_runtime::spawn_blocking(delete).await.map_err(|e| e.to_string()).and_then(answer)
}

/// Opens the folder of the user's own themes in Explorer.
#[tauri::command]
pub async fn open_themes_folder(window: tauri::WebviewWindow, state: State<'_>) -> Answer<()> {
    let folder = answer(state.user_data())?.themes();
    answer(crate::files::create_dirs([&folder]))?;
    super::open_in_windows(window, folder).await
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
    pub(super) fn of(settings: &Settings) -> Self {
        let set = settings.set.iter().cloned().collect();
        let off = crate::shell::State { links: false, archive_menu: false };
        Self {
            values: SettingValues { file: settings.clone(), windows: crate::shell::state() },
            set,
            defaults: SettingValues { file: Settings::default(), windows: off },
            list: settings::in_order(crate::shell::SETTINGS),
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

/// "Do not ask me again" on the question before a deletion for good: remembered in Settings.toml, and the interface told.
pub(super) fn stop_asking_for_good(app: &tauri::AppHandle, state: &AppState) -> Result<()> {
    use tauri::Emitter;
    let view = set_one(state, "confirm-permanent-delete", false.into())?;
    if let Err(e) = app.emit("settings-changed", view) {
        log::warn!("settings-changed: {e}");
    }
    Ok(())
}

/// Help > About, as VS Code's: Stroma's version and its release's `date`, the `WebView2` that
/// draws it and Windows. The text when its Copy was chosen, for a report.
#[tauri::command]
pub async fn about(app: tauri::AppHandle, window: tauri::WebviewWindow, date: Option<String>) -> Option<String> {
    let lines = [
        ("Version", Some(app.package_info().version.to_string())),
        ("Date", date),
        ("WebView2", tauri::webview_version().ok()),
        ("OS", crate::desktop::windows_version()),
    ];
    let text: Vec<String> = lines.into_iter().filter_map(|(name, value)| Some(format!("{name}: {}", value?))).collect();
    let text = text.join("\n");
    let user = Asker::of(&window);
    let shown = move || user.tell_to_copy("Stroma", &text).then_some(text);
    tauri::async_runtime::spawn_blocking(shown).await.ok().flatten()
}

/// The questions of the core that wait for an answer (question.rs), which the interface is told of with `question`.
#[tauri::command]
pub fn open_questions(questions: tauri::State<crate::question::Questions>) -> Vec<crate::question::Shown> {
    questions.fetch()
}

/// The user's answer to one of them: the button (none: Cancel, or OK), and whether its box was ticked.
#[tauri::command]
pub fn answer_question(
    questions: tauri::State<crate::question::Questions>,
    id: u64,
    chosen: Option<usize>,
    checked: bool,
) {
    questions.answer(id, (chosen, checked));
}
