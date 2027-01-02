//! Launching a game (M3, session.rs).

use std::path::{Path, PathBuf};

use super::*;
use crate::folder_dll::ModsLoader;
use crate::games::fits::{self, Misfits};
use crate::library::fault_search;
use crate::session::Mods;
use crate::steps::Steps;

/// What a launch answers.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Launch {
    /// Steam was asked to start it; `games-running` says when it runs, `game-ended` when it has ended.
    Started {
        /// What of its mods couldn't be used (the log has them too).
        notes: Vec<String>,
        /// What else there is to know about them, each told once.
        told: Vec<String>,
        /// Where they newly contradict each other.
        clashes: Option<crate::clash_news::News>,
        /// What isn't as Steam installed it in the game's folder.
        folder: Folder,
    },
    /// The vanilla check was cancelled, so it wasn't started.
    Cancelled,
    /// The game was updated since its mods were last played, so it wasn't started: the user is asked first.
    Updated {
        /// The update.
        update: crate::games::version::Updated,
        /// What of its mods doesn't work with the new version, when that can be told.
        unfit: Option<Misfits>,
    },
    /// Some of its mods don't work with the installed version, so it wasn't started: the user is asked first, once for
    /// each (`fits::accept`).
    Unfit {
        /// Those.
        unfit: Misfits,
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

/// Notes that `name` starts unchecked, as Steam has no record of its files (`why`); whether that is new for this build, so the
/// user is told.
fn unchecked(data: &UserData, name: &str, steam_app: &SteamApp, why: &Error) -> Result<bool> {
    use crate::games::vanilla::Verified;
    log::warn!("{name}: started without checking its folder: {why}");
    let record = data.verified_file(steam_app.app_id);
    let mut verified = Verified::read_or_default(&record).of_build(steam_app.build_id.as_ref());
    let build = steam_app.build_id.clone().unwrap_or_default();
    let is_new = verified.unrecorded.replace(build.clone()) != Some(build);
    if is_new {
        verified.write(&record)?;
    }
    Ok(is_new)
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
            let unchecked = unchecked(data, name, steam_app, &e)?;
            return Ok(Ok(Folder { unchecked, ..Folder::default() }));
        }
        Err(e) => return Err(e),
    };
    if let Some(path) = super::game_check::in_the_way(managed, steam_app, &mut report)? {
        if !anyway {
            return Ok(Err(Launch::NotVanilla { report, in_the_way: Some(path.to_owned()) }));
        }
        let into = found_folder(&managed.setup.dir);
        if let Some((_, why)) = vanilla::take_out(&steam_app.folder, &[path.to_owned()], Some(&into)).failed.pop() {
            return Err(Error::Refused { what: "File", name: path.to_owned(), reason: why });
        }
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

/// What the user has said to a launch's questions: go on all the same.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[allow(clippy::struct_excessive_bools)] // (each is an answer of its own)
pub struct Said {
    /// Though the game was updated.
    updated: bool,
    /// Though its folder isn't as Steam installed it.
    anyway: bool,
    /// Though not all of its mods work with its version.
    unfit: bool,
    /// It is the next start of the search for the faulty mod (`library::fault_search`).
    #[serde(default)]
    search: bool,
}

/// The question about the game's update since its mods were last played, with what of them doesn't work with the new
/// version (both in one).
fn check_update(
    managed: &ManagedGame,
    order: &LoadOrder,
    steam_app: &SteamApp,
    plugin: &dyn stroma_game_api::GamePlugin,
    said: Said,
) -> Result<Option<Launch>> {
    if said.updated {
        return Ok(None);
    }
    let Some(update) = crate::games::version::updated(&managed.setup, order, steam_app, plugin)? else {
        return Ok(None);
    };
    log::info!("{}: updated since its mods were last played: {} -> {}", managed.name, update.from, update.to);
    let unfit = fits::find(managed, order, &steam_app.folder, plugin)?;
    Ok(Some(Launch::Updated { update, unfit }))
}

/// The load order and the profile's folder that the game starts with: the profile's own, or what the search for the faulty
/// mod plays next.
fn what_plays(
    setup: &crate::library::GameSetup,
    plugin: &dyn stroma_game_api::GamePlugin,
    profile: std::path::PathBuf,
    order: LoadOrder,
    said: Said,
) -> Result<(LoadOrder, std::path::PathBuf)> {
    if said.search {
        fault_search::for_launch(setup, plugin, &profile, order)
    } else {
        Ok((order, profile))
    }
}

/// What is done for the saves as the game starts with `order`: those that these mods would take something from are copied
/// (`save_copies`; not in the search for the faulty mod, which plays with copies), and the mods are noted for the ones it
/// makes. What is said when the copying fails: the game starts all the same.
fn before_it_saves(
    setup: &crate::library::GameSetup,
    plugin: &dyn stroma_game_api::GamePlugin,
    profile: &std::path::Path,
    order: &LoadOrder,
    said: Said,
) -> Vec<String> {
    use crate::library::{save_copies, save_notes};
    let copied = if said.search { Ok(0) } else { save_copies::before(setup, plugin, Some(profile), order) };
    save_notes::begin(setup, Some(order), crate::clock::now());
    let failed = copied.err().map(|e| {
        log::warn!("{}: the saves made with other mods aren't copied: {e}", setup.dir.display());
        format!("Your saves made with other mods couldn't be copied before this start: {e}")
    });
    failed.into_iter().collect()
}

/// Whether the game may start with the mods of `order` that don't work with its version (`fits.rs`). Err: what the launch
/// answers instead. Ok: the mods as they were read for it.
fn check_mods(
    managed: &ManagedGame,
    order: &LoadOrder,
    folder: &std::path::Path,
    plugin: &dyn stroma_game_api::GamePlugin,
    said: Said,
) -> Result<std::result::Result<Mods, Launch>> {
    let mods = crate::session::read(&managed.setup, order, folder, Some(plugin))?;
    let Some(unfit) = fits::find_in(managed, order, &mods, folder, plugin) else { return Ok(Ok(mods)) };
    if !fits::accept(&managed.setup, &unfit, said.unfit)? {
        return Ok(Err(Launch::Unfit { unfit }));
    }
    let files: Vec<_> = unfit.files.iter().map(|m| format!("{} {}", m.file, m.why)).collect();
    log::info!("{}: played though not all fits {}: {}", managed.name, unfit.version, files.join("; "));
    Ok(Ok(mods))
}

/// Whether a live test on a desktop nobody sees runs this Stroma.
fn is_hidden_test() -> bool {
    std::env::var_os("STROMA_LIVE_HIDDEN").is_some()
}

/// How the game is started. A live test (`tools/live/game.py`) has Stroma start each game itself: Steam would open it on
/// the user's own desktop, not on the test's hidden one.
fn start_of(plugin: &dyn stroma_game_api::GamePlugin) -> Start<'_> {
    match plugin.start() {
        Start::Store if is_hidden_test() => Start::Exe { arguments: &[], through: &[] },
        start => start,
    }
}

