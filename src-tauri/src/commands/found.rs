//! Found Files (library/found.rs): the Explorer's pane.

use std::collections::HashSet;

use super::*;
use crate::files::{name_key, same_name};
use crate::library::found::FoundFolder;

/// The game's Found Files, by clean-up, the newest first.
#[tauri::command]
pub async fn found_files(state: State<'_>, game: String) -> Answer<Vec<FoundFolder>> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let app = game_check::installed(&state, &managed, false).ok();
    tauri::async_runtime::spawn_blocking(move || managed.setup.found_files(&steams(app.as_ref())))
        .await
        .map_err(|e| e.to_string())
        .and_then(answer)
}

/// The files Steam installed, by [`name_key`]; none when it has no record of them here.
fn steams(app: Option<&SteamApp>) -> HashSet<String> {
    let files = app.zip(steam::steam_folder()).map(|(app, steam)| crate::games::vanilla::expected(&steam, app));
    match files {
        Some(Ok(files)) => files.into_keys().collect(),
        _ => HashSet::new(),
    }
}

/// What Put Back did.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PutBackDone {
    #[serde(flatten)]
    done: crate::library::found::PutBack,
    /// Those the user left in Found Files when asked.
    skipped: usize,
}

/// Puts files of the clean-up `folder` (`paths`; none: all) back into the game's folder. Asks first about those that
/// would replace a file there, and about the game's own, which may be of an older version. None: cancelled.
#[tauri::command]
pub async fn put_back_found(
    window: tauri::WebviewWindow,
    state: State<'_>,
    game: String,
    folder: String,
    paths: Vec<String>,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<Option<PutBackDone>> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    let steam_app = answer(game_check::installed(&state, &managed, true))?;
    answer(state.hold(&data, &managed))?;
    let user = Asker::of(&window);
    let app = tauri::Manager::app_handle(&window).clone();
    let done = tauri::async_runtime::spawn_blocking(move || -> Result<Option<PutBackDone>> {
        let state: State = tauri::Manager::state(&app);
        let _at_work = state.work_on(&managed)?;
        let (name, setup, into) = (managed.name.as_str(), &managed.setup, &steam_app.folder);
        let mut paths = setup.found_in(&folder, &paths)?;
        let from = setup.found(&folder)?;
        let own = steams(Some(&steam_app));
        let is_own = |p: &String| own.contains(&name_key(p));
        let replaces = |p: &String| {
            let there = crate::files::literal(&into.join(p));
            there.exists() && !crate::files::same_file(&from.join(p), &there)
        };
        let asked: Vec<String> = paths.iter().filter(|p| is_own(p) || replaces(p)).cloned().collect();
        let mut skipped = 0;
        if !asked.is_empty() {
            match may_replace(&user, name, &asked, asked.iter().filter(|p| is_own(p)).count()) {
                Some(true) => {}
                Some(false) => {
                    skipped = asked.len();
                    paths.retain(|p| !asked.contains(p));
                }
                None => return Ok(None),
            }
        }
        let id = managed.id.to_string();
        let _turn = alone(&id);
        if let Some(busy) = crate::running::busy(&id, name) {
            return Err(Error::Refused { what: "Game", name: name.to_owned(), reason: busy });
        }
        let dll = managed.plugin().and_then(stroma_game_api::GamePlugin::folder_dll);
        let stromas = dll.map_or_else(Vec::new, |dll| crate::folder_dll::game_paths(into, dll));
        let done = setup.put_back(&folder, &paths, into, &stromas, &mut backups::progress_to(progress))?;
        log::info!("Found Files, {name}: {} put back, {} failed", done.files.len(), done.failed.len());
        // (the files are back all the same: the next launch then says they are new)
        if let Err(e) = note_put_back(&data, &steam_app, &done.files, &is_own) {
            log::warn!("Found Files, {name}: what was put back couldn't be noted: {e}");
        }
        managed.keep_index_current(); // (Game Output may have fewer files)
        Ok(Some(PutBackDone { done, skipped }))
    })
    .await
    .map_err(|e| e.to_string())?;
    answer(done)
}

