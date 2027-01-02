//! The games running now, however they were started: Steam notes each of its games running in the registry
//! (`HKCU\Software\Valve\Steam\Apps\<app>\Running`), and Windows says when that changes ([`watch`]).
//!
//! Stroma starts a game through Steam (`steam://run/`), as the game would itself: Crimson Desert started any other way
//! quits and has Steam start it again (2026-12-15: the second process came 49 s after the first had ended). So a game
//! is *starting* from Stroma's launch until Steam says it runs, then *running* until Steam says it doesn't. What a
//! launch plays (another profile than the default, or no mods) is in the folder DLL's note (`folder_dll.rs`), put
//! back to the default profile once the game has ended. A game whose exe Stroma starts itself (`Start::Exe`) runs until
//! that process has ended, whatever Steam says. A tool that sees the mods (#56) takes the game's place the same way:
//! the game can't start under it, the window locks, and its process is followed until it has ended.
//!
//! While its mods are being mounted, the session log says how far that is ([`Mounting`]): it is watched until they are in
//! ([`follow_mounting`]), so nothing is read while the game is played. Its first line says that they came in at all: a game
//! or tool that runs for a while without one plays without them ([`watch_arrival`]).
//!
//! The interface follows `games-running` (the whole list, at each change) and `game-ended`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use stroma_vfs::access::{Event, Mounting};
use stroma_vfs::launch::Process;
use tauri::{Emitter, Manager};

use crate::error::{Error, Result};
use crate::files::FolderName;
use crate::folder_dll::{self, Plays};
use crate::games::ManagedGame;
use crate::library::load_order::{Entry, LoadOrder};
use crate::library::made_with::MadeWith;
use crate::library::{save_copies, save_notes};
use crate::plugin_files::{Given, Rewritten};
use crate::user_data::settings::{self, Watch};
use crate::user_data::UserData;

/// How far a game is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Phase {
    /// Stroma checks its files and compiles its mods: not shown as running yet.
    Preparing,
    /// Steam was asked to start it.
    Starting,
    /// Steam says it runs.
    Running,
}

/// A game running, or about to.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningGame {
    /// The game's id.
    game: String,
    phase: Phase,
    /// The profile whose mods it plays, when Stroma knows which.
    profile: Option<String>,
    /// Whether it plays its mods (not Play Vanilla, nor a game without Stroma's DLL started outside Stroma).
    modded: bool,
    /// How far its mods are in the game, once it says.
    mounting: Option<Mounting>,
    /// Not the game but a tool seeing its mods runs (#56): the tool's name.
    tool: Option<String>,
    /// Whether the mods came into it: not known yet, or it runs and there is no sign of them.
    arrived: Option<bool>,
    /// It is a start of the search for the faulty mod (`library::fault_search`): it has copies of the saves and settings, and
    /// what it changes doesn't come into the profile.
    search: bool,
    /// When it was started, or found running: what is older isn't this run's.
    #[serde(skip)]
    since: SystemTime,
    #[serde(skip)]
    app_id: u32,
    /// Stroma started its process, and follows that.
    #[serde(skip)]
    own: bool,
}

/// A tool seeing the mods, for when it ends.
#[derive(Debug)]
pub struct Tool {
    pub name: String,
    /// The game's folder.
    pub folder: PathBuf,
    /// The mod its output goes into, when not Game Output.
    pub output: Option<FolderName>,
    /// The folder it fills with a finished mod ([`crate::library::tools::makes`]).
    pub makes: Option<crate::library::tools::Makes>,
    /// The archives' order file as it was before it started, for a game that has one.
    pub order_file: Option<crate::tool_order::Before>,
    /// What of the mods it works with, for a tool whose work can be outdated.
    pub made_with: Option<MadeWith>,
    /// The folder of its own files in the game, whose changes are no work of its.
    pub own: Option<String>,
}

/// What the order a tool wrote would change, for the profile it ran with.
#[derive(Debug, Clone, Serialize)]
struct ToolOrder {
    profile: String,
    #[serde(flatten)]
    proposal: crate::tool_order::Proposal,
}

/// What a run changed in the game's plugin list, for the profile it ran with.
#[derive(Debug, Clone, Serialize)]
pub struct RunPlugins {
    profile: String,
    changed: Rewritten,
}

/// What the `game-ended` event carries.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameEnded {
    game: String,
    /// The profile whose mods it played, when known.
    profile: Option<String>,
    ended: Option<crate::session::Ended>,
    /// Ending the session failed: why (the next launch tries again).
    error: Option<String>,
    /// What the game plugin's loader couldn't do in this run (its mods' packed files not served, say), in words.
    loader: Vec<String>,
    /// What ended was a tool seeing the mods: its name.
    tool: Option<String>,
    /// It played its mods, and they never came in.
    without_mods: bool,
    /// The log its crash left, and which mods that names.
    crash: Option<crate::crash::Crash>,
    /// It ended right after its start, with an error: which, in words.
    failed: Option<String>,
    /// The files it wrote to Game Output, or into the mod `output_mod` (game paths).
    output: Vec<String>,
    output_mod: Option<String>,
    /// How many files the finished mod has that it made in its own folder: to be put among the mods.
    made: usize,
    /// The file that only a finished run leaves in it, when this run didn't.
    made_without: Option<String>,
    /// The tool wrote an order for the mods' archives that changes who wins (it was taken out again).
    order: Option<ToolOrder>,
    /// What it changed in the game's plugin list (Skyrim's Plugins.txt).
    plugins: Option<RunPlugins>,
    /// It was a start of the search for the faulty mod.
    search: bool,
}

/// What is known of a run that is over.
struct Over {
    profile: Option<String>,
    since: SystemTime,
    arrived: Option<bool>,
    search: bool,
    /// The exit code of a process Stroma started itself, and how long it ran.
    ended: Option<(u32, Duration)>,
}