/// The loader the mods bring, which starts the game in its exe's place.
fn loader_of(name: &str, plugin: &dyn stroma_game_api::GamePlugin, index: &stroma_vfs::Index) -> Option<ModsLoader> {
    let Start::Exe { through, .. } = start_of(plugin) else { return None };
    let loader = crate::folder_dll::mods_loader(through, index)?;
    log::info!("{name}: started through {} ({})", loader.path, loader.source.display());
    Some(loader)
}

/// The mods, prepared for a launch.
#[derive(Debug, Default)]
struct Ready {
    /// What of them couldn't be used.
    notes: Vec<String>,
    /// What else there is to know about them.
    told: Vec<String>,
    /// What of that is told only once.
    once: Vec<String>,
    /// Where they contradict each other, as far as it is new. (None in the search for the faulty mod: it plays with some of
    /// them only, which isn't the list the user made.)
    clashes: Vec<crate::clash_news::Between>,
    /// Their loader, which starts the game in its exe's place.
    loader: Option<ModsLoader>,
    /// What the game is started with for them.
    arguments: Vec<&'static str>,
    /// What is told of the game's folder.
    folder: Folder,
}

/// Everything a launch does before the game's program starts: its questions, then the mods prepared. Err inside: what the launch
/// answers instead of starting the game. The log says how long each step took (#150).
fn get_ready(
    app: &tauri::AppHandle,
    data: &UserData,
    managed: &ManagedGame,
    steam_app: &SteamApp,
    steam: &std::path::Path,
    plugin: &dyn stroma_game_api::GamePlugin,
    said: Said,
) -> Result<std::result::Result<Ready, Launch>> {
    use crate::session;
    let (name, setup, folder) = (managed.name.as_str(), &managed.setup, steam_app.folder.as_path());
    let mut steps = Steps::begin();
    let (order, _) = managed.load_order()?;
    let profile_dir = setup.profiles_dir().join(managed.profile());
    if let Some(asks) = check_update(managed, &order, steam_app, plugin, said)? {
        return Ok(Err(asks));
    }
    if let Some(ended) = session::end(setup)? {
        log::warn!("{name}: the last session hadn't ended (a crash?); ended now: {ended:?}");
    }
    steps.done("look for an update");
    let checked = match check_folder(app, data, managed, steam_app, steam, said.anyway)? {
        Ok(checked) => checked,
        Err(instead) => return Ok(Err(instead)),
    };
    steps.done("check the game's files");
    // (from here on no edit is at work: the order as the last one left it, and its files stay until they are listed)
    // (it may take a moment to come, Mods Outside Stroma being switched: the card's Cancel counts then too)
    let waiting = Cancellable::start(VANILLA_TASK.to_owned());
    let _alone = alone(&managed.id.to_string());
    if waiting.stopped() {
        return Ok(Err(Launch::Cancelled));
    }
    steps.done("wait for its turn");
    managed.save_mod_list()?; // (launching saves, as VS Code's debug.saveBeforeStart)
    let (order, _) = managed.load_order()?;
    let (order, profile_dir) = what_plays(setup, plugin, profile_dir, order, said)?;
    let read = match check_mods(managed, &order, folder, plugin, said)? {
        Ok(read) => read,
        Err(instead) => return Ok(Err(instead)),
    };
    steps.done("see that the mods fit");
    let dll = plugin.folder_dll();
    let by_exe = matches!(start_of(plugin), Start::Exe { .. });
    if dll.is_none() && !by_exe {
        put_in(name, setup, &order, &profile_dir, folder, plugin)?;
        let notes = before_it_saves(setup, plugin, &profile_dir, &order, said);
        return Ok(Ok(Ready { notes, folder: checked, ..Ready::default() }));
    }
    if waiting.stopped() {
        return Ok(Err(Launch::Cancelled));
    }
    let ready = match prepare_mods(app, name, setup, (&order, Some(read)), &profile_dir, folder, plugin) {
        Err(Error::Stopped) => return Ok(Err(Launch::Cancelled)),
        ready => ready?,
    };
    steps.done("make the index");
    let once = crate::session::new_to_tell(setup, &ready.told);
    let clashes = if said.search { Vec::new() } else { session::new_clashes(setup, &ready.clashes) };
    let (mut notes, told) = add_settings(setup, plugin, &profile_dir, &ready, &once);
    // (a game with a folder DLL gets its mods through it however it starts: put in for this run, and taken out
    // again when it ends unless the player wants mods outside Stroma, #75: `running::ended`, `follow`)
    if let Some(dll) = dll {
        crate::folder_dll::install(data, setup, folder, dll, Plays::Launched)?;
    }
    crate::games::version::accept(setup, steam_app, plugin)?;
    mark_packed(data, setup, steam_app, plugin, &ready.brought);
    steps.done("put the settings and the DLL there");
    notes.extend(before_it_saves(setup, plugin, &profile_dir, &order, said));
    steps.done("look after the saves");
    log::info!("{name}: ready to start in {steps}");
    managed.keep_index_current(); // (for the starts outside Stroma after it)
    let loader = loader_of(name, plugin, &ready.index);
    Ok(Ok(Ready { notes, told, once, clashes, loader, arguments: ready.arguments, folder: checked }))
}

