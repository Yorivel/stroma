//! Restoring a Lite backup (`crate::backup::restore`, #133): looking for the archives of the mods it left out, before it is
//! restored and as often as the user likes after, and making the mods again from those that are there.

use std::path::{Path, PathBuf};

use super::backups::{progress_to, Cancellable};
use serde::Serialize;

use super::downloads::SevenZip;
use super::{answer, Answer, AppState, State};
use crate::backup::restore::{self, Found, Waiting};
use crate::error::{Error, Result};
use crate::games::ManagedGame;
use crate::library::install::Unpacker;
use crate::library::recipe::Recipe;
use crate::nexus::lookup;
use crate::user_data::UserData;

/// A mod whose archive isn't on this PC.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wanted {
    /// The mod (its name now, once it is restored).
    name: String,
    /// The archive's page and file on Nexus Mods, its name and size.
    nexus_id: u64,
    nexus_file_id: u64,
    file: String,
    size: u64,
    /// The page, as a link.
    page: String,
}

/// What restoring takes.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreCheck {
    /// How many mods wait for their archive, and those whose archive is on this PC or in the backup.
    mods: usize,
    here: Vec<String>,
    /// Those Nexus Mods offers.
    download: Vec<Wanted>,
    /// Those nobody has: hidden or removed there.
    missing: Vec<Wanted>,
    /// Those that aren't here while Nexus Mods couldn't be asked, and why it couldn't.
    unknown: Vec<Wanted>,
    unasked: Option<String>,
    /// The files the user gave that are none of those wanted.
    refused: Vec<String>,
}

/// The folders archives are looked for in: every game's downloads, Windows' own, and `more`.
fn folders(data: &UserData, more: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = crate::games::all(data).iter().map(|game| game.downloads_dir(data).0).collect();
    all.extend(crate::desktop::known_folder("%DOWNLOADS%"));
    all.extend(more);
    let mut unique: Vec<PathBuf> = Vec::new();
    for dir in all {
        if !unique.iter().any(|known| crate::libraries::same_dir(known, &dir)) {
            unique.push(dir);
        }
    }
    unique
}

/// The folders the mods `waiting` were installed from.
fn came_from(game: &ManagedGame, waiting: &[Waiting]) -> Vec<PathBuf> {
    let sources = waiting.iter().filter_map(|w| game.setup.mod_info(&w.mod_name).source);
    sources.filter_map(|source| Some(Path::new(&source).parent()?.to_owned())).collect()
}

/// Those of `given` that none of the archives in `found` is.
fn refused(given: &[PathBuf], found: &Found) -> Vec<String> {
    given.iter().filter(|path| !found.values().any(|f| f == *path)).map(|path| path.display().to_string()).collect()
}