impl RunningGame {
    fn over(&self, ended: Option<(u32, Duration)>) -> Over {
        Over {
            profile: self.profile.clone(),
            since: self.since,
            arrived: self.arrived.filter(|_| self.modded),
            search: self.search,
            ended,
        }
    }
}

static GAMES: Mutex<Vec<RunningGame>> = Mutex::new(Vec::new());
/// The session logs watched, by the game's id.
static WATCHES: Mutex<Vec<(String, Watch)>> = Mutex::new(Vec::new());

fn games() -> MutexGuard<'static, Vec<RunningGame>> {
    GAMES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The games starting or running now.
pub fn list() -> Vec<RunningGame> {
    games().iter().filter(|g| g.phase != Phase::Preparing).cloned().collect()
}

/// Whether the game `id` runs (one being started doesn't yet).
pub fn is_running(id: &str) -> bool {
    games().iter().any(|g| g.game == id && g.phase == Phase::Running)
}

/// Whether the Steam game `app` runs, as Steam notes it: for the uninstaller, which watches no games.
pub fn steam_runs(app: u32) -> bool {
    steam::runs(app)
}

/// What holds the game `name` (id `id`) while it, or a tool seeing its mods, is being started or runs, in words.
pub fn busy(id: &str, name: &str) -> Option<String> {
    busy_in(&games(), id, name)
}

fn busy_in(games: &[RunningGame], id: &str, name: &str) -> Option<String> {
    let there = games.iter().find(|g| g.game == id)?;
    Some(there.tool.as_ref().map_or_else(|| format!("{name} is running"), |t| format!("{t} is running with its mods")))
}

/// Told at each change of the games running.
static CHANGED: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// Waits until no game is starting or running (a tool may): what can wait for that doesn't disturb a game.
pub async fn none_playing() {
    loop {
        let changed = CHANGED.notified();
        if list().iter().all(|g| g.tool.is_some()) {
            return;
        }
        changed.await;
    }
}

fn tell(app: &tauri::AppHandle) {
    CHANGED.notify_waiters();
    if let Err(e) = app.emit("games-running", list()) {
        log::warn!("games-running: {e}");
    }
}

/// A launch under way: the game's place in the list, given up when dropped before [`start`](Self::start).
#[derive(Debug)]
pub struct Launching {
    game: String,
    log: PathBuf,
    /// The game's exe, in its folder.
    exe: Option<&'static str>,
    app_id: u32,
    /// The index its mods are in, for a game with a plugin list beside it.
    index: Option<PathBuf>,
    /// It is a start of the search for the faulty mod.
    search: bool,
    started: bool,
}

impl Launching {
    /// Takes the game's place: one run of a game at a time.
    ///
    /// # Errors
    /// Refused while the game, or a tool seeing its mods, is being started or runs.
    pub fn new(managed: &ManagedGame, app_id: u32) -> Result<Self> {
        let mut games = games();
        let game = managed.id.to_string();
        if crate::steam_options::is_restarting() {
            return Err(Error::refused("Game", managed.name.as_str(), "Steam is restarting: try again when it's back"));
        }
        if let Some(busy) = busy_in(&games, &game, managed.name.as_str()) {
            return Err(Error::refused("Game", managed.name.as_str(), format!("{busy} already")));
        }
        games.push(RunningGame {
            game: game.clone(),
            phase: Phase::Preparing,
            profile: None,
            modded: false,
            mounting: None,
            tool: None,
            arrived: None,
            search: false,
            since: SystemTime::now(),
            app_id,
            own: false,
        });
        let exe = managed.plugin().map(|p| p.game().exe);
        let index = managed
            .plugin()
            .and_then(stroma_game_api::GamePlugin::plugin_files)
            .map(|_| managed.setup.generated_dir().join(folder_dll::LAUNCH_INDEX));
        Ok(Self { game, log: session_log(managed), exe, app_id, index, search: false, started: false })
    }

    /// Marks it as a start of the search for the faulty mod, or not (`is_search`).
    pub fn of_search(mut self, is_search: bool) -> Self {
        self.search = is_search;
        self
    }

    /// Starts the game itself, or the `tool` seeing its mods (`run`), with the mods of `profile` (None: without mods), and follows its
    /// process until it has ended. A program that starts the game and ends (SKSE's loader) is followed by the game.
    ///
    /// # Errors
    /// It can't be started.
    pub fn start_exe(
        mut self,
        app: &tauri::AppHandle,
        data: UserData,
        profile: Option<&str>,
        tool: Option<Tool>,
        run: impl FnOnce() -> Result<Process>,
    ) -> Result<()> {
        self.begin(app, profile, true)?;
        if let Some(g) = games().iter_mut().find(|g| g.game == self.game) {
            g.tool = tool.as_ref().map(|t| t.name.clone());
        }
        let index = self.index.as_deref().filter(|_| !self.search);
        let given = index.zip(profile).and_then(|(index, profile)| Given::note(index, profile));
        let process = run()?;
        self.started = true;
        let what = tool.as_ref().map_or_else(|| self.game.clone(), |t| format!("{}: tool {}", self.game, t.name));
        log::info!("{what}: started (process {})", process.pid);
        tell(app);
        let (app, game, profile) = (app.clone(), self.game.clone(), profile.unwrap_or_default().to_owned());
        let exe = self.exe.and_then(|exe| Path::new(exe).file_name());
        let mut started = Instant::now();
        watch_arrival(&app, &game, None);
        std::thread::spawn(move || {
            let mut process = process;
            let mut code = process.wait();
            while let Some(next) = exe.and_then(|exe| process.started(exe)) {
                log::info!("{what}: its program ended ({code:?}); the game it started is process {}", next.pid);
                started = Instant::now();
                process = next;
                code = process.wait();
            }
            let code = match code {
                Ok(code) => {
                    log::info!("{what}: ended (exit code {code:#x})");
                    Some((code, started.elapsed()))
                }
                Err(e) => {
                    log::warn!("{what}: its process can't be followed: {e}");
                    None
                }
            };
            let over = games().iter().find(|g| g.game == game).map(|g| g.over(code));
            games().retain(|g| g.game != game);
            ended(&app, &data, &game, over, tool.map(|t| (t, profile)), given);
            tell(&app);
        });
        Ok(())
    }