/// Asks about the files `asked`, of which `own` are the game's own: replace them (true), or leave those (false); None:
/// Cancel.
fn may_replace(user: &Asker, name: &str, asked: &[String], own: usize) -> Option<bool> {
    let count = if asked.len() == 1 { "1 file".to_owned() } else { format!("{} files", asked.len()) };
    let message = format!("Replace {count} in {name}'s folder?");
    let old = if own > 0 {
        "\n\nChanged files of the game itself may be of an older version, and the game may not start with them. Steam can \
         restore its own with Check Game Files."
    } else {
        ""
    };
    let detail =
        format!("{}{old}\n\nWhat is there now goes to the Recycle Bin.{}", launch::first_named(asked), user.past_bin());
    let buttons = ["&Replace", "&Skip These Files"];
    user.ask(DialogKind::Warning, &message, &detail, &buttons, Some(1)).map(|b| b == 0)
}

/// Notes the files put back as what the user plays with, so the next launch doesn't ask about them.
fn note_put_back(
    data: &UserData,
    steam_app: &SteamApp,
    files: &[String],
    is_own: &dyn Fn(&String) -> bool,
) -> Result<()> {
    use crate::games::vanilla::{Kind, Verified};
    let record = data.verified_file(steam_app.app_id);
    let mut verified = Verified::read_or_default(&record).of_build(steam_app.build_id.as_ref());
    let kind = |p: &String| if is_own(p) { Kind::Changed } else { Kind::Extra };
    verified.accepted.extend(files.iter().map(|p| (name_key(p), kind(p))));
    verified.write(&record)
}

/// Deletes files of the clean-up `folder` (`paths`; none: all of it), to the Recycle Bin. The interface asks first.
#[tauri::command(async)]
pub fn delete_found(state: State, game: String, folder: String, paths: Vec<String>) -> Answer<()> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let _turn = alone(&managed.id.to_string());
    answer(managed.setup.delete_found(&folder, &paths))
}

/// A file of the clean-up `folder`; no path: the folder itself.
#[derive(Debug, serde::Deserialize)]
pub struct FoundFile {
    folder: String,
    path: Option<String>,
}

/// Shows files of clean-ups in Explorer, selected.
#[tauri::command]
pub async fn reveal_found(state: State<'_>, game: String, files: Vec<FoundFile>) -> Answer<()> {
    let files = answer(state.user_data().and_then(|data| {
        let setup = ManagedGame::open(data, &game)?.setup;
        files.iter().map(|f| setup.found_file(&f.folder, f.path.as_deref())).collect::<Result<_>>()
    }))?;
    launch::reveal_all(files).await
}

// --- The backups made (user_data/backups.rs), for the Storage page

/// A backup made on this PC, as the Storage page lists it.
#[derive(Debug, Serialize)]
pub struct BackupView {
    #[serde(flatten)]
    made: crate::user_data::backups::Backup,
    /// Its size in bytes; none: it isn't there any more.
    size: Option<u64>,
}

/// The backups made on this PC, the newest first.
#[tauri::command]
pub async fn backups_made(state: State<'_>) -> Answer<Vec<BackupView>> {
    use crate::files::Document;
    let path = answer(state.user_data())?.backups_file();
    tauri::async_runtime::spawn_blocking(move || {
        let list = crate::user_data::backups::Backups::read_or_default(&path).backup;
        let size = |file: &str| std::fs::metadata(file).ok().filter(std::fs::Metadata::is_file).map(|m| m.len());
        list.into_iter().map(|made| BackupView { size: size(&made.file), made }).collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Remove from List: the file stays where it is.
#[tauri::command(async)]
pub fn forget_backup(state: State, file: String) -> Answer<()> {
    answer(state.user_data().and_then(|data| crate::user_data::backups::Backups::forget(&data.backups_file(), &file)))
}

/// Shows backups of the list in Explorer, selected.
#[tauri::command]
pub async fn reveal_backups(state: State<'_>, files: Vec<String>) -> Answer<()> {
    use crate::files::Document;
    let list = crate::user_data::backups::Backups::read_or_default(&answer(state.user_data())?.backups_file());
    let known = |file: &String| {
        let found = list.backup.iter().find(|b| same_name(&b.file, file));
        found.map(|b| b.file.clone().into()).ok_or_else(|| Error::not_found("backup", file.as_str()))
    };
    let known = answer(files.iter().map(known).collect::<Result<_>>())?;
    launch::reveal_all(known).await
}

/// The game a backup holds (its folder name), read from the file: Import from the list.
#[tauri::command(async)]
pub fn game_in_backup(file: String) -> Answer<String> {
    answer(crate::backup::game_in(std::path::Path::new(&file)).map(String::from))
}
