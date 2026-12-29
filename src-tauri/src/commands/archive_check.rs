//! Comparing the mods an import brought with the archives they came from (`crate::library::archive_check`, #121).

use std::time::{Duration, Instant};

use super::backups::{progress_to, Cancellable};
use super::downloads::seven_zip_for;
use super::*;
use crate::library::archive_check::{Checks, Found as Compared, Options};
use crate::library::install::Unpacker;
use crate::library::GameSetup;

/// How often the results so far are written while it runs: a crash loses no more than that.
const WRITTEN_EVERY: Duration = Duration::from_secs(10);

/// What is known of a game's imported mods against their archives, by the names they have now.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveCheck {
    /// How many are as their archive makes them.
    same: usize,
    /// Those whose installer's answers couldn't be told from their files.
    options: Vec<String>,
    /// Those with files that aren't their archive's.
    differs: Vec<Differing>,
    /// How many have no archive on this PC.
    no_archive: usize,
    /// How many weren't compared yet.
    left: usize,
    /// Those that couldn't be compared just now, and why (tried again the next time).
    failed: Vec<(String, String)>,
    /// It was stopped just now.
    stopped: bool,
}

/// A mod with files that aren't its archive's.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Differing {
    name: String,
    changed: Vec<String>,
    added: Vec<String>,
    missing: Vec<String>,
}

/// The imported mods of `game`, with what is known of each.
fn imported(game: &GameSetup) -> Result<Vec<(FolderName, ModInfo)>> {
    let known = game.mod_names()?.into_iter().map(|name| (game.mod_info(&name), name));
    Ok(known.filter(|(info, _)| info.imported_from.is_some()).map(|(info, name)| (name, info)).collect())
}

fn archive_of(info: &ModInfo) -> Option<&std::path::Path> {
    info.source.as_deref().map(std::path::Path::new).filter(|a| a.is_file())
}

fn shown(game: &GameSetup, checks: &Checks) -> Result<ArchiveCheck> {
    let mut all = ArchiveCheck::default();
    for (name, info) in imported(game)? {
        let Some(check) = checks.of(&info) else {
            if checks.settled(&info) {
                all.same += 1;
            } else if archive_of(&info).is_some() {
                all.left += 1;
            } else {
                all.no_archive += 1;
            }
            continue;
        };
        let Compared { edited, missing, options } = &check.found;
        if check.found.is_clean() {
            all.same += 1;
        } else if *options == Some(Options::Unknown) {
            all.options.push(name.to_string());
        } else {
            let (added, changed): (Vec<_>, Vec<_>) = edited.iter().partition(|e| e.is_new());
            let files = |of: Vec<&crate::library::mod_info::Edited>| of.iter().map(|e| e.file.clone()).collect();
            all.differs.push(Differing {
                name: name.to_string(),
                changed: files(changed),
                added: files(added),
                missing: missing.clone(),
            });
        }
    }
    Ok(all)
}

/// How the imported mods of `game` compare with their archives, as far as they were compared.
#[tauri::command(async)]
pub fn archive_check(state: State, game: String) -> Answer<ArchiveCheck> {
    let game = answer(state.game(&game))?;
    answer(Checks::read(&Checks::at(&game.setup)).and_then(|checks| shown(&game.setup, &checks.unwrap_or_default())))
}