    /// Asks Steam to start the game, with the mods of `profile` (None: without mods).
    ///
    /// # Errors
    /// Windows can't hand Steam the link.
    pub fn start(mut self, app: &tauri::AppHandle, profile: Option<&str>) -> Result<()> {
        self.begin(app, profile, false)?;
        let link = format!("steam://run/{}", self.app_id);
        let window = app.get_webview_window("main").ok_or_else(|| Error::not_found("window", "main"))?;
        crate::desktop::open_file(&window, link.as_ref()).map_err(crate::error::io("open", &link))?;
        self.started = true;
        log::info!("{}: Steam asked to start it ({link})", self.game);
        tell(app);
        Ok(())
    }

    /// Notes what is about to start, and follows its session log when it plays mods. `own`: Stroma starts its process.
    fn begin(&self, app: &tauri::AppHandle, profile: Option<&str>, own: bool) -> Result<()> {
        if profile.is_some() {
            // (the last run's, a start outside Stroma's too, kept once: what went wrong in it can still be read)
            let _ = std::fs::rename(&self.log, self.log.with_file_name(folder_dll::PREVIOUS_LOG));
        }
        // (in the list first: Steam may say it runs at once)
        if let Some(g) = games().iter_mut().find(|g| g.game == self.game) {
            if g.phase == Phase::Running {
                return Err(Error::refused("Game", &self.game, "it was started outside Stroma meanwhile"));
            }
            g.phase = if own { Phase::Running } else { Phase::Starting };
            g.own = own;
            g.profile = profile.map(str::to_owned);
            g.modded = profile.is_some();
            g.search = self.search;
            g.since = SystemTime::now();
        }
        if profile.is_some() {
            follow_mounting(app, &self.game, &self.log);
        }
        Ok(())
    }
}

impl Drop for Launching {
    fn drop(&mut self) {
        if !self.started {
            stop_following(&self.game);
            games().retain(|g| g.game != self.game || (g.phase == Phase::Running && !g.own));
        }
    }
}

fn session_log(game: &ManagedGame) -> PathBuf {
    game.setup.generated_dir().join(folder_dll::LOG)
}

/// Follows how far the mods of `game` are in it, from its session log `path`, until they are all in.
fn follow_mounting(app: &tauri::AppHandle, game: &str, path: &Path) {
    let look = {
        let (app, id, log) = (app.clone(), game.to_owned(), path.to_owned());
        move || {
            let Some(since) = games().iter().find(|g| g.game == id).map(|g| g.since) else { return };
            // (an earlier run's log is still there when nothing of Stroma's was in this one to clear it)
            if !std::fs::metadata(&log).and_then(|m| m.modified()).is_ok_and(|at| at >= since) {
                return;
            }
            let Ok(text) = std::fs::read_to_string(&log) else { return };
            let now = Mounting::read(&text);
            let arrived = stroma_vfs::access::arrived(&text);
            let over = now.as_ref().is_some_and(|m| m.over);
            let changed = games().iter_mut().find(|g| g.game == id).is_some_and(|g| {
                // (nothing said: what is known already stays)
                let news = arrived.is_some() && g.arrived != arrived;
                if news {
                    g.arrived = arrived;
                }
                std::mem::replace(&mut g.mounting, now.clone()) != now || news
            });
            if changed {
                tell(&app);
            }
            if over {
                stop_following(&id);
            }
        }
    };
    let watch = match settings::watch(path, look.clone()) {
        Ok(watch) => watch,
        Err(e) => return log::warn!("{game}: how far its mods are can't be followed: {e}"),
    };
    watches().push((game.to_owned(), watch));
    look(); // (what it said before the watch was on)
}

/// Looks whether the mods come into `game` once it runs: Stroma's file system writes its first line before the program's
/// own code runs, so one that goes on without it plays without its mods. `exe`: the game's, which a launcher of its own
/// may start much later (None: what runs is the program itself).
fn watch_arrival(app: &tauri::AppHandle, game: &str, exe: Option<PathBuf>) {
    const LOOK: Duration = Duration::from_secs(2);
    /// So many looks in a row at a running program without a line of the log.
    const ENOUGH: usize = 5;
    let (app, game) = (app.clone(), game.to_owned());
    let Some(since) = games().iter().find(|g| g.game == game && g.modded).map(|g| g.since) else { return };
    std::thread::spawn(move || {
        let mut runs = 0;
        while runs < ENOUGH {
            std::thread::sleep(LOOK);
            let waits = games().iter().any(|g| g.game == game && g.since == since && g.arrived.is_none());
            if !waits {
                return;
            }
            runs = if exe.as_deref().is_none_or(crate::desktop::exe_runs) { runs + 1 } else { 0 };
        }
        let mut games = games();
        let Some(g) = games.iter_mut().find(|g| g.game == game && g.since == since && g.arrived.is_none()) else {
            return;
        };
        g.arrived = Some(false);
        drop(games);
        log::warn!("{game}: it runs, but its mods didn't come in: nothing of Stroma's is in it");
        tell(&app);
    });
}

/// The exe of the installed game `managed`.
fn exe_of(managed: &ManagedGame, app_id: u32) -> Option<PathBuf> {
    let folder = crate::games::steam::installed_apps().into_iter().find(|a| a.app_id == app_id)?.folder;
    Some(folder.join(managed.plugin()?.game().exe))
}

fn stop_following(game: &str) {
    let over: Vec<_> = {
        let mut watches = watches();
        let (over, on) = std::mem::take(&mut *watches).into_iter().partition(|(of, _)| of == game);
        *watches = on;
        over
    };
    // (a watch can't be ended from its own call)
    std::thread::spawn(move || drop(over));
}

