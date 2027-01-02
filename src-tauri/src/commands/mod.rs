//! The commands the interface calls (`invoke("name", args)` in TypeScript), and the state they share. Each command
//! is thin: it calls the module that does the work and turns errors into messages the interface can show
//! ([`answer`]).
//!
//! The mod list commands work on a game's active profile and answer with the whole [`GameView`] afterwards, so the
//! interface always shows what is saved.
//!
//! One file per area of the interface (the sections commands.rs had until 0.29.0); what they share is here.

#![expect(clippy::needless_pass_by_value, reason = "Tauri hands commands their state and arguments by value")]

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;

use crate::desktop::DialogKind;
use crate::error::{Error, Result};
use crate::files::{Document, FolderName};
use crate::folder_dll::Plays;
use crate::games::steam::{self, SteamApp};
use crate::games::{self, Candidate, Game, ManagedGame};
use crate::library::check::{Judge, Look, Trouble};
use crate::library::fomod;
use crate::library::install::Staged;
use crate::library::layout::Layout;
use crate::library::load_order::{Choice, Entry, LoadOrder, SyncReport};
use crate::library::mod_info::{ModInfo, Part, Parts, PartsChoice as _, PartsKind};
use crate::nexus::lookup::Found;
use crate::nexus::{AccountView, Nexus};
use crate::question::Asker;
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
    /// What is being done to games' folders now, by the games' ids ([`AppState::work_on`], [`AppState::take_away`]).
    uses: Mutex<HashMap<String, Use>>,
    /// The changes that can be undone, by game and profile.
    histories: Mutex<HashMap<(String, String), crate::library::undo::History>>,
    /// What Stroma was started with for the interface (links, archives), until it takes them (`take_given`).
    given: Mutex<Given>,
}

/// What is being done to a game's folder.
enum Use {
    /// So many changes are at work in it.
    Changing(usize),
    /// It is being moved or removed.
    Going,
}

/// Why nothing else is done to a game meanwhile.
const GOING: &str = "it is being moved or removed";

/// A [`Use`] of a game's folder, over once dropped.
struct InUse<'a> {
    state: &'a AppState,
    id: String,
}

impl Drop for InUse<'_> {
    fn drop(&mut self) {
        let mut uses = lock(&self.state.uses);
        match uses.get_mut(&self.id) {
            Some(Use::Changing(n)) if *n > 1 => *n -= 1,
            _ => drop(uses.remove(&self.id)),
        }
    }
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

    /// Refused while `game` is on its way to another library.
    fn stays_put(&self, game: &ManagedGame) -> Result<()> {
        if matches!(lock(&self.uses).get(&game.id.to_string()), Some(Use::Going)) {
            return Err(Error::refused("game", game.name.as_str(), GOING));
        }
        Ok(())
    }

    /// Says that a change to `game` is at work until the answer is dropped, however long it takes (an install unpacks a
    /// big archive): its folder stays where it is.
    ///
    /// # Errors
    ///
    /// Refused while the folder is on its way ([`Self::take_away`]).
    fn work_on(&self, game: &ManagedGame) -> Result<InUse<'_>> {
        let id = game.id.to_string();
        match lock(&self.uses).entry(id.clone()).or_insert(Use::Changing(0)) {
            Use::Changing(n) => *n += 1,
            Use::Going => return Err(Error::refused("game", game.name.as_str(), GOING)),
        }
        Ok(InUse { state: self, id })
    }

    /// Says that `game`'s folder is being moved or removed until the answer is dropped: nobody changes, plays or
    /// downloads for it meanwhile, as what comes in after the folder was copied would go with the old one.
    ///
    /// # Errors
    ///
    /// Refused while the game (or a tool with its mods) runs, a change to it is at work or a mod is being downloaded for it.
    fn take_away(&self, game: &ManagedGame) -> Result<InUse<'_>> {
        let id = game.id.to_string();
        let refused = |why: &str| Err(Error::refused("game", game.name.as_str(), why));
        let mut uses = lock(&self.uses);
        match uses.get(&id) {
            Some(Use::Changing(_)) => return refused("its mods are being changed"),
            Some(Use::Going) => return refused(GOING),
            None => {}
        }
        if Cancellable::any(&format!("download:{id}:")) {
            return refused("a mod is being downloaded for it");
        }
        if let Some(busy) = crate::running::busy(&id, game.name.as_str()) {
            return refused(&busy);
        }
        uses.insert(id.clone(), Use::Going);
        Ok(InUse { state: self, id })
    }

    /// Takes `game`'s lock for this Stroma, unless it is handing over to the next one.
    fn take_lock(&self, data: &UserData, game: &ManagedGame) -> Result<crate::games::lock::GameLock> {
        if self.leaving.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(Error::refused("game", game.name.as_str(), "Stroma is restarting to update"));
        }
        self.stays_put(game)?;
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
            uses: Mutex::default(),
            histories: Mutex::default(),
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

    /// The managed game `id` (a library's id and the game's folder).
    fn game(&self, id: &str) -> Result<ManagedGame> {
        ManagedGame::open(self.user_data()?, id)
    }

    /// The game `id` worked on with `profile` (none: the main one), for what differs from profile to profile.
    fn game_on(&self, id: &str, profile: Option<&str>) -> Result<ManagedGame> {
        let mut game = self.game(id)?;
        if let Some(profile) = profile {
            game.show_profile(profile)?;
        }
        Ok(game)
    }

    pub(crate) fn settings(&self) -> MutexGuard<'_, Settings> {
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