/// Compares those of the imported mods of `game` that weren't yet (task id `compare:<game>`, the archives' bytes on
/// `progress`). An installer's answers are written into the mod where only one set fits; nothing else changes.
#[tauri::command]
pub async fn compare_archives(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<ArchiveCheck> {
    let managed = answer(state.game(&game))?;
    let task = Cancellable::start(format!("compare:{game}"));
    tauri::async_runtime::spawn_blocking(move || -> Result<ArchiveCheck> {
        let state: State = tauri::Manager::state(&app);
        let _at_work = state.work_on(&managed)?;
        let apps = state.steam_apps(false);
        compare_all(&app, &managed, &apps, &task, &mut progress_to(progress))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

fn compare_all(
    app: &tauri::AppHandle,
    game: &ManagedGame,
    apps: &[SteamApp],
    task: &Cancellable,
    told: &mut dyn FnMut(u64, u64),
) -> Result<ArchiveCheck> {
    let at = Checks::at(&game.setup);
    let mut checks = Checks::read(&at)?.unwrap_or_default();
    let all = imported(&game.setup)?;
    // (the mods that are gone since have no use for theirs)
    checks.mods.retain(|c| all.iter().any(|(_, info)| info.imported_from.as_ref() == Some(&c.from)));
    let size = |info: &ModInfo| archive_of(info).and_then(|a| a.metadata().ok()).map(|m| m.len());
    let todo: Vec<_> = all
        .into_iter()
        .filter(|(_, info)| !checks.settled(info))
        .filter_map(|(name, info)| size(&info).map(|size| (name, info, size)))
        .collect();
    let total: u64 = todo.iter().map(|(.., size)| size).sum();
    log::info!("compare: {} mods of {} with their archives", todo.len(), game.id);

    let judge = super::mod_list::judge(apps, game);
    let order = game.load_order().map_or_else(|_| LoadOrder::default(), |(order, _)| order);
    let mods = game.setup.mods_dir();
    // (that it can't be had is found out once, not once for each archive)
    let mut no_seven_zip: Option<String> = None;
    let mut unpacker = |archive: &std::path::Path| match &no_seven_zip {
        Some(why) if crate::library::install::needs_seven_zip(archive) => Err(why.clone()),
        Some(_) => Ok(None),
        None => {
            tauri::async_runtime::block_on(seven_zip_for(app, [archive].into_iter(), Some(task))).inspect_err(|e| {
                no_seven_zip = Some(e.clone());
            })
        }
    };

    let (mut done, mut written, mut failed) = (0, Instant::now(), Vec::new());
    for (name, info, size) in todo {
        told(done, total);
        let Some(archive) = archive_of(&info) else { continue };
        let compared = unpacker(archive).map_err(|why| (why, false)).and_then(|seven_zip| {
            let unpacker = Unpacker { seven_zip: seven_zip.as_deref(), stop: Some(&task.1), told: None };
            let files = fomod::file_state(judge, &order, &mods);
            let found = game.setup.compare_with_archive(&name, judge, unpacker, files);
            found.map_err(|e| (e.to_string(), matches!(e, Error::Stopped)))
        });
        done += size;
        if task.stopped() {
            break;
        }
        match compared {
            Ok(Some(found)) => note(game, &name, &info, found, &mut checks)?,
            Ok(None) | Err((_, true)) => {}
            Err((why, false)) => {
                log::warn!("compare: {name}: {why}");
                failed.push((name.to_string(), why));
            }
        }
        if written.elapsed() > WRITTEN_EVERY {
            checks.write(&at)?;
            written = Instant::now();
        }
    }
    told(done.min(total), total);
    checks.write(&at)?;
    let mut result = shown(&game.setup, &checks)?;
    result.left = result.left.saturating_sub(failed.len());
    (result.failed, result.stopped) = (failed, task.stopped());
    log::info!(
        "compare: {} the same, {} differ, {} with options not known, {} failed, {} left, {} without an archive",
        result.same,
        result.differs.len(),
        result.options.len(),
        result.failed.len(),
        result.left,
        result.no_archive
    );
    Ok(result)
}

/// Notes what was `found` of a mod, and its installer's answers in the mod itself: they say how it was installed, and
/// change none of its files. Nothing when the mod was changed for another meanwhile.
fn note(game: &ManagedGame, name: &FolderName, info: &ModInfo, mut found: Compared, checks: &mut Checks) -> Result<()> {
    let _turn = super::mod_list::alone(&game.id.to_string());
    let now = game.setup.mod_info(name);
    if now.imported_from != info.imported_from || now.installed != info.installed {
        return Ok(());
    }
    if let Some(Options::Fit(_)) = &found.options {
        let answers = Compared { options: found.options.take(), ..Compared::default() };
        game.setup.keep_found(name, &answers)?;
    }
    checks.note(info, found);
    Ok(())
}

/// Takes the files of the mods `names` that aren't their archives' for the user's own edits, which updates then keep.
#[tauri::command(async)]
pub fn keep_differences(state: State, game: String, names: Vec<String>) -> Answer<ArchiveCheck> {
    let game = answer(state.game(&game))?;
    answer((|| {
        let _turn = super::mod_list::alone(&game.id.to_string());
        let at = Checks::at(&game.setup);
        let mut checks = Checks::read(&at)?.unwrap_or_default();
        for name in names {
            let name = game.setup.existing_mod(&name)?;
            let info = game.setup.mod_info(&name);
            let Some(found) = checks.of(&info).map(|c| c.found.clone()) else { continue };
            game.setup.keep_found(&name, &found)?;
            log::info!(
                "{name}: {} edited and {} missing files kept as the user's",
                found.edited.len(),
                found.missing.len()
            );
            checks.note(&info, Compared::default());
        }
        checks.write(&at)?;
        shown(&game.setup, &checks)
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::mod_info::{Edited, FILE};

    #[test]
    fn each_imported_mod_is_told_once() {
        let tmp = tempfile::tempdir().unwrap();
        let game = GameSetup::at(tmp.path().join("Game"));
        game.create_folders().unwrap();
        let archive = tmp.path().join("A.zip");
        std::fs::write(&archive, "").unwrap();
        let mut checks = Checks::default();
        let mut add = |name: &str, archived: bool, imported: bool, found: Option<Compared>| {
            let info = ModInfo {
                imported_from: imported.then(|| format!(r"C:\MO2\mods\{name}")),
                source: archived.then(|| archive.display().to_string()),
                ..ModInfo::default()
            };
            std::fs::create_dir_all(game.mods_dir().join(name)).unwrap();
            info.write(&game.mods_dir().join(name).join(FILE)).unwrap();
            if let Some(found) = found {
                checks.note(&info, found);
            }
        };
        let edited = |file: &str, original: &str| Edited { file: file.into(), original: original.into() };
        add("Own", true, false, None);
        add("Same", true, true, Some(Compared::default()));
        add("Asks", true, true, Some(Compared { options: Some(Options::Unknown), ..Compared::default() }));
        let (edited, missing) = (vec![edited("a.txt", "x"), edited("b.txt", "")], vec!["c.txt".to_owned()]);
        add("Mine", true, true, Some(Compared { edited, missing, options: None }));
        add("Later", true, true, None);
        add("Lost", false, true, None);
        let all = shown(&game, &checks).unwrap();
        assert_eq!((all.same, all.no_archive, all.left, all.options), (1, 1, 1, vec!["Asks".to_owned()]));
        let [mine] = &all.differs[..] else { panic!("{:?}", all.differs) };
        assert_eq!(
            (&*mine.changed, &*mine.added, &*mine.missing),
            (&["a.txt".to_owned()][..], &["b.txt".to_owned()][..], &["c.txt".to_owned()][..])
        );
    }
}