/// Runs a game modded (docs/ARCHITECTURE.md, "What happens at a launch"): a session left by a crash is ended first,
/// then the game's folder is compared with what Steam installed (the quick vanilla check, [`check_folder`]: `anyway`
/// is the user's word to play it as it is) and the mods are compiled. A game
/// with a folder DLL (#44, `folder_dll.rs`) gets it, and the virtual file system serves the mods; another has what
/// its plugin puts into the folder put there for a session. Then Steam starts the game, or Stroma its exe
/// (`running.rs`; the virtual file system serves the mods then too; a loader the mods bring, SKSE's, goes in its place), and when it has ended, a session ends: `game-ended` says what went to Game Output. A game updated since its mods were last played
/// is only started when the user says so ([`Said::updated`]), and so is one with mods that don't work with its version ([`check_mods`],
/// once for each). `prepare-progress` (per mille, and what is being done) says how far its mods are.
#[tauri::command]
pub async fn launch_game(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    state: State<'_>,
    game: String,
    profile: Option<String>,
    said: Said,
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
    let launching = answer(Launching::new(&managed, steam_app.app_id))?.of_search(said.search);
    if !accepts_anti_cheat(&window, &mut managed, &steam_app).await? {
        return Ok(Launch::Cancelled);
    }
    let profile = managed.profile().to_string();
    let prepared = tauri::async_runtime::spawn_blocking({
        let (app, data, managed, steam_app) = (app.clone(), data.clone(), managed.clone(), steam_app.clone());
        move || get_ready(&app, &data, &managed, &steam_app, &steam, plugin, said)
    })
    .await
    .map_err(|e| e.to_string())?;
    // (the folder DLL may be set to this launch already: with nothing started, it goes back to what the player wants)
    let put_back = |e| {
        crate::library::save_notes::forget_run(&managed.setup);
        crate::running::play_default(&data, &managed);
        e
    };
    let Ready { notes, told, once, clashes, loader, arguments: for_mods, folder: checked } =
        match answer(prepared.map_err(put_back))? {
            Ok(ready) => ready,
            Err(instead) => return Ok(instead),
        };
    let started = match start_of(plugin) {
        Start::Store => launching.start(&app, Some(&profile)),
        Start::Exe { arguments, .. } => launching.start_exe(&app, data.clone(), Some(&profile), None, || {
            let arguments = [arguments, &for_mods].concat();
            crate::folder_dll::start_exe(&data, &managed.setup, &steam_app.folder, plugin, &arguments, loader.as_ref())
        }),
    };
    answer(started.map_err(put_back))?;
    session::keep_told(&managed.setup, once, &clashes);
    if said.search {
        answer(fault_search::played(&managed.setup.profile_dir(managed.profile())))?;
    }
    Ok(Launch::Started { notes, told, clashes: crate::clash_news::news(&clashes), folder: checked })
}