// (each section takes what the commands share from here, with `use super::*`)
#[allow(clippy::wildcard_imports)]
mod archive_check;
#[allow(clippy::wildcard_imports)]
mod backups;
#[allow(clippy::wildcard_imports)]
mod browse;
#[allow(clippy::wildcard_imports)]
mod collections;
#[allow(clippy::wildcard_imports)]
mod data;
#[allow(clippy::wildcard_imports)]
mod downloads;
#[allow(clippy::wildcard_imports)]
mod explorer;
#[allow(clippy::wildcard_imports)]
mod fault_search;
#[allow(clippy::wildcard_imports)]
mod found;
#[allow(clippy::wildcard_imports)]
mod game_check;
#[allow(clippy::wildcard_imports)]
mod game_list;
#[allow(clippy::wildcard_imports)]
mod launch;
#[allow(clippy::wildcard_imports)]
mod mod_list;
#[allow(clippy::wildcard_imports)]
mod other_managers;
#[allow(clippy::wildcard_imports)]
mod output;
#[allow(clippy::wildcard_imports)]
mod plugin_list;
#[allow(clippy::wildcard_imports)]
mod report;
#[allow(clippy::wildcard_imports)]
mod requirements;
#[allow(clippy::wildcard_imports)]
mod reshade;
mod restore;
#[allow(clippy::wildcard_imports)]
mod shortcuts;
#[allow(clippy::wildcard_imports)]
mod storage_page;
#[allow(clippy::wildcard_imports)]
mod tools;
#[allow(clippy::wildcard_imports)]
mod updates;

pub use archive_check::*;
pub use backups::*;
pub use browse::*;
pub use collections::*;
pub use data::*;
pub use downloads::*;
pub use explorer::*;
pub use fault_search::*;
pub use found::*;
pub use game_check::*;
pub use game_list::*;
pub use launch::*;
pub use mod_list::*;
pub use other_managers::*;
pub use output::*;
pub use plugin_list::*;
pub use report::*;
pub use requirements::*;
pub use reshade::*;
pub use restore::*;
pub use shortcuts::*;
pub use storage_page::*;
pub use tools::*;
pub use updates::*;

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
    fn a_games_folder_goes_only_while_nothing_is_done_to_it() {
        use crate::games::tests::{id, setup, steam_app};
        let (tmp, data, library) = setup();
        let apps = [steam_app(&tmp, 1, "Test Game")];
        crate::games::add_steam_game_to(&data, &library, &apps, 1).unwrap();
        let game = ManagedGame::open(&data, &id(&library, "Test Game")).unwrap();
        let state = AppState::new(Ok(data.clone()));

        let (one, two) = (state.work_on(&game).unwrap(), state.work_on(&game).unwrap());
        drop(one);
        assert!(state.take_away(&game).is_err(), "(a change is still at work)");
        drop(two);

        let going = state.take_away(&game).unwrap();
        assert!(state.work_on(&game).is_err() && state.take_away(&game).is_err() && state.hold(&data, &game).is_err());
        drop(going);
        state.hold(&data, &game).unwrap();
        drop(state.work_on(&game).unwrap());

        let task = Cancellable::start(format!("download:{}:1", game.id));
        assert!(state.take_away(&game).is_err(), "(a mod is on its way)");
        drop(task);
        assert!(state.take_away(&game).is_ok());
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
                Entry::Mod { name: name("A"), enabled: true, choice: None },
                Entry::Separator { label: "S".into() },
                Entry::Mod { name: name("Gone"), enabled: false, choice: None },
                Entry::Mod { name: name("B"), enabled: false, choice: None },
            ],
            ..LoadOrder::default()
        };
        let report = SyncReport { missing: vec!["Gone".into()], ..SyncReport::default() };
        let notes = std::collections::BTreeMap::new();
        let views = entry_views(
            &order,
            &report,
            |n| match n.as_str() {
                "B" => Err(Error::Broken { path: "Mod.toml".into(), message: "expected a number".into() }),
                n => Ok(ModInfo { version: Some(format!("{n} 1.0")), ..ModInfo::default() }),
            },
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
                ("B", Some(3), None, false),
            ]
        );
        assert!(views[1].is_separator && views[1].enabled);
        assert!(views[0].broken_record.is_none());
        assert!(views[3].broken_record.as_deref().is_some_and(|why| why.contains("expected a number")));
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