fn watches() -> MutexGuard<'static, Vec<(String, Watch)>> {
    WATCHES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Stops waiting for Steam to start `game` (a launch cancelled in Steam's own dialogs never says so). One Steam starts
/// after all runs its default profile. Whether it was still starting.
pub fn stop_waiting(app: &tauri::AppHandle, data: &UserData, game: &str) -> bool {
    let waiting = {
        let mut games = games();
        let before = games.len();
        games.retain(|g| !(g.game == game && g.phase == Phase::Starting));
        games.len() < before
    };
    if waiting {
        log::info!("{game}: no longer waiting for Steam to start it");
        ended(app, data, game, None, None, None);
        tell(app);
    }
    waiting
}

/// Follows Steam's list of running games for the rest of the run, on a thread of its own.
pub fn watch(app: &tauri::AppHandle, data: UserData) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut first = true;
        let watched = steam::each_change(steam::APPS, |running| {
            if first {
                settle(&data, running);
            }
            follow(&app, &data, running, std::mem::take(&mut first));
        });
        if let Err(e) = watched {
            log::warn!("Steam's running games can't be followed: {e}");
        }
    });
}

/// At Stroma's start: games that aren't running get their default profile back (Stroma was closed while one ran), and
/// the folder DLL as the player wants it (#75: back after a Play Vanilla run).
/// A game Steam still calls running although no process of it is left (Steam was ended by force) isn't.
fn settle(data: &UserData, running: &mut Vec<u32>) {
    let installed = crate::games::steam::installed_apps();
    for game in crate::games::all(data) {
        let Some(app_id) = game.steam_app_id() else { continue };
        if crate::games::is_settling(&game.id.to_string()) {
            continue; // (done with it, once it is known which of its two folders stays)
        }
        let exe = installed.iter().find(|a| a.app_id == app_id).zip(game.plugin());
        let exe = exe.map(|(app, plugin)| app.folder.join(plugin.game().exe));
        if running.contains(&app_id) && exe.is_some_and(|exe| !crate::desktop::exe_runs(&exe)) {
            log::info!("{}: Steam calls it running, but no process of it is there", game.name);
            running.retain(|id| *id != app_id);
        }
        if !running.contains(&app_id) {
            // (it ended while Stroma was closed: what was started since then played the same mods, nobody changed them)
            if let Some(plugin) = game.plugin() {
                save_notes::end(&game.setup, plugin);
            }
            let folder = installed.iter().find(|a| a.app_id == app_id).map(|a| a.folder.as_path());
            if let Err(e) = folder_dll::follow_at_start(data, &game, folder) {
                log::warn!("{}: its next start may not play its default profile: {e}", game.name);
            }
        }
    }
}

/// Brings the list in line with the apps Steam says are `running`. `before`: they ran before Stroma was started, nobody
/// knows since when.
fn follow(app: &tauri::AppHandle, data: &UserData, running: &[u32], before: bool) {
    /// Steam says it a moment after the game's own first steps.
    const LATE: Duration = Duration::from_secs(30);
    let mut changed = false;
    let mut over = Vec::new();
    let mut known = Vec::new();
    let mut mounting = Vec::new();
    let mut arriving = Vec::new();
    games().retain_mut(|g| {
        known.push(g.app_id);
        match (g.phase, running.contains(&g.app_id)) {
            (Phase::Preparing | Phase::Starting, true) => {
                log::info!("{}: running", g.game);
                g.phase = Phase::Running;
                changed = true;
                arriving.push((g.game.clone(), g.app_id));
                true
            }
            (Phase::Running, false) if !g.own => {
                over.push((g.game.clone(), g.over(None)));
                changed = true;
                false
            }
            _ => true,
        }
    });
    if running.iter().any(|id| !known.contains(id)) {
        for game in crate::games::all(data) {
            let Some(app_id) = game.steam_app_id().filter(|id| running.contains(id) && !known.contains(id)) else {
                continue;
            };
            let plays = folder_dll::plays(&game.setup, game.plugin());
            let profile = (plays == Some(Plays::Default)).then(|| game.default_profile().to_owned());
            let modded = plays.is_some_and(|p| p != Plays::Vanilla);
            let gone = modded && !folder_dll::in_place(&game.setup);
            if gone {
                log::warn!("{}: Stroma's file is gone from its folder, so it runs without its mods", game.name);
            }
            log::info!("{}: started outside Stroma, plays {plays:?} (profile {profile:?})", game.name);
            let since = if before { SystemTime::UNIX_EPOCH } else { SystemTime::now() - LATE };
            if !before {
                note_outside(&game, if gone { Some(Plays::Vanilla) } else { plays }, since);
            }
            games().push(RunningGame {
                game: game.id.to_string(),
                phase: Phase::Running,
                profile,
                modded,
                mounting: None,
                tool: None,
                arrived: gone.then_some(false),
                search: false,
                since,
                app_id,
                own: false,
            });
            if modded && !gone {
                mounting.push((game.id.to_string(), session_log(&game)));
                if !before {
                    arriving.push((game.id.to_string(), app_id));
                }
            }
            changed = true;
        }
    }
    for (game, over) in over {
        log::info!("{game}: ended");
        ended(app, data, &game, Some(over), None, None);
    }
    if changed {
        tell(app);
    }
    for (game, log) in mounting {
        follow_mounting(app, &game, &log);
    }
    for (game, app_id) in arriving {
        let exe = ManagedGame::open(data, &game).ok().and_then(|managed| exe_of(&managed, app_id));
        // (which file it is isn't known: nothing is said then)
        if let Some(exe) = exe {
            watch_arrival(app, &game, Some(exe));
        }
    }
}

fn default_order(game: &ManagedGame) -> Result<LoadOrder> {
    let profile = game.setup.existing_profile(game.default_profile())?;
    Ok(game.setup.load_order(&profile)?.0)
}