/// Whether the user plays the game with mods although it has an anti-cheat: a game added before that was known, or before
/// Stroma warned, is warned about once (#59).
async fn accepts_anti_cheat(
    window: &tauri::WebviewWindow,
    managed: &mut ManagedGame,
    steam_app: &SteamApp,
) -> Answer<bool> {
    if managed.anti_cheat_accepted().is_some() {
        return Ok(true);
    }
    let Some(risk) = crate::anticheat::risk(steam_app.app_id, &steam_app.folder) else { return Ok(true) };
    if !super::game_list::accepts_anti_cheat(window, &managed.name.to_string(), &risk).await? {
        return Ok(false);
    }
    answer(managed.accept_anti_cheat(&risk.what))?;
    Ok(true)
}

/// Puts what the mods bring into the game's folder for a session: a game the virtual file system doesn't serve.
fn put_in(
    name: &str,
    setup: &crate::library::GameSetup,
    order: &LoadOrder,
    profile: &std::path::Path,
    folder: &std::path::Path,
    plugin: &dyn stroma_game_api::GamePlugin,
) -> Result<()> {
    let built = crate::session::build(setup, order, profile, folder, Some(plugin))?;
    unserved(name, built.unserved.len(), built.unserved.first())?;
    crate::session::deploy(setup, folder, &built)?;
    log::info!("{name}: {} file(s) put into the game, {} served by its loader", built.deployed.len(), built.served);
    Ok(())
}

/// Builds the index of the mods the game (or a tool, #65) runs with ([`crate::folder_dll::LAUNCH_INDEX`]), telling
/// its progress as "Preparing Mods" (`prepare-progress` and the status bar); its notes are logged. [`Error::Stopped`]
/// once it is cancelled (`cancel_task`). `read`: the mods, if they were just read.
pub(super) fn prepare_mods(
    app: &tauri::AppHandle,
    name: &str,
    setup: &crate::library::GameSetup,
    (order, read): (&LoadOrder, Option<Mods>),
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
    let (plugin, progress) = (Some(plugin), &progress);
    let ready = match read {
        Some(mods) => crate::session::prepare_read(setup, mods, profile, folder, plugin, launched, progress),
        None => crate::session::prepare(setup, order, profile, folder, plugin, launched, progress),
    };
    crate::progress::done(app, PREPARE_TASK);
    let ready = ready?;
    for note in &ready.notes {
        log::warn!("{name}: {note}");
    }
    Ok(ready)
}

/// Marks the game's own files that the mods bring others of (`packed_marks`), for its next update. A start doesn't fail for
/// that.
fn mark_packed(
    data: &crate::user_data::UserData,
    setup: &crate::library::GameSetup,
    app: &SteamApp,
    plugin: &dyn stroma_game_api::GamePlugin,
    brought: &crate::games::packed_marks::Brought,
) {
    let checked = crate::games::update::checked(&data.build_file(app.app_id));
    let (build, checked) = (app.build_id.as_deref(), checked.as_deref());
    if let Err(e) = crate::games::packed_marks::note(setup, plugin, &app.folder, build, checked, brought) {
        log::warn!("{}: the files its mods replace aren't marked for its next update: {e}", app.name);
    }
}

/// Puts the mods' keys and settings into the game's; with that, what of the mods couldn't be used, and what else is new to know
/// about them (`once`).
fn add_settings(
    setup: &crate::library::GameSetup,
    plugin: &dyn stroma_game_api::GamePlugin,
    profile: &std::path::Path,
    ready: &crate::session::Prepared,
    once: &[String],
) -> (Vec<String>, Vec<String>) {
    let (mut notes, mut told) = (ready.notes.clone(), once.to_vec());
    match crate::mod_settings::add(setup, plugin, profile, &ready.settings) {
        Ok(added) => told.extend(added),
        // (a player may keep the file from being written; the game starts all the same)
        Err(e) => {
            log::warn!("the mods' keys and settings weren't added: {e}");
            notes.push(format!("The mods' keys and settings weren't added: {e}"));
        }
    }
    for told in &told {
        log::info!("{told}");
    }
    log::info!("{} file(s) served by the virtual file system", ready.index.files().count());
    (notes, told)
}

