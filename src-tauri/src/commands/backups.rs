//! Backups (#39, backup.rs).

use super::*;

/// The long tasks the interface can cancel (a backup, an import), by id: each one's flag.
static CANCELS: Mutex<Vec<(String, Arc<std::sync::atomic::AtomicBool>)>> = Mutex::new(Vec::new());

/// A cancellable task running: its flag in [`CANCELS`], taken out when dropped.
pub(super) struct Cancellable(String, pub(super) Arc<std::sync::atomic::AtomicBool>);

impl Cancellable {
    pub(super) fn start(id: String) -> Self {
        let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        lock(&CANCELS).push((id.clone(), flag.clone()));
        Self(id, flag)
    }

    /// Whether it was told to stop.
    pub(super) fn stopped(&self) -> bool {
        self.1.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Whether a task runs whose id starts with `prefix`.
    pub(super) fn any(prefix: &str) -> bool {
        lock(&CANCELS).iter().any(|(id, _)| id.starts_with(prefix))
    }
}

impl Drop for Cancellable {
    fn drop(&mut self) {
        // (its own flag only: a task by the same id still running keeps its own)
        lock(&CANCELS).retain(|(id, flag)| *id != self.0 || !Arc::ptr_eq(flag, &self.1));
        lock(&KEEP).retain(|id| *id != self.0); // (paused just as it ended: nothing to keep)
    }
}

/// The downloads that were paused, by task id: what came of each file, to go on from or to let go of.
static PAUSED: Mutex<Vec<(String, std::path::PathBuf)>> = Mutex::new(Vec::new());

/// Cancels the task `id` (its notification's Cancel); `keep`: pauses it, a download keeping what has come. A paused one
/// that is cancelled loses that too.
#[tauri::command]
pub fn cancel_task(id: String, keep: Option<bool>) -> Answer<()> {
    if let Some((_, flag)) = lock(&CANCELS).iter().find(|(t, _)| *t == id) {
        if keep == Some(true) {
            lock(&KEEP).push(id);
        }
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
        return Ok(());
    }
    let part = {
        let mut paused = lock(&PAUSED);
        let at = paused.iter().position(|(t, _)| *t == id);
        at.map(|at| paused.remove(at).1)
    };
    match part.map(|part| (crate::nexus::download::drop_part(&part), part)) {
        Some((Err(e), part)) => Err(format!("{} couldn't be deleted: {e}", part.display())),
        _ => Ok(()),
    }
}

/// The tasks told to stop that are to keep what has come.
static KEEP: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The download `id` stopped with `part` there: kept when it was paused, else let go of.
pub(super) fn stopped(id: &str, part: std::path::PathBuf) {
    let kept = {
        let mut keep = lock(&KEEP);
        let before = keep.len();
        keep.retain(|t| t != id);
        keep.len() < before
    };
    if kept {
        let mut paused = lock(&PAUSED);
        paused.retain(|(t, _)| t != id);
        paused.push((id.to_owned(), part));
    } else {
        let _ = crate::nexus::download::drop_part(&part);
    }
}

/// The download `id` was left with `part` there by an earlier run of Stroma: it counts as paused.
pub(super) fn left(id: &str, part: std::path::PathBuf) {
    let mut paused = lock(&PAUSED);
    paused.retain(|(t, _)| t != id);
    paused.push((id.to_owned(), part));
}

/// A progress callback for a channel: sends `[done, total]` when the per mille changes (not per buffer).
pub(super) fn progress_to(channel: tauri::ipc::Channel<(u64, u64)>) -> impl FnMut(u64, u64) {
    let mut last = u64::MAX;
    move |done, total| {
        let now = (done * 1000).checked_div(total).unwrap_or(1000);
        if now != last {
            last = now;
            let _ = channel.send((done, total));
        }
    }
}

/// Notes where the backups of `games` went, one file each in the same order (fewer when it was cancelled).
fn note_made(data: &UserData, games: &[&ManagedGame], files: &[std::path::PathBuf]) {
    use crate::user_data::backups::{Backup, Backups};
    let made = games.iter().zip(files).map(|(game, file)| Backup {
        file: file.display().to_string(),
        game: game.name.to_string(),
        library: game.id.library.clone(),
        made: crate::clock::now(),
    });
    // (the backup is made all the same)
    if let Err(e) = Backups::note(&data.backups_file(), made.collect()) {
        log::warn!("the backup isn't in the Storage page's list: {e}");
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
    let _at_work = answer(state.work_on(&managed))?;
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let today = crate::clock::today();
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>> {
        let start = crate::desktop::known_folder("%DOCUMENTS%").unwrap_or_default();
        let name = format!("{} {today}.zip", managed.name);
        let title = format!("Back Up {}", managed.name);
        let Some(to) = crate::desktop::save_file(hwnd, &title, &start, &name, ("Zip Archives", &["zip"])) else {
            return Ok(None);
        };
        let task = Cancellable::start(format!("backup:{game}"));
        let include = crate::backup::Include { profiles, downloads };
        let done = crate::backup::back_up(&data, &managed, include, &to, &task.1, &mut progress_to(progress))?;
        if done {
            note_made(&data, &[&managed], std::slice::from_ref(&to));
        }
        Ok(done.then(|| to.display().to_string()))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// Back Up All Games... and Back Up... with several games picked (#43): Windows' folder picker (Documents to start),
/// then one backup each, named as a single backup (task id `backup:all`, the progress of them all on `progress`). The
/// files written; None when no folder was chosen. A cancel keeps the ones complete before it.
#[tauri::command]
pub async fn back_up_games(
    window: tauri::WebviewWindow,
    state: State<'_>,
    games: Vec<String>,
    profiles: bool,
    downloads: bool,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<Option<Vec<String>>> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(games.iter().map(|g| ManagedGame::open(&data, g)).collect::<Result<Vec<_>>>())?;
    for game in &managed {
        answer(state.hold(&data, game))?;
    }
    let _at_work = answer(managed.iter().map(|g| state.work_on(g)).collect::<Result<Vec<_>>>())?;
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let today = crate::clock::today();
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<Vec<String>>> {
        let start = crate::desktop::known_folder("%DOCUMENTS%").unwrap_or_default();
        let title = format!("Back Up {} Games To", managed.len());
        let Some(folder) = crate::desktop::pick_folder(hwnd, &title, &start) else { return Ok(None) };
        let task = Cancellable::start("backup:all".to_owned());
        let include = crate::backup::Include { profiles, downloads };
        let mut told = progress_to(progress);
        let (written, _) = crate::backup::back_up_all(&data, &managed, include, &folder, &today, &task.1, &mut told)?;
        note_made(&data, &managed.iter().collect::<Vec<_>>(), &written);
        Ok(Some(written.iter().map(|f| f.display().to_string()).collect()))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// "Move to Library...": moves the game into the library `library`, or a folder of the user's own `own` (made a
/// library first, as Add Game's own folder), as `ManagedGame::move_to` (task id `move:<game>`, its progress on
/// `progress`). The game's new id, or None if cancelled. Refused while it runs or
/// something is done to it ([`AppState::take_away`]).
#[tauri::command]
pub async fn move_game(
    state: State<'_>,
    game: String,
    library: Option<String>,
    own: Option<String>,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<Option<crate::games::Moved>> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    answer(state.hold(&data, &managed))?; // (refused when another Stroma has it)
    let to = answer(match (library, own) {
        (Some(id), _) => crate::libraries::find(&data, &id),
        (None, Some(dir)) => crate::libraries::own_folder(&data, std::path::Path::new(&dir)),
        (None, None) => Err(Error::not_found("library", "to move to")),
    })?;
    // (its lock file is in the folder: given up for the move, and not taken again until it is over)
    let _going = answer(state.take_away(&managed))?;
    lock(&state.locks).remove(&game);
    let moved = tauri::async_runtime::spawn_blocking(move || -> Result<Option<crate::games::Moved>> {
        let task = Cancellable::start(format!("move:{game}"));
        let mut report = progress_to(progress);
        let moved = managed.move_to(&data, &to, &task.1, &mut report)?;
        // (the default profile's mods made ready again: what a start outside Stroma reads names the old folder)
        if let Some(moved) = &moved {
            ManagedGame::open(&data, &moved.id)?.keep_index_current();
        }
        Ok(moved)
    })
    .await;
    moved.map_err(|e| e.to_string()).and_then(answer)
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

/// A game imported from a backup.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    id: String,
    /// Why a start outside Stroma has no mods yet though the backup's game plays them there; None: it has, or needn't.
    not_outside: Option<String>,
}

/// Imports the backup `file` into the library `library` (task id `import:<file>`, its progress on `progress`). The
/// game, or None if cancelled.
#[tauri::command]
pub async fn import_backup(
    state: State<'_>,
    file: String,
    library: String,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<Option<Imported>> {
    let data = answer(state.user_data())?.clone();
    let found = answer(crate::libraries::find(&data, &library))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<Imported>> {
        let archive = std::path::Path::new(&file);
        let (game, dll) = crate::backup::game_of(archive)?;
        let steam = (game.store == crate::games::Store::Steam).then_some(game.app_id);
        let outside = game.mods_outside_stroma == Some(true);
        // (one folder DLL per game folder: a copy still in Stroma would claim it too, and play its own mods)
        if dll || outside {
            if let Some(other) =
                crate::games::all(&data).into_iter().find(|g| steam.is_some() && g.steam_app_id() == steam)
            {
                return Err(Error::refused(
                    "Backup",
                    file.clone(),
                    format!(
                        "{} is still in Stroma (library {}) and plays its mods outside Stroma: remove it from \
                         Stroma first, or move it instead",
                        other.name, other.id.library
                    ),
                ));
            }
        }
        let task = Cancellable::start(format!("import:{file}"));
        let Some(name) = crate::backup::import(archive, &found, &task.1, &mut progress_to(progress))? else {
            return Ok(None);
        };
        let id = crate::games::GameId { library: found.id.clone(), folder: name }.to_string();
        // (the folder DLL put in again for the game as it is on this PC, its mods made ready; the game is imported either way)
        let follow = || -> Result<()> {
            let _to_its_end = crate::games::before_closing();
            let managed = ManagedGame::open(&data, &id)?;
            crate::folder_dll::forget_record(&managed.setup);
            let folder = steam.and_then(|app| {
                crate::games::steam::installed_apps().into_iter().find(|a| a.app_id == app).map(|a| a.folder)
            });
            if let Some(folder) = folder.as_deref().filter(|_| outside) {
                managed.make_index_ready(folder)?;
            }
            crate::folder_dll::follow(&data, &managed, folder.as_deref())?;
            managed.keep_index_current();
            Ok(())
        };
        let done = if dll || outside { follow() } else { Ok(()) };
        if let Err(e) = &done {
            log::warn!("{id}: imported, but its folder DLL isn't in yet: {e}");
        }
        let not_outside = done.err().filter(|_| outside).map(|e| e.to_string());
        Ok(Some(Imported { id, not_outside }))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}