/// Notes the mods that a game started outside Stroma plays with (`plays`), for the saves it makes: the default profile's,
/// or none.
fn note_outside(game: &ManagedGame, plays: Option<Plays>, since: SystemTime) {
    let since = crate::clock::secs(since);
    match plays {
        Some(Plays::Default) => match default_order(game) {
            Ok(order) => {
                save_copies::before_quietly(game, Some(&order));
                return save_notes::begin(&game.setup, Some(&order), since);
            }
            Err(e) => log::warn!("{}: the mods it plays with can't be told: {e}", game.name),
        },
        Some(Plays::Vanilla) => {
            save_copies::before_quietly(game, None);
            return save_notes::begin(&game.setup, None, since);
        }
        _ => {}
    }
    save_notes::forget_run(&game.setup);
}

/// A game's run, or a `tool`'s, is over (none: Stroma stopped waiting for it): its session (files put into its
/// folder) ends, and its next start is the default profile's.
///
/// `tool` comes with the profile it ran with; `given` is the plugin list the run was given.
fn ended(
    app: &tauri::AppHandle,
    data: &UserData,
    game: &str,
    over: Option<Over>,
    mut tool: Option<(Tool, String)>,
    given: Option<Given>,
) {
    stop_following(game);
    // (first: nothing may be made ready for the game with it)
    let output_mod = tool.as_ref().and_then(|(tool, _)| tool.output.clone());
    let makes = tool.as_ref().and_then(|(tool, _)| tool.makes.clone());
    let made_with = tool.as_mut().and_then(|(tool, _)| tool.made_with.take());
    let own = tool.as_mut().and_then(|(tool, _)| tool.own.take());
    let (tool, written) = match tool {
        Some((mut tool, profile)) => {
            let list = tool.order_file.take().and_then(|before| {
                before.take().unwrap_or_else(|e| {
                    log::error!("{game}: the order {} wrote can't be taken out: {e}", tool.name);
                    None
                })
            });
            (Some(tool.name.clone()), list.map(|list| (tool, profile, list)))
        }
        None => (None, None),
    };
    let managed = match open_as_played(data, game, over.as_ref().and_then(|over| over.profile.as_deref())) {
        Ok(managed) => managed,
        Err(e) => return log::warn!("{game}: ended, but can't be opened: {e}"),
    };
    // (none: it was started by an earlier run of Stroma)
    let given = given.or_else(|| over.as_ref().and_then(|_| given_before(&managed)));
    // (what it was given stays noted until its changes are in the profile: `plugins_taken_over`)
    let plugins = given.and_then(|given| match given.rewritten() {
        Ok(None) => {
            given.done();
            None
        }
        _ => plugins_changed(game, &given),
    });
    if tool.is_none() {
        note_saves(&managed, over.as_ref());
    }
    play_default(data, &managed);
    managed.keep_index_current(); // (its changes during the run waited)
    let mut loader = if over.is_some() { loader_said(&managed) } else { Vec::new() };
    if let Some(over) = over.as_ref().filter(|_| tool.is_none()) {
        loader.extend(switched_off(&managed, over));
    }
    let (ended, error) = match crate::session::end(&managed.setup) {
        Ok(ended) => (ended, None),
        Err(e) => {
            log::error!("{}: ending the session: {e}", managed.name);
            (None, Some(e.to_string()))
        }
    };
    let order = written.and_then(|(tool, profile, list)| tool_order(&managed, &tool, profile, &list));
    // (what the session took out of the game's folder is this run's too, whatever its date)
    let mut output = ended.as_ref().map_or_default(|e| e.output.clone());
    let (mut made, mut made_without) = (0, None);
    if let Some(over) = over.as_ref().filter(|over| over.since > SystemTime::UNIX_EPOCH) {
        let into = output_mod.as_ref().map_or_else(|| managed.setup.output_dir(), |m| managed.setup.mods_dir().join(m));
        match crate::library::mod_files::written_since(&into, over.since) {
            Ok(written) => output.extend(written),
            Err(e) => log::warn!("{}: what it wrote can't be listed: {e}", managed.name),
        }
        output.sort_unstable();
        output.dedup();
        if let Some(makes) = &makes {
            let files = crate::library::mod_files::written_since(&makes.folder, over.since).unwrap_or_default();
            made = files.len();
            made_without = makes.last.clone().filter(|last| !files.iter().any(|f| f.eq_ignore_ascii_case(last)));
            log::info!("{}: {made} files made in {}", managed.name, makes.folder.display());
            if makes.anew {
                makes.run_ended(made > 0 && made_without.is_none());
            }
        }
        for path in &output {
            log::info!("{}: written: {path}", managed.name);
        }
    }
    if let (Some(made_with), Some(tool)) = (&made_with, &tool) {
        let whole = made > 0 && made_without.is_none();
        if let Err(e) = note_made_with(&managed, tool, made_with, output_mod.as_ref(), own.as_deref(), &output, whole) {
            log::warn!("{}: what {tool} worked with isn't noted: {e}", managed.name);
        }
    }
    let crash = over.as_ref().filter(|over| tool.is_none() && over.since > SystemTime::UNIX_EPOCH);
    let crash =
        crash.and_then(|over| crate::crash::of_run(&managed, over.profile.as_deref()?, over.search, over.since));
    let search = over.as_ref().is_some_and(|over| over.search);
    let ended = GameEnded {
        crash,
        game: game.to_owned(),
        profile: over.as_ref().and_then(|over| over.profile.clone()),
        ended,
        error,
        loader,
        tool,
        without_mods: over.as_ref().is_some_and(|over| over.arrived == Some(false)),
        failed: over.and_then(|over| over.ended).and_then(|(code, after)| failed_at_once(code, after)),
        output,
        output_mod: output_mod.map(|m| m.to_string()),
        made,
        made_without,
        order,
        plugins,
        search,
    };
    if let Err(e) = app.emit("game-ended", ended) {
        log::warn!("game-ended: {e}");
    }
}