/// Finds out what restoring takes: of the backup `file` (task id `restore-look`), or of the mods of `game` that still wait;
/// `library`: where the backup goes; `given`: files the user chose. None: no mod of the backup needs anything.
#[tauri::command]
pub async fn look_for_restore(
    state: State<'_>,
    nexus: super::downloads::NexusState<'_>,
    file: Option<String>,
    library: Option<String>,
    game: Option<String>,
    given: Vec<PathBuf>,
) -> Answer<Option<RestoreCheck>> {
    struct Read {
        check: RestoreCheck,
        left: Vec<(String, Recipe)>,
        domain: Option<String>,
    }
    let data = answer(state.user_data())?.clone();
    let task =
        Cancellable::start(game.as_ref().map_or_else(|| "restore-look".to_owned(), |g| format!("restore-look:{g}")));
    let stop = task.1.clone();
    let read = tauri::async_runtime::spawn_blocking(move || -> Result<Option<Read>> {
        let (domain, wanted, inside, more): (_, Vec<(String, Recipe)>, _, _) = match (file, game) {
            (Some(file), _) => {
                let file = Path::new(&file);
                let wanted = restore::wanted_in(file)?;
                if wanted.is_empty() {
                    return Ok(None);
                }
                let (inside, mut more) = restore::inside(file, &wanted)?;
                // (the downloads kept when the game was removed: the backup goes in beside them)
                if let Some(library) = library {
                    let folder = crate::libraries::find(&data, &library)?.dir.join(crate::backup::game_in(file)?);
                    more.push(crate::library::GameSetup::at(folder).downloads_dir());
                }
                let domain = crate::backup::game_of(file)?.0.nexus_domain().map(str::to_owned);
                (domain, wanted, inside, more)
            }
            (None, Some(game)) => {
                let game = ManagedGame::open(&data, &game)?;
                let waiting = game.setup.waiting()?;
                let more = came_from(&game, &waiting);
                let waiting = waiting.into_iter().map(|w| (w.mod_name.to_string(), w.recipe)).collect();
                (game.nexus_domain().map(str::to_owned), waiting, std::collections::HashSet::new(), more)
            }
            (None, None) => return Err(Error::not_found("backup", "to restore")),
        };
        let archives: Vec<_> = wanted.iter().map(|(_, r)| &r.archive).collect();
        let found = restore::find(&archives, &folders(&data, more), &given, &stop)?;
        let mut check =
            RestoreCheck { mods: wanted.len(), refused: refused(&given, &found), ..RestoreCheck::default() };
        let has = |md5: &str| found.contains_key(md5) || inside.contains(md5);
        let (here, left): (Vec<_>, Vec<_>) = wanted.into_iter().partition(|(_, r)| has(&r.archive.md5));
        check.here = here.into_iter().map(|(name, _)| name).collect();
        Ok(Some(Read { check, left, domain }))
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(Read { mut check, left, domain }) = answer(read)? else { return Ok(None) };
    if left.is_empty() {
        return Ok(Some(check));
    }
    let domain = domain.unwrap_or_default();
    let md5s: Vec<String> = left.iter().map(|(_, r)| r.archive.md5.clone()).collect();
    // (a failed question isn't "gone": it is told apart)
    let hits = lookup::all_by_hashes(nexus.client(), &md5s, &domain).await.unwrap_or_else(|e| {
        log::warn!("restore: {e}");
        check.unasked = Some(e.to_string());
        vec![Vec::new(); left.len()]
    });
    if task.stopped() {
        return answer(Err(Error::Stopped));
    }
    for ((name, recipe), hits) in left.into_iter().zip(hits) {
        let archive = recipe.archive;
        let own = |hit: &&lookup::Found| hit.mod_id == archive.nexus_id && hit.file_id == Some(archive.nexus_file_id);
        let offered = || hits.iter().filter(|hit| hit.offered && hit.file_id.is_some());
        // (the same file can be on another page by now)
        let place = offered().find(own).or_else(|| offered().next());
        let (nexus_id, nexus_file_id) =
            place.and_then(|hit| Some((hit.mod_id, hit.file_id?))).unwrap_or((archive.nexus_id, archive.nexus_file_id));
        let page = format!("https://www.nexusmods.com/{domain}/mods/{nexus_id}");
        let wanted = Wanted { name, nexus_id, nexus_file_id, file: archive.name, size: archive.size, page };
        let list = match place {
            Some(_) => &mut check.download,
            None if check.unasked.is_some() => &mut check.unknown,
            None => &mut check.missing,
        };
        list.push(wanted);
    }
    log::info!(
        "restore: of {} mods {} are here, {} on Nexus Mods, {} missing, {} not known",
        check.mods,
        check.here.len(),
        check.download.len(),
        check.missing.len(),
        check.unknown.len()
    );
    Ok(Some(check))
}

/// "Choose Files...": Windows' file picker for archives.
#[tauri::command]
pub async fn pick_restore_files(window: tauri::WebviewWindow) -> Answer<Vec<PathBuf>> {
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let types = ("Archives", crate::library::install::ARCHIVES);
    tauri::async_runtime::spawn_blocking(move || crate::desktop::pick_files(hwnd, "Choose Files", types, "&Choose"))
        .await
        .map_err(|e| e.to_string())
}

/// What came of [`restore_mods`].
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Restored {
    /// How many mods are whole again now.
    made: usize,
    /// How many still wait.
    left: usize,
    /// Those that couldn't be made, and why.
    failed: Vec<(String, String)>,
    /// The files the user gave that are none of those wanted.
    refused: Vec<String>,
}

/// Makes those of `game`'s waiting mods again whose archives are on this PC or among `given` (task id `restore:<game>`,
/// the archives' bytes on `progress`); `only_given`: a download came, nothing else is looked for. Stopped: the ones made
/// stay, the others go on waiting.
#[tauri::command]
pub async fn restore_mods(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    given: Vec<PathBuf>,
    only_given: bool,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<Restored> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(state.game(&game))?;
    let task = Cancellable::start(format!("restore:{game}"));
    tauri::async_runtime::spawn_blocking(move || -> Answer<Restored> {
        // (every download asks: the game is taken only when there is something to do)
        let state = tauri::Manager::state::<AppState>(&app);
        let _at_work = answer(state.work_on(&managed))?;
        let waiting = answer(managed.setup.waiting())?;
        if waiting.is_empty() {
            return Ok(Restored::default());
        }
        let archives: Vec<_> = waiting.iter().map(|w| &w.recipe.archive).collect();
        let folders = if only_given { Vec::new() } else { folders(&data, came_from(&managed, &waiting)) };
        let found = answer(restore::find(&archives, &folders, &given, &task.1))?;
        let mut result = Restored { left: waiting.len(), refused: refused(&given, &found), ..Restored::default() };
        if found.is_empty() {
            return Ok(result);
        }
        answer(state.hold(&data, &managed))?;
        let mut told = progress_to(progress);
        let mut seven_zip = SevenZip::new(&app, &task);
        let now: Vec<_> = waiting.iter().filter_map(|w| Some((w, found.get(&w.recipe.archive.md5)?))).collect();
        let total = now.iter().map(|(w, _)| w.recipe.archive.size).sum();
        let mut done = 0;
        for (waiting, archive) in now {
            if task.stopped() {
                break;
            }
            told(done, total);
            done += waiting.recipe.archive.size;
            let rar = waiting.recipe.needs_seven_zip() || crate::library::install::needs_seven_zip(archive);
            let seven_zip = rar.then(|| seven_zip.get()).transpose();
            let made = seven_zip.and_then(|seven_zip| {
                let unpacker = Unpacker { seven_zip: seven_zip.as_deref(), stop: Some(&task.1), told: None };
                let turn = || super::mod_list::alone(&managed.id.to_string());
                managed.setup.restore(waiting, archive, unpacker, turn).map_err(|e| e.to_string())
            });
            let why = match made {
                Ok(Some(wrong)) if wrong.is_empty() => {
                    result.made += 1;
                    continue;
                }
                Ok(None) => continue,
                Err(_) if task.stopped() => break,
                Ok(Some(wrong)) => format!("something else is in the place of {}", wrong.join(", ")),
                Err(why) => why,
            };
            log::warn!("restore: {}: {why}", waiting.mod_name);
            result.failed.push((waiting.mod_name.to_string(), why));
        }
        told(total, total);
        result.left = answer(managed.setup.waiting())?.len();
        if result.made > 0 {
            managed.keep_index_current();
        }
        log::info!("restore: {} mods made again, {} wait, {} failed", result.made, result.left, result.failed.len());
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}