/// Refused while `count` of the mods' files have no way into the game yet (`first` named).
fn unserved(name: &str, count: usize, first: Option<&(impl std::fmt::Display + ?Sized)>) -> Result<()> {
    let Some(first) = first else { return Ok(()) };
    Err(Error::refused(
        "Game",
        name,
        format!(
            "{count} of its mods' files can't reach it yet (the first: {first}): Stroma doesn't \
             know where they go, or can't use their kind. Turn their mods off to launch it"
        ),
    ))
}

/// What Play Without Mods answers.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PlainStart {
    /// Steam was asked to start it.
    Started {
        /// Steam has no list of the installed build's files here, so the folder wasn't checked (told once per build).
        unchecked: bool,
    },
    /// The check was cancelled, so it wasn't started.
    Cancelled,
    /// Files that could be a mod's are in the game's folder, so it wasn't started: the user is asked first, once for each
    /// (`vanilla::Verified::accept_without_mods`).
    ModsLeft {
        /// What the check found.
        report: crate::games::vanilla::Report,
        /// Those they haven't said yes to yet.
        new: Vec<String>,
    },
}

/// The vanilla check of a start without mods (#175): what is in the game's folder loads also then, and an anti-cheat can take
/// it for a cheat. Stroma's own DLL isn't counted, as it goes out next; another program's in its place is. Whether the
/// user is to be told that it couldn't be checked; Err: what Play Without Mods answers instead.
fn check_plain(
    app: &tauri::AppHandle,
    data: &UserData,
    managed: &ManagedGame,
    steam_app: &SteamApp,
    steam: &Path,
    anyway: bool,
) -> Result<std::result::Result<bool, PlainStart>> {
    use crate::games::vanilla;
    let name = managed.name.as_str();
    let report = check_files(app, data, name, steam_app, steam, false);
    crate::progress::done(app, VANILLA_TASK);
    let mut report = match report {
        Ok(Some(report)) => report,
        Ok(None) => return Ok(Err(PlainStart::Cancelled)),
        Err(e @ Error::NotFound { what: vanilla::RECORD, .. }) => return unchecked(data, name, steam_app, &e).map(Ok),
        Err(e) => return Err(e),
    };
    if let Some(dll) = managed.plugin().and_then(stroma_game_api::GamePlugin::folder_dll) {
        let listed = report.extra.iter().any(|p| crate::files::same_name(p, dll.path));
        if !listed && crate::folder_dll::is_anothers(&steam_app.folder, dll)? {
            report.extra.insert(0, dll.path.to_owned());
        }
    }
    let record = data.verified_file(steam_app.app_id);
    let was = vanilla::Verified::read_or_default(&record).of_build(steam_app.build_id.as_ref());
    let mut verified = was.clone();
    if let Err(new) = verified.accept_without_mods(&report, anyway) {
        log::info!("{name}: not started without mods: {} file(s) in its folder could be a mod's", new.len());
        return Ok(Err(PlainStart::ModsLeft { report, new }));
    }
    if verified != was {
        verified.write(&record)?;
    }
    if !verified.accepted_without_mods.is_empty() {
        log::info!("{name}: played without mods though its folder has files that could be a mod's");
    }
    Ok(Ok(false))
}

