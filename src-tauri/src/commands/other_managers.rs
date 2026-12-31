//! Bringing in a setup of Mod Organizer 2's or Vortex's (`crate::other_managers`).

use super::*;
use crate::other_managers::moving::{self, Moved, State as MoveState};
use crate::other_managers::{self as others, Imported, Manager, Setup, SetupRef, Target};

/// A setup found, as the interface lists it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherSetup {
    at: SetupRef,
    /// "Mod Organizer 2".
    manager: &'static str,
    /// The instance's name.
    name: String,
    /// The game: its name in Steam, else the manager's.
    game: String,
    /// Its Steam app here; none: it isn't installed through Steam, so Stroma can't take it on.
    app_id: Option<u32>,
    mods: usize,
    profiles: usize,
}

/// What an import would do.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPlan {
    profiles: Vec<PlannedProfile>,
    /// The mods to copy, and what they take in bytes.
    mods: usize,
    bytes: u64,
    /// The mods an earlier import brought in.
    already: usize,
    /// The room on the drive they go to; none: not known.
    free: Option<u64>,
    /// The game's folder in its library.
    dir: String,
    /// Why the mods can only be copied; none: they can be moved too.
    only_copy: Option<String>,
    /// What moving them needs meanwhile, and the mod it is for (between two drives).
    move_bytes: u64,
    move_largest: Option<String>,
    /// A move of it isn't over yet.
    is_moving: bool,
    /// Why they can't be tried out; none: they can.
    no_trial: Option<String>,
    /// They are being tried out: what is new there can come along.
    is_trying: bool,
}

/// A setup whose mods were moved into a game, or are being moved.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovedSetup {
    game: String,
    game_name: String,
    at: SetupRef,
    manager: &'static str,
    name: String,
    profiles: Vec<String>,
    /// How many of its mods are over, and of how many.
    over: usize,
    mods: usize,
    state: MoveState,
}

/// What files of Stroma's own would take, in bytes, for a setup that is tried out, and the room there is.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrialNeeds {
    shared: u64,
    free: Option<u64>,
}

/// How a trial ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrialEnd {
    /// The other manager's files are deleted.
    Only,
    /// Stroma gets files of its own.
    Both,
    /// The mods leave Stroma.
    Stop,
}

/// How a setup's mods come in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way {
    Copy,
    /// They leave the other manager.
    Move,
    /// Both have the same files, for a while.
    Try,
}

/// The setup `at` as an import into `game` finds it: with what was moved out of it already.
fn setup_for(game: &ManagedGame, at: &SetupRef) -> Result<Setup> {
    Moved::of(&game.setup, at).map_or_else(|| others::read(at), |moved| moved.setup(&game.setup))
}

fn moved_of(game: &ManagedGame, at: &SetupRef) -> Result<Moved> {
    Moved::of(&game.setup, at).ok_or_else(|| Error::not_found("move from", at.manager.name()))
}