/// Notes which mods the saves of the run that is `over` were made with.
fn note_saves(managed: &ManagedGame, over: Option<&Over>) {
    if over.is_some_and(|over| over.arrived == Some(false)) {
        return save_notes::forget_run(&managed.setup); // (its mods weren't in it)
    }
    if let Some(plugin) = managed.plugin() {
        save_notes::end(&managed.setup, plugin);
    }
}

/// Notes in what `tool` made which mods it worked with: in the mod `into` that it `wrote` files to, or, when its own folder
/// has a `whole` one now, for the mod which that becomes. Settings it keeps in its `own` folder are nothing it made.
fn note_made_with(
    managed: &ManagedGame,
    tool: &str,
    made_with: &MadeWith,
    into: Option<&FolderName>,
    own: Option<&str>,
    wrote: &[String],
    whole: bool,
) -> Result<()> {
    if whole {
        return made_with.wait(&managed.setup, tool);
    }
    let is_own = |path: &str| {
        let own = own.map(|own| format!("{own}\\").to_lowercase());
        own.is_some_and(|own| path.to_lowercase().starts_with(&own))
    };
    match into {
        Some(into) if wrote.iter().any(|path| !is_own(path)) => {
            managed.setup.edit_mod_info(into.as_str(), |info| info.made_with = Some(made_with.clone()))
        }
        _ => Ok(()),
    }
}

/// The game `game` on the profile it `played` (none: not known), whose Game Output has what it wrote.
fn open_as_played(data: &UserData, game: &str, played: Option<&str>) -> crate::error::Result<ManagedGame> {
    let mut managed = ManagedGame::open(data, game)?;
    if let Some(Err(e)) = played.map(|played| managed.show_profile(played)) {
        log::warn!("{game}: the profile it played isn't there any more: {e}");
    }
    Ok(managed)
}

/// The plugin list the last run was given, when nobody saw that run's end.
fn given_before(managed: &ManagedGame) -> Option<Given> {
    managed.plugin().and_then(stroma_game_api::GamePlugin::plugin_files)?;
    Given::left(&managed.setup.generated_dir().join(folder_dll::LAUNCH_INDEX))
}

fn plugins_changed(game: &str, given: &Given) -> Option<RunPlugins> {
    let changed = given.rewritten().unwrap_or_else(|e| {
        log::warn!("{game}: what the run changed in the plugin list isn't taken over: {e}");
        None
    });
    changed.map(|changed| RunPlugins { profile: given.profile.clone(), changed })
}

/// What a run `changed` in the plugin list is in `profile` now.
pub fn plugins_taken_over(managed: &ManagedGame, profile: &str, changed: &crate::plugin_files::Rewritten) {
    if let Some(mut given) = given_before(managed).filter(|given| crate::files::same_name(&given.profile, profile)) {
        given.taken_over(changed);
    }
}

/// What runs that ended while Stroma was closed changed in their games' plugin lists, by the game's id. A game that still
/// runs is left out: its end says it.
pub fn plugins_left(data: &UserData) -> Vec<(String, RunPlugins)> {
    let mut left = Vec::new();
    for game in crate::games::all(data) {
        let id = game.id.to_string();
        let Some(given) = given_before(&game) else { continue };
        let runs = is_running(&id)
            || game.steam_app_id().and_then(|app| exe_of(&game, app)).is_some_and(|exe| crate::desktop::exe_runs(&exe));
        let there =
            game.setup.profile_names().is_ok_and(|names| names.iter().any(|name| name.as_str() == given.profile));
        if runs || !there {
            continue;
        }
        if let Some(changed) = plugins_changed(&id, &given) {
            log::info!("{id}: its plugin list was changed while Stroma was closed");
            left.push((id, changed));
        }
    }
    left
}

/// What is wrong with a program that ended with `code` right after its start; None for one that ran a while (many games
/// end with an odd code after a normal evening) or ended well.
fn failed_at_once(code: u32, after: Duration) -> Option<String> {
    const AT_ONCE: Duration = Duration::from_secs(10);
    if code == 0 || after > AT_ONCE {
        return None;
    }
    let why = match code {
        0xC000_0135 => "a file it needs is missing",
        0xC000_0139 => "a file it needs is of another version",
        0xC000_007B => "a file it needs is damaged, or for another kind of Windows",
        0xC000_0142 => "a file it needs couldn't start",
        0xC000_0005 | 0xC000_0409 => "it crashed",
        ..0x1_0000 => return Some(format!("exit code {code}")),
        _ => return Some(format!("{code:#X}").replace("0X", "0x")),
    };
    Some(format!("{why}, 0x{code:X}"))
}

/// What the archives' order `tool` wrote (`list`) would change; None when nothing, or it can't be told.
fn tool_order(managed: &ManagedGame, tool: &Tool, profile: String, list: &[u8]) -> Option<ToolOrder> {
    let what = format!("{}: the archives' order {} wrote", managed.name, tool.name);
    let found = managed.setup.load_order(&FolderName::new(&profile).ok()?).and_then(|(order, _)| {
        managed
            .plugin()
            .map_or(Ok(None), |plugin| crate::tool_order::proposal(&managed.setup, &order, &tool.folder, plugin, list))
    });
    match found {
        Ok(Some(proposal)) => {
            log::info!("{what} was taken out: it would change who wins, so the user is asked");
            Some(ToolOrder { profile, proposal })
        }
        Ok(None) => {
            log::info!("{what} was taken out: it changes nothing");
            None
        }
        Err(e) => {
            log::warn!("{what} was taken out; what it would change can't be told: {e}");
            None
        }
    }
}