/// Play Vanilla (#44): the game without its mods; its folder DLL and note are out of its folder for this run (#75),
/// back when it has ended. A session left by a crash is ended first, and the folder is checked ([`check_plain`]; `anyway`: the
/// user's word to start with what was found). `games-running` and `game-ended` as for a launch.
#[tauri::command]
pub async fn play_vanilla(app: tauri::AppHandle, state: State<'_>, game: String, anyway: bool) -> Answer<PlainStart> {
    let (data, managed, steam_app, steam) = answer(vanilla_target(&state, &game))?;
    answer(state.hold(&data, &managed))?;
    let launching = answer(Launching::new(&managed, steam_app.app_id))?;
    let name = managed.name.as_str();
    if let Some(ended) = answer(crate::session::end(&managed.setup))? {
        log::warn!("{name}: the last session hadn't ended (a crash?); ended now: {ended:?}");
    }
    let checked = tauri::async_runtime::spawn_blocking({
        let (app, data, managed, steam_app) = (app.clone(), data.clone(), managed.clone(), steam_app.clone());
        move || check_plain(&app, &data, &managed, &steam_app, &steam, anyway)
    });
    let unchecked = match answer(checked.await.map_err(|e| e.to_string())?)? {
        Ok(unchecked) => unchecked,
        Err(instead) => return Ok(instead),
    };
    let taken_out = tauri::async_runtime::spawn_blocking({
        let (managed, steam_app) = (managed.clone(), steam_app.clone());
        move || {
            let _alone = alone(&managed.id.to_string()); // (Mods Outside Stroma being switched puts it in)
            let folder = &steam_app.folder;
            match managed.plugin().and_then(stroma_game_api::GamePlugin::folder_dll) {
                Some(dll) => crate::folder_dll::take_out_all(&managed.setup, folder, dll)?,
                None => crate::folder_dll::take_out(&managed.setup)?,
            }
            crate::library::save_copies::before_quietly(&managed, None);
            crate::library::save_notes::begin(&managed.setup, None, crate::clock::now());
            Ok(())
        }
    });
    answer(taken_out.await.map_err(|e| e.to_string())?)?;
    if managed.is_through_steam() {
        answer(crate::steam_start::vanilla_next(&managed.setup))?; // (Steam may start it through Stroma)
    }
    // (a hidden test: Steam would open the game on the user's own desktop, `start_of`)
    let started = match managed.plugin().filter(|_| is_hidden_test()) {
        Some(plugin) => launching
            .start_exe(&app, data.clone(), None, None, || crate::folder_dll::start_plain(&steam_app.folder, plugin)),
        None => launching.start(&app, None),
    };
    if started.is_err() {
        crate::library::save_notes::forget_run(&managed.setup);
        crate::steam_start::take_vanilla(&managed.setup);
        crate::running::play_default(&data, &managed);
    }
    answer(started.map(|()| PlainStart::Started { unchecked }))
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

/// What a clean-up does with the files taken out of a game's folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CleanUp {
    /// They move into `Found in Game Folder\<date>\` in its library folder, their paths kept.
    Keep,
    /// The same, and those that aren't Steam's also go into Game Output, where the game gets them through Stroma.
    Use,
    /// They are deleted for good.
    Delete,
}

/// What a clean-up did.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanedUp {
    /// How many files are out of the game's folder.
    files: usize,
    /// Those that couldn't be taken out, and why.
    failed: Vec<(String, String)>,
    /// How many of them went into Game Output.
    used: usize,
    /// Those Game Output had already: its own stayed.
    kept: Vec<String>,
    /// Steam was asked to restore its own files.
    repairing: bool,
}

/// The vanilla check's clean-up: the files at `paths` (of those a new check finds) taken out of the game's folder, as
/// `how` says, then Steam's own repair restores the changed and missing ones. The card asked already, naming what goes
/// (#161); not for a game Stroma doesn't support yet. What the user left there is played as it is from then on. None: not done after all.
#[tauri::command]
pub async fn clean_up_game_files(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    paths: Vec<String>,
    how: CleanUp,
) -> Answer<Option<CleanedUp>> {
    let (data, managed, steam_app, steam) = answer(vanilla_target(&state, &game))?;
    answer(managed.may_clean_folder())?;
    answer(state.hold(&data, &managed))?;
    let done = tauri::async_runtime::spawn_blocking(move || -> Result<Option<CleanedUp>> {
        let state: State = tauri::Manager::state(&app);
        let _at_work = state.work_on(&managed)?;
        let name = managed.name.as_str();
        let report = check_files(&app, &data, name, &steam_app, &steam, false);
        crate::progress::done(&app, VANILLA_TASK);
        let Some(mut report) = report? else { return Ok(None) };
        let in_the_way = super::game_check::in_the_way(&managed, &steam_app, &mut report)?;
        let paths = to_take(&report, &paths, how);
        if paths.is_empty() && report.missing.is_empty() {
            return Ok(Some(CleanedUp::default()));
        }
        let _turn = alone(&managed.id.to_string());
        if let Some(busy) = crate::running::busy(&managed.id.to_string(), name) {
            return Err(Error::Refused { what: "Game", name: name.to_owned(), reason: busy });
        }
        let folder = &steam_app.folder;
        let done = clean_up(folder, &managed.setup, &report, &paths, how, in_the_way)?;
        log::info!("clean-up, {name}: {} file(s) out ({how:?}), {} failed", done.files, done.failed.len());
        keep_playing_the_rest(&data, &steam_app, &report)?;
        if done.used > 0 {
            managed.keep_index_current();
        }
        if done.repairing {
            crate::desktop::open_url(&format!("steam://validate/{}", steam_app.app_id));
        }
        Ok(Some(done))
    })
    .await
    .map_err(|e| e.to_string())?;
    answer(done)
}

/// Which of the files the user picked a clean-up takes out: those the check still finds, and no save when it deletes.
fn to_take(report: &crate::games::vanilla::Report, picked: &[String], how: CleanUp) -> Vec<String> {
    let found = report.extra.iter().chain(&report.changed);
    let picked = |path: &&String| picked.iter().any(|p| crate::files::same_name(p, path));
    found.filter(picked).filter(|p| how != CleanUp::Delete || !crate::games::vanilla::is_save(p)).cloned().collect()
}