/// The task `kind` on the setups of `game`; refused while another one works on them: they would take each other's files and lists
/// away.
fn only_one(kind: &str, game: &ManagedGame) -> Result<Cancellable> {
    let others = ["import-setup", "move-back", "stop-move", "end-trial"].map(|other| format!("{other}:{}", game.id));
    let why = "mods are being brought in from another mod manager, or moved back: let that finish first";
    Cancellable::alone(format!("{kind}:{}", game.id), &others)
        .ok_or_else(|| Error::refused("Game", game.name.as_str(), why))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedProfile {
    name: String,
    /// How many mods it has on.
    enabled: usize,
    /// It is in use there.
    main: bool,
}

fn shown(setup: Setup, apps: &[SteamApp]) -> OtherSetup {
    let letters = |name: &str| name.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let by_folder =
        |a: &&SteamApp| setup.game_folder.as_ref().is_some_and(|f| crate::libraries::same_dir(f, &a.folder));
    // (its folder says for sure which one; a game moved since still has its name, Steam's or the short one)
    let theirs = letters(&setup.at.game);
    let by_name = |a: &&SteamApp| letters(&a.name) == theirs || letters(&crate::games::name_for(a)) == theirs;
    let app = apps.iter().find(by_folder).or_else(|| apps.iter().find(by_name));
    OtherSetup {
        manager: setup.at.manager.name(),
        name: setup.name,
        game: app.map_or_else(|| setup.at.game.clone(), |a| a.name.clone()),
        app_id: app.map(|a| a.app_id),
        mods: setup.mods.len(),
        profiles: setup.profiles.len(),
        at: setup.at,
    }
}

/// The setups of other mod managers on this PC.
#[tauri::command]
pub async fn other_setups(state: State<'_>) -> Answer<Vec<OtherSetup>> {
    let data = answer(state.user_data())?.clone();
    let apps = state.steam_apps(false);
    tauri::async_runtime::spawn_blocking(move || {
        let mut found = others::find();
        // (one whose mods were moved has none any more, but its profiles)
        for game in crate::games::managed(&data, &apps).unwrap_or_default() {
            let Ok(game) = ManagedGame::open(&data, &game.id) else { continue };
            for moved in Moved::all(&game.setup) {
                let Ok(setup) = moved.setup(&game.setup) else { continue };
                match found.iter_mut().find(|it| it.at == setup.at) {
                    Some(it) => *it = setup,
                    None => found.push(setup),
                }
            }
        }
        found.into_iter().map(|setup| shown(setup, &apps)).collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// "Choose Folder...": the Mod Organizer 2 instance in a folder the user picks (or in its profile's or mods' folder);
/// none when the picker was closed.
#[tauri::command]
pub async fn pick_other_setup(window: tauri::WebviewWindow, state: State<'_>) -> Answer<Option<OtherSetup>> {
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let apps = state.steam_apps(false);
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<OtherSetup>> {
        let start = dirs::home_dir().unwrap_or_default();
        let Some(dir) = crate::desktop::pick_folder(hwnd, "Mod Organizer 2's Folder", &start) else { return Ok(None) };
        let Some(at) = dir.ancestors().take(3).find(|d| d.join(others::mo2::FILE).is_file()) else {
            let reason = "there is no ModOrganizer.ini in it: pick the folder Mod Organizer 2 or its instance is in";
            return Err(Error::refused("Folder", dir.display().to_string(), reason));
        };
        Ok(Some(shown(others::mo2::read(at)?, &apps)))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// What bringing the setup `at` into `game` would do.
#[tauri::command]
pub async fn plan_import(state: State<'_>, game: String, at: SetupRef) -> Answer<ImportPlan> {
    let data = answer(state.user_data())?.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<ImportPlan> {
        let managed = ManagedGame::open(&data, &game)?;
        let setup = setup_for(&managed, &at)?;
        let others::Compared { copy, there } = others::compare(&setup, &managed.setup)?;
        let only_copy = moving::refused(&setup, &managed.setup);
        let state = Moved::of(&managed.setup, &at).map(|moved| moved.note.state);
        let (move_bytes, move_largest) = moving::needs(&setup, &managed.setup, &copy);
        let enabled =
            |p: &others::OtherProfile| p.lines.iter().filter(|l| matches!(l, others::Line::Mod(_, true))).count();
        Ok(ImportPlan {
            mods: copy.len(),
            bytes: copy.iter().map(|(_, size)| size).sum(),
            already: there.len(),
            free: crate::desktop::disk_space(&managed.setup.dir).map(|s| s.free),
            dir: managed.setup.dir.display().to_string(),
            no_trial: moving::not_tried(&setup, &managed.setup, only_copy.as_deref()),
            only_copy,
            move_bytes,
            move_largest,
            is_moving: state == Some(MoveState::Moving),
            is_trying: state == Some(MoveState::Trying),
            profiles: setup
                .profiles
                .iter()
                .map(|p| PlannedProfile {
                    enabled: enabled(p),
                    main: setup.main.as_ref() == Some(&p.name),
                    name: p.name.clone(),
                })
                .collect(),
        })
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// Brings the setup `at` into `game` with the profiles named (task id `import-setup:<game>`, its progress on
/// `progress`). The other manager's files stay as they are, unless its mods are moved; one that was cut short goes on.
#[tauri::command]
pub async fn import_setup(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    at: SetupRef,
    profiles: Vec<String>,
    way: Way,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<Imported> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    answer(state.hold(&data, &managed))?;
    let task = answer(only_one("import-setup", &managed))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Imported> {
        let state: State = tauri::Manager::state(&app);
        let _at_work = state.work_on(&managed)?;
        let apps = state.steam_apps(false);
        let judge = super::mod_list::judge(&apps, &managed);
        let setup = setup_for(&managed, &at)?;
        let (count, from, dir) = (setup.mods.len(), setup.at.manager.name(), setup.at.dir.display());
        log::info!("import: {count} mods of {from} ({dir}), {way:?}");
        let report = Imported::at(&managed.setup);
        // (what it goes on with; the report says no more of it otherwise)
        let before = Imported::read(&report).ok().flatten().filter(|before| {
            let is_open = before.stopped || before.came == others::Came::Trying;
            is_open && before.setup == setup.name && before.manager == from
        });
        let _awake = crate::desktop::Awake::now();
        let mut moving = None;
        if way != Way::Copy {
            let refused = moving::refused(&setup, &managed.setup);
            let refused = if way == Way::Try {
                moving::not_tried(&setup, &managed.setup, refused.as_deref())
            } else {
                refused.or_else(|| moving::busy().map(str::to_owned))
            };
            if let Some(why) = refused {
                return Err(Error::refused("Setup", setup.name, why));
            }
            moving = Some(Moved::begin(&managed.setup, &setup, &profiles, way == Way::Try)?);
        }
        let id = managed.id.to_string();
        let own = judge.plugin.and_then(|p| p.plugin_files());
        let plugin_list = own.map_or_default(|files| crate::profile_folders::real(files.list));
        let target = Target {
            game: &managed.setup,
            judge,
            plugin_list,
            stop: &task.1,
            turn: &|| alone(&id),
            moving: moving.as_ref(),
        };
        let mut done = others::bring_in(&setup, &target, &profiles, &mut progress_to(progress))?;
        log::info!(
            "import: {} mods came in, {} there already, {} failed, {} profiles",
            done.mods.len(),
            done.already,
            done.failed.len(),
            done.profiles.len()
        );
        // (one that was cut short is over too when the rest was copied)
        let open = || Moved::of(&managed.setup, &at).filter(|it| it.note.state == MoveState::Moving);
        if done.stopped {
        } else if let Some(mut moving) = moving {
            if moving.is_trial() {
                moving.is_in()?;
            } else {
                moving.close(&managed.setup)?;
            }
        } else if let Some(mut moving) = open().filter(|_| moving::busy().is_none()) {
            // (with the other manager open, what is left to finish waits)
            done.stay.extend(moving.stop(&managed.setup)?);
        }
        if let Some(moved) = Moved::of(&managed.setup, &at).filter(|moved| moved.over(&managed.setup) > 0) {
            done.came = if moved.is_trial() { others::Came::Trying } else { others::Came::Moved };
        }
        if let Some(before) = before {
            done.go_on_from(before);
        }
        managed.keep_index_current(); // (the default profile's may be one of them)
        done.deployed = judge.game.is_some_and(others::vortex::is_deployed);
        done.when = crate::clock::now();
        if let Err(e) = done.write(&report) {
            log::warn!("the import's report isn't kept: {e}");
        }
        Ok(done)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// What the game's last import brought (its report); none: there was none, or its file was deleted.
#[tauri::command]
pub async fn import_report(state: State<'_>, game: String) -> Answer<Option<Imported>> {
    let data = answer(state.user_data())?;
    let managed = answer(ManagedGame::open(data, &game))?;
    answer(Imported::read(&Imported::at(&managed.setup)))
}

fn moved_setup(game: &ManagedGame, moved: &Moved) -> MovedSetup {
    let note = &moved.note;
    MovedSetup {
        game: game.id.to_string(),
        game_name: game.name.to_string(),
        manager: note.at.manager.name(),
        at: note.at.clone(),
        name: note.setup.clone(),
        profiles: note.profiles.clone(),
        over: moved.over(&game.setup),
        mods: note.mods,
        state: note.state,
    }
}

/// The setups whose mods were moved into `game`; none given: those of all games whose move isn't over, or whose way back or
/// trial isn't.
#[tauri::command]
pub async fn moved_setups(state: State<'_>, game: Option<String>) -> Answer<Vec<MovedSetup>> {
    let data = answer(state.user_data())?.clone();
    let apps = state.steam_apps(false);
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<MovedSetup>> {
        if let Some(game) = game {
            let game = ManagedGame::open(&data, &game)?;
            return Ok(Moved::all(&game.setup).iter().map(|moved| moved_setup(&game, moved)).collect());
        }
        let mut all = Vec::new();
        for game in crate::games::managed(&data, &apps)? {
            let Ok(game) = ManagedGame::open(&data, &game.id) else { continue };
            let open = Moved::all(&game.setup).into_iter().filter(|moved| moved.note.state != MoveState::Done);
            all.extend(open.map(|moved| moved_setup(&game, &moved)));
        }
        Ok(all)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// Ends a move that was cut short: the mod that was in work is finished, and what is over stays in Stroma. What isn't gone
/// from where it was, and why.
#[tauri::command]
pub async fn stop_move(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    at: SetupRef,
) -> Answer<Vec<(String, String)>> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    answer(state.hold(&data, &managed))?;
    let task = answer(only_one("stop-move", &managed))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<(String, String)>> {
        let state: State = tauri::Manager::state(&app);
        let (_at_work, _task) = (state.work_on(&managed)?, task);
        let id = managed.id.to_string();
        let _turn = alone(&id);
        let mut moved = moved_of(&managed, &at)?;
        let stays = moved.stop(&managed.setup)?;
        log::info!(
            "import: the move from {} ended with {} of {} mods",
            moved.note.setup,
            moved.over(&managed.setup),
            moved.note.mods
        );
        for (name, why) in &stays {
            log::warn!("import: {name}: {why}");
        }
        Ok(stays)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// Puts the mods of the setup `at` back to where they were (task id `move-back:<game>`; `progress`: bytes done and in all).
#[tauri::command]
pub async fn move_back(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    at: SetupRef,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<moving::Back> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    answer(state.hold(&data, &managed))?;
    let task = answer(only_one("move-back", &managed))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<moving::Back> {
        let state: State = tauri::Manager::state(&app);
        let _at_work = state.work_on(&managed)?;
        let (id, name) = (managed.id.to_string(), managed.name.as_str());
        let _turn = alone(&id);
        let busy = crate::running::busy(&id, name).or_else(|| moving::busy().map(str::to_owned));
        if let Some(busy) = busy {
            return Err(Error::refused("Game", name, busy));
        }
        crate::games::index_is_current();
        let mut moved = moved_of(&managed, &at)?;
        let name = moved.note.setup.clone();
        let _awake = crate::desktop::Awake::now();
        let done = moved.back(&managed.setup, &task.1, &mut progress_to(progress))?;
        log::info!("import: {} mods are back in {}, {} aren't", done.mods.len(), Manager::Mo2.name(), done.left.len());
        for (name, why) in &done.left {
            log::warn!("import: {name} isn't moved back: {why}");
        }
        let at = Imported::at(&managed.setup);
        // (the report may be that of another setup, brought in since)
        let report = Imported::read(&at).ok().flatten().filter(|r| r.setup == name && r.manager == Manager::Mo2.name());
        if let (Some(mut report), true, false) = (report, done.left.is_empty(), done.stopped) {
            report.came = others::Came::MovedBack;
            if let Err(e) = report.write(&at) {
                log::warn!("the import's report doesn't say that its mods are back: {e}");
            }
        }
        managed.keep_index_current();
        Ok(done)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// What [`TrialEnd::Both`] would take for the setup `at`.
#[tauri::command]
pub async fn trial_needs(state: State<'_>, game: String, at: SetupRef) -> Answer<TrialNeeds> {
    let data = answer(state.user_data())?.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<TrialNeeds> {
        let managed = ManagedGame::open(&data, &game)?;
        let shared = moved_of(&managed, &at)?.shared(&managed.setup)?;
        Ok(TrialNeeds { shared, free: crate::desktop::disk_space(&managed.setup.dir).map(|s| s.free) })
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// Ends the trial of the setup `at` (task id `end-trial:<game>`; `progress`: mods, or bytes for [`TrialEnd::Both`]).
#[tauri::command]
pub async fn end_trial(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    at: SetupRef,
    how: TrialEnd,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<moving::Ended> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    answer(state.hold(&data, &managed))?;
    let task = answer(only_one("end-trial", &managed))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<moving::Ended> {
        let state: State = tauri::Manager::state(&app);
        let _at_work = state.work_on(&managed)?;
        let (id, name) = (managed.id.to_string(), managed.name.as_str());
        let _turn = alone(&id);
        if let Some(busy) = crate::running::busy(&id, name) {
            return Err(Error::refused("Game", name, busy));
        }
        crate::games::index_is_current();
        let moved = moved_of(&managed, &at)?;
        if !moved.is_trial() {
            return Err(Error::refused("Setup", moved.note.setup, "its mods aren't being tried out any more"));
        }
        let setup = moved.note.setup.clone();
        let _awake = crate::desktop::Awake::now();
        let mut told = progress_to(progress);
        let done = match how {
            TrialEnd::Only => moved.keep_only(&managed.setup, &task.1, &mut told)?,
            TrialEnd::Both => moved.part(&managed.setup, &task.1, &mut told)?,
            TrialEnd::Stop => moved.take_out(&managed.setup, &task.1, &mut told)?,
        };
        log::info!(
            "import: the trial of {setup}, {how:?}: {} mods out, {} named{}",
            done.mods.len(),
            done.left.len(),
            if done.open { ", not over" } else { "" }
        );
        for (name, why) in &done.left {
            log::warn!("import: {name}: {why}");
        }
        let moved_at = at;
        let at = Imported::at(&managed.setup);
        let report =
            Imported::read(&at).ok().flatten().filter(|r| r.setup == setup && r.manager == Manager::Mo2.name());
        if let (Some(mut report), false) = (report, done.open) {
            // (an earlier try may have moved some already)
            let is_moved = Moved::of(&managed.setup, &moved_at).is_some_and(|moved| moved.over(&managed.setup) > 0);
            report.came = match how {
                TrialEnd::Stop => others::Came::TakenOut,
                _ if is_moved => others::Came::Moved,
                _ => others::Came::Copied,
            };
            match how {
                TrialEnd::Only => report.stay.clone_from(&done.left),
                TrialEnd::Both => {
                    let why = "Stroma has files of its own of it";
                    report.stay = done.both.iter().map(|name| (name.clone(), why.to_owned())).collect();
                }
                TrialEnd::Stop => {}
            }
            if let Err(e) = report.write(&at) {
                log::warn!("the import's report doesn't say how the trial ended: {e}");
            }
        }
        managed.keep_index_current();
        Ok(done)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// Takes Vortex's mods out of the game's folder (`other_managers/vortex_out.rs`), so that the game doesn't get them twice. The
/// report of the import says no more then that they are there. `progress`: files done and in all.
#[tauri::command]
pub async fn take_out_vortex(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    progress: tauri::ipc::Channel<(u64, u64)>,
) -> Answer<others::vortex_out::Out> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    answer(managed.may_clean_folder())?;
    let steam_app = answer(super::game_check::installed(&state, &managed, true))?;
    let folder = steam_app.folder.clone();
    answer(state.hold(&data, &managed))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<others::vortex_out::Out> {
        let state: State = tauri::Manager::state(&app);
        let _at_work = state.work_on(&managed)?;
        let (id, name) = (managed.id.to_string(), managed.name.as_str());
        let _turn = alone(&id);
        if let Some(busy) = crate::running::busy(&id, name) {
            return Err(Error::refused("Game", name, busy));
        }
        if managed.steam_app_id().is_some_and(crate::running::steam_runs) {
            return Err(Error::refused("Game", name, "it is running"));
        }
        if crate::desktop::exe_runs(std::path::Path::new("Vortex.exe")) {
            return Err(Error::refused("Game", name, "Vortex is open, and works on the same files: close it first"));
        }
        let lists = others::vortex_out::lists(&folder)?;
        let found = super::launch::found_folder(&managed.setup.dir);
        // (without Steam's record of the game nobody can tell its own files: all goes by Vortex's lists then)
        let steams = steam::steam_folder().and_then(|steam| crate::games::vanilla::expected(&steam, &steam_app).ok());
        let dll = managed.plugin().and_then(stroma_game_api::GamePlugin::folder_dll);
        let stromas = dll.map_or_default(|dll| crate::folder_dll::game_paths(&folder, dll));
        let is_own = |path: &str| {
            let steams = steams.as_ref().and_then(|files| files.get(&crate::files::name_key(path)));
            stromas.iter().any(|own| crate::files::same_name(own, path))
                || steams.is_some_and(|file| file.is_at(&crate::files::literal(&folder.join(path))))
        };
        let out = others::vortex_out::take_out(&folder, lists, &found, &is_own, &mut progress_to(progress))?;
        log::info!(
            "Vortex's mods, {name}: {} files out, {} of them to Found Files, {} of the game's own back, {} failed",
            out.files,
            out.found.len(),
            out.back.len(),
            out.failed.len()
        );
        let at = Imported::at(&managed.setup);
        let report = Imported::read(&at).and_then(|report| {
            let Some(mut report) = report.filter(|report| report.deployed) else { return Ok(()) };
            report.deployed = others::vortex::is_deployed(&folder);
            report.write(&at)
        });
        if let Err(e) = report {
            log::warn!("the import's report still says that Vortex's mods are in the game's folder: {e}");
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}