/// What the game plugin's loader wrote into the last run's session log: all of it into Stroma's log, what it couldn't
/// do returned.
fn loader_said(game: &ManagedGame) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(session_log(game)) else { return Vec::new() };
    let mut failed = Vec::new();
    for event in stroma_vfs::access::read(&text) {
        match event {
            Event::Loader { ok: true, text } => log::info!("{}: the loader {text}", game.name),
            Event::Loader { ok: false, text } if !failed.contains(&text) => {
                log::error!("{}: the loader: {text}", game.name);
                failed.push(text);
            }
            _ => {}
        }
    }
    failed
}

/// What the game says of mods it didn't use in the run `over`: it switched them off in its own list
/// ([`stroma_game_api::ModOrder`]), the copy of it the run was given.
fn switched_off(game: &ManagedGame, over: &Over) -> Option<String> {
    let list = game.plugin()?.mod_order()?;
    let dir = game.setup.generated_dir();
    let name = list.list.rsplit('\\').next()?;
    // (one for a start from Stroma, one for others)
    let given = [folder_dll::LAUNCH_INDEX, crate::session::INDEX]
        .map(|index| dir.join(index.replace(crate::session::INDEX, name)));
    let written = |path: &PathBuf| std::fs::metadata(path).and_then(|facts| facts.modified()).ok();
    let given = given.into_iter().filter(|path| written(path).is_some_and(|at| at >= over.since));
    let mut folders = (list.off)(&std::fs::read(given.max_by_key(written)?).ok()?);
    // (those the user has in the game's folder and switched off themself)
    let users = crate::profile_folders::real(list.list).into_iter().find_map(|real| std::fs::read(real).ok());
    let users = users.map_or_default(|users| (list.off)(&users));
    let is_the_users = |folder: &String| users.iter().any(|own| own.eq_ignore_ascii_case(folder));
    let profile = crate::files::FolderName::new(over.profile.as_deref()?).ok()?;
    let order = game.setup.saved_load_order(&profile).ok()?;
    let on: Vec<&str> = order
        .entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Mod { name, enabled: true, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    let owner = |folder: &String| {
        on.iter().find(|name| game.setup.mods_dir().join(name).join(folder).is_dir()).map(|name| (*name).to_owned())
    };
    folders.retain(|folder| owner(folder).is_some() || !is_the_users(folder));
    let mut mods: Vec<String> = Vec::new();
    for folder in &folders {
        // (one in a mod's part: by its own name)
        let name = owner(folder).or_else(|| Some(folder.rsplit_once('\\')?.1.to_owned()));
        mods.extend(name.filter(|name| !mods.contains(name)));
    }
    let said = said_switched_off(&mods)?;
    log::warn!("{}: the game switched mods off: {}", game.name, mods.join(", "));
    Some(said)
}

fn said_switched_off(mods: &[String]) -> Option<String> {
    const SHOWN: usize = 5;
    let quoted: Vec<String> = mods.iter().take(SHOWN).map(|name| format!("'{name}'")).collect();
    let more = mods.len().saturating_sub(SHOWN);
    let names = match (&quoted[..], more) {
        ([], _) => return None,
        ([one], _) => {
            return Some(format!(
                "it turned {one} off, as the mod's scripts don't work with this version of the game or with the other \
                 mods. Look for an update of it"
            ))
        }
        ([first @ .., last], 0) => format!("{} and {last}", first.join(", ")),
        (shown, more) => format!("{} and {more} more", shown.join(", ")),
    };
    Some(format!(
        "it turned {} mods off, as scripts don't work with this version of the game or with each other: {names}. Often one \
         mod made for an earlier version takes the others along. Look for updates, the oldest mod first",
        mods.len()
    ))
}

/// After a run, or a launch that failed on its way, the game's next start outside Stroma plays its default profile, or nothing of Stroma's when the player
/// wants that (`folder_dll::follow`), as they want it by now: it may have been switched since `game` was opened.
pub fn play_default(data: &UserData, game: &ManagedGame) {
    let now = match ManagedGame::open(data, &game.id.to_string()) {
        Err(_) if !game.setup.dir.join(crate::games::GAME_FILE).exists() => return, // (no longer Stroma's)
        now => now,                                                                 // (can't be read: as it was)
    };
    if let Err(e) = folder_dll::follow(data, now.as_ref().unwrap_or(game), None) {
        log::warn!("{}: its next start may not play its default profile: {e}", game.name);
    }
}

/// Steam's own record of its running games.
#[allow(unsafe_code)] // (the registry's change notice)
mod steam {
    use std::io;

    use windows::Win32::System::Registry::{
        RegNotifyChangeKeyValue, HKEY, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME,
    };
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
    use winreg::enums::{HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ};
    use winreg::RegKey;

    /// Where Steam notes each app, under the user's registry.
    pub const APPS: &str = r"Software\Valve\Steam\Apps";

    /// Hands `on_change` the app ids running now (noted under `apps`), then again after each change. Returns only on an error (Steam isn't
    /// installed).
    pub fn each_change(apps: &str, mut on_change: impl FnMut(&mut Vec<u32>)) -> io::Result<()> {
        let apps = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(apps, KEY_READ | KEY_NOTIFY)?;
        // SAFETY: an unnamed event that resets itself, kept for the rest of the run.
        let changed = unsafe { CreateEventW(None, false, false, None) }.map_err(io::Error::other)?;
        let mut last = None;
        loop {
            // (asked before reading, so a change while reading is told too)
            // SAFETY: the key is open and the event alive for as long as the loop runs, as the call asks.
            unsafe {
                RegNotifyChangeKeyValue(
                    HKEY(apps.raw_handle().cast()),
                    true,
                    REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET,
                    Some(changed),
                    true,
                )
                .ok()
                .map_err(io::Error::other)?;
            }
            let now = running(&apps);
            if last.as_ref() != Some(&now) {
                on_change(&mut now.clone());
                last = Some(now);
            }
            // SAFETY: as above.
            unsafe { WaitForSingleObject(changed, INFINITE) };
        }
    }

    /// Whether Steam notes `app` as running now.
    pub fn runs(app: u32) -> bool {
        let app = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(format!(r"{APPS}\{app}"), KEY_READ);
        app.and_then(|app| app.get_value::<u32, _>("Running")).is_ok_and(|running| running != 0)
    }

    /// The apps whose `Running` is set.
    fn running(apps: &RegKey) -> Vec<u32> {
        apps.enum_keys()
            .filter_map(Result::ok)
            .filter(|id| {
                apps.open_subkey(id)
                    .and_then(|app| app.get_value::<u32, _>("Running"))
                    .is_ok_and(|running| running != 0)
            })
            .filter_map(|id| id.parse().ok())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    /// The game keeps its session log open besides.
    #[test]
    fn each_line_told_in_the_session_log_is_noticed() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let path = tmp.path().join("Session.log");
        let (tell, told) = mpsc::channel();
        let watch = crate::user_data::settings::watch(&path, move || tell.send(()).unwrap_or_default());
        let _watch = watch.expect("(watched)");
        let _kept = std::fs::OpenOptions::new().create(true).append(true).open(&path).expect("(made)");
        for line in ["step\t0/2\t\n", "step\t1/2\t\n", "step\t2/2\t\n"] {
            stroma_vfs::access::tell(&path, line);
            told.recv_timeout(Duration::from_secs(5)).expect("told");
            while told.recv_timeout(Duration::from_millis(300)).is_ok() {}
        }
    }

    #[test]
    fn mods_the_game_switched_off_are_named() {
        let said =
            |names: &[&str]| super::said_switched_off(&names.iter().map(|&name| name.to_owned()).collect::<Vec<_>>());
        assert_eq!(said(&[]), None);
        assert!(said(&["A"]).unwrap().starts_with("it turned 'A' off, as "));
        assert!(
            said(&["A", "B", "C"]).unwrap().contains("turned 3 mods off, ")
                && said(&["A", "B", "C"]).unwrap().contains(": 'A', 'B' and 'C'. ")
        );
        let many = said(&["A", "B", "C", "D", "E", "F", "G"]).unwrap();
        assert!(many.contains(": 'A', 'B', 'C', 'D', 'E' and 2 more. "), "{many}");
    }

    #[test]
    fn what_can_wait_for_a_game_waits_until_it_ended_but_not_for_a_tool() {
        let run = |tool: Option<&str>| super::RunningGame {
            game: "lib/Waited For".into(),
            phase: super::Phase::Running,
            profile: None,
            modded: true,
            mounting: None,
            tool: tool.map(Into::into),
            arrived: None,
            search: false,
            since: std::time::SystemTime::UNIX_EPOCH,
            app_id: 0,
            own: false,
        };
        super::games().push(run(None));
        let (tell, told) = mpsc::channel();
        tauri::async_runtime::spawn(async move {
            super::none_playing().await;
            tell.send(()).unwrap_or_default();
        });
        assert!(told.recv_timeout(Duration::from_millis(200)).is_err(), "it runs");
        super::games().retain(|g| g.game != "lib/Waited For");
        super::games().push(run(Some("xEdit")));
        super::CHANGED.notify_waiters();
        told.recv_timeout(Duration::from_secs(5)).expect("only a tool runs");
        super::games().retain(|g| g.game != "lib/Waited For");
    }

    #[test]
    fn what_holds_a_game_is_said_by_name() {
        let run = |tool: Option<&str>| super::RunningGame {
            game: "lib/Alba".into(),
            phase: super::Phase::Running,
            profile: None,
            modded: true,
            mounting: None,
            tool: tool.map(Into::into),
            arrived: None,
            search: false,
            since: std::time::SystemTime::UNIX_EPOCH,
            app_id: 1,
            own: true,
        };
        assert_eq!(super::busy_in(&[], "lib/Alba", "Alba"), None);
        assert_eq!(super::busy_in(&[run(None)], "lib/Alba", "Alba").as_deref(), Some("Alba is running"));
        let tool = super::busy_in(&[run(Some("xEdit"))], "lib/Alba", "Alba");
        assert_eq!(tool.as_deref(), Some("xEdit is running with its mods"));
        assert_eq!(super::busy_in(&[run(None)], "lib/Other", "Other"), None);
    }

    #[test]
    fn an_error_right_after_the_start_is_said_and_no_other() {
        let said = |code, seconds| super::failed_at_once(code, Duration::from_secs(seconds));
        assert_eq!(said(0xC000_0135, 1).as_deref(), Some("a file it needs is missing, 0xC0000135"));
        assert_eq!(said(1, 1).as_deref(), Some("exit code 1"));
        assert_eq!(said(0xDEAD_BEEF, 1).as_deref(), Some("0xDEADBEEF"));
        assert_eq!((said(0, 1), said(1, 3600)), (None, None));
    }

    #[test]
    fn a_game_starting_and_ending_is_told() {
        // (a key of the test's own stands in for Steam's)
        let path = format!(r"Software\StromaTest-{}", std::process::id());
        let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let (apps, _) = user.create_subkey(&path).expect("(a key of its own)");
        let (game, _) = apps.create_subkey("100").expect("(made)");
        game.set_value("Running", &0u32).expect("(set)");
        let (tell, told) = mpsc::channel();
        std::thread::spawn({
            let path = path.clone();
            move || super::steam::each_change(&path, |running| drop(tell.send(running.clone())))
        });
        let next = || told.recv_timeout(Duration::from_secs(10)).expect("told");
        assert_eq!(next(), [0u32; 0]);
        game.set_value("Running", &1u32).expect("(set)");
        assert_eq!(next(), [100]);
        game.set_value("Name", &"a change that isn't one of these").expect("(set)");
        game.set_value("Running", &0u32).expect("(set)");
        assert_eq!(next(), [0u32; 0]);
        drop((game, apps));
        user.delete_subkey_all(&path).expect("(removed)");
    }
}