/// The first of `paths`, a line each, and how many more there are (dialogs.ts `getFileNamesMessage`).
pub(super) fn first_named(paths: &[String]) -> String {
    const NAMED: usize = 10; // (MAX_CONFIRM_FILES)
    let named = paths.iter().take(NAMED).map(String::as_str).collect::<Vec<_>>().join("\n");
    let more = paths.len().saturating_sub(NAMED);
    if more > 0 {
        format!("{named}\n...{more} more not shown")
    } else {
        named
    }
}

/// Takes `paths` out of the game's `folder` as `how` says ([`clean_up_game_files`]).
fn clean_up(
    folder: &std::path::Path,
    setup: &crate::library::GameSetup,
    report: &crate::games::vanilla::Report,
    paths: &[String],
    how: CleanUp,
    in_the_way: Option<&str>,
) -> Result<CleanedUp> {
    use crate::files::same_name;
    use crate::user_data::placement::drive_of;
    let into = (how != CleanUp::Delete).then(|| found_folder(&setup.dir));
    if into.is_some() {
        let size: u64 = paths.iter().map(|p| crate::files::size_of(&folder.join(p))).sum();
        let copies = u64::from(how == CleanUp::Use) + u64::from(drive_of(folder) != drive_of(&setup.dir));
        if let Some(space) = crate::desktop::disk_space(&setup.dir).filter(|s| s.free < size * copies) {
            let (needs, free) = ((size * copies).div_ceil(1 << 20), space.free >> 20);
            let reason = format!("the files need {needs} MB on the library's drive, and it has {free} MB free");
            return Err(Error::refused("Folder", setup.dir.display().to_string(), reason));
        }
    }
    let taken = crate::games::vanilla::take_out(folder, paths, into.as_deref());
    let mut done = CleanedUp { files: taken.files.len(), failed: taken.failed, ..CleanedUp::default() };
    if let (CleanUp::Use, Some(backup)) = (how, &into) {
        // (Steam's own come back from Steam, Vortex's lists mean nothing here, and Stroma's DLL is where that one was)
        let used = |p: &&String| {
            let own = report.changed.iter().any(|c| same_name(c, p)) || in_the_way.is_some_and(|w| same_name(w, p));
            let list = p.to_lowercase();
            !own && !list.contains("vortex.deployment.") && !list.ends_with(".vortex_backup")
        };
        for path in taken.files.iter().filter(used) {
            let to = setup.output_dir().join(path);
            if to.exists() {
                done.kept.push(path.clone());
                continue;
            }
            match crate::files::copy_in_place_of(&backup.join(path), &to) {
                Ok(()) => done.used += 1,
                Err(e) => done.failed.push((path.clone(), e.to_string())),
            }
        }
    }
    // (Steam's repair would overwrite a changed file the user kept: not started then)
    let gone = |p: &String| taken.files.iter().any(|t| same_name(t, p));
    let changed_stays = report.changed.iter().any(|p| !gone(p));
    done.repairing = !changed_stays && (!report.changed.is_empty() || !report.missing.is_empty());
    Ok(done)
}

/// Notes what a clean-up left in the game's folder as what the user plays with ([`vanilla::Verified::accept`]), so the
/// next launch doesn't ask about it again.
fn keep_playing_the_rest(data: &UserData, steam_app: &SteamApp, before: &crate::games::vanilla::Report) -> Result<()> {
    use crate::games::vanilla::{Report, Verified};
    let there = |list: &[String]| -> Vec<String> {
        list.iter().filter(|p| crate::files::literal(&steam_app.folder.join(p)).exists()).cloned().collect()
    };
    let left = Report { extra: there(&before.extra), changed: there(&before.changed), ..Report::default() };
    let record = data.verified_file(steam_app.app_id);
    let mut verified = Verified::read_or_default(&record).of_build(steam_app.build_id.as_ref());
    verified.accept(&left, true);
    verified.write(&record)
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
pub(super) fn found_folder(game_dir: &std::path::Path) -> std::path::PathBuf {
    let date = crate::clock::today();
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
pub(super) async fn reveal_in_windows(path: PathBuf) -> Answer<()> {
    reveal_all(vec![path]).await
}

/// Shows `paths` in Explorer, selected: a window for each folder they are in.
pub(super) async fn reveal_all(paths: Vec<PathBuf>) -> Answer<()> {
    let folders = by_folder(paths);
    if folders.len() > MOST_WINDOWS {
        return Err(format!(
            "They are in {} folders, and each would open a window of its own. Select files of at most {MOST_WINDOWS} folders.",
            folders.len()
        ));
    }
    let shown = tauri::async_runtime::spawn_blocking(move || {
        folders.into_iter().try_for_each(|(dir, paths)| {
            let each: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
            // (one alone goes by itself: a drive has no folder it is in)
            let dir = dir.as_deref().filter(|_| each.len() > 1);
            crate::desktop::reveal(dir, &each).map_err(crate::error::io("show", &paths[0]))
        })
    });
    answer(shown.await.map_err(|e| e.to_string())?)
}

/// More windows than this at once aren't what anybody wants.
const MOST_WINDOWS: usize = 10;

/// The paths by the folder they are in, each once, as they come.
fn by_folder(paths: Vec<PathBuf>) -> Vec<(Option<PathBuf>, Vec<PathBuf>)> {
    let mut folders: Vec<(Option<PathBuf>, Vec<PathBuf>)> = Vec::new();
    for path in paths {
        let dir = path.parent().map(Path::to_path_buf);
        match folders.iter_mut().find(|(d, _)| *d == dir) {
            Some((_, of)) if of.contains(&path) => {}
            Some((_, of)) => of.push(path),
            None => folders.push((dir, vec![path])),
        }
    }
    folders
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::vanilla::Report;

    fn paths(list: &[&str]) -> Vec<String> {
        list.iter().map(|p| (*p).to_owned()).collect()
    }

    /// A game's folder with a loader, its settings, a save and a changed file of Steam's; its setup in Stroma.
    fn modded(tmp: &tempfile::TempDir) -> (std::path::PathBuf, crate::library::GameSetup, Report) {
        let folder = tmp.path().join("Game");
        let extra = ["bin\\winmm.dll", "bin\\mod.asi", "bin\\mod.ini", "saves\\1.sav"];
        crate::testing::touch(&folder, &extra);
        crate::testing::touch(&folder, &["0.paz"]);
        let setup = crate::library::GameSetup::at(tmp.path().join("Library"));
        setup.create_folders().unwrap();
        (folder, setup, Report { extra: paths(&extra), changed: paths(&["0.paz"]), ..Report::default() })
    }

    #[test]
    fn a_clean_up_hands_the_files_to_game_output_and_keeps_a_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let (folder, setup, report) = modded(&tmp);
        crate::testing::files(&setup.output_dir(), &[("bin\\mod.ini", "the game's own")]);
        let picked =
            to_take(&report, &paths(&["BIN\\winmm.dll", "bin\\mod.asi", "bin\\mod.ini", "0.paz", "x"]), CleanUp::Use);
        assert_eq!(picked.len(), 4, "only what the check found");
        let done = clean_up(&folder, &setup, &report, &picked, CleanUp::Use, Some("bin\\winmm.dll")).unwrap();
        assert_eq!((done.files, done.used, done.failed.len(), done.repairing), (4, 1, 0, true));
        assert_eq!(done.kept, ["bin\\mod.ini"]);
        let output = setup.output_dir();
        assert!(output.join("bin\\mod.asi").is_file());
        assert!(!output.join("bin\\winmm.dll").exists() && !output.join("0.paz").exists());
        assert_eq!(std::fs::read_to_string(output.join("bin\\mod.ini")).unwrap(), "the game's own");
        let backup = setup.found_dir().join(&setup.found_folders()[0]);
        assert!(
            picked.iter().all(|p| backup.join(p).is_file() && !folder.join(p).exists()),
            "a copy of every one is kept"
        );
        assert!(folder.join("saves\\1.sav").is_file(), "what wasn't picked stays");
    }

    #[test]
    fn deleting_keeps_no_copy_and_never_takes_a_save() {
        let tmp = tempfile::tempdir().unwrap();
        let (folder, setup, report) = modded(&tmp);
        let picked = to_take(&report, &report.extra, CleanUp::Delete);
        assert_eq!(picked, report.extra[..3]);
        let done = clean_up(&folder, &setup, &report, &picked, CleanUp::Delete, None).unwrap();
        assert_eq!((done.files, done.used), (3, 0));
        assert!(!done.repairing, "Steam would overwrite the changed file that was kept");
        assert!(folder.join("saves\\1.sav").is_file() && folder.join("0.paz").is_file());
        assert_eq!(setup.found_folders(), Vec::<String>::new());
    }

    #[test]
    fn files_to_show_open_one_window_for_each_folder() {
        let paths = |list: &[&str]| list.iter().map(PathBuf::from).collect::<Vec<_>>();
        let folders = by_folder(paths(&["m\\A", "m\\B\\x", "m\\C", "m\\A"]));
        let shown: Vec<_> = folders.into_iter().map(|(dir, of)| (dir.unwrap(), of)).collect();
        assert_eq!(shown, [("m".into(), paths(&["m\\A", "m\\C"])), ("m\\B".into(), paths(&["m\\B\\x"]))]);
    }
}
