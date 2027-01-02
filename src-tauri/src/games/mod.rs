//! The games Stroma manages: finding them (Steam for now), adding one to the library, and where each is installed on
//! this PC.
//!
//! A managed game has a folder in a library (`crate::libraries`) named after it, holding its setup (`crate::library`)
//! and `Game.toml`: the store, the app id and the active profile, which travel with the library. Where the game is
//! installed is this PC's own, so it lives in the user data folder's `User\Games.toml`; on another PC the game is
//! found again through its store by app id. A game is known by its [`GameId`]: its library's id and its folder.
//!
//! [`ManagedGame`] is one game opened for work: its `Game.toml` read and its active profile checked. Everything that
//! changes a game's profiles goes through it, so `Game.toml` always names a profile that exists.
//!
//! - [`steam`]: Steam's libraries and installed games.
//! - [`vanilla`]: the check of a game's files against Steam's record; [`official`]: what is official beside it.
//! - [`vdf`]: Valve's text format, which Steam's files use.

pub mod fits;
pub mod lock;
pub mod official;
pub mod packed_marks;
pub mod steam;
pub mod taken_places;
pub mod update;
pub mod vanilla;
pub mod vdf;
pub mod version;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::files::{self, name_key, Document, FolderName};
use crate::libraries::{self, Library};
use crate::library::load_order::{LoadOrder, SyncReport};
use crate::library::{GameSetup, FIRST_PROFILE};
use crate::mover::{self, Move, Stands};
use crate::steam_options::{self, Steam};
use crate::user_data::UserData;
use steam::SteamApp;
use stroma_game_api::GamePlugin;

/// The game plugin for a Steam app, if Stroma has one (`crate::plugins`).
pub fn plugin_for(app_id: u32) -> Option<&'static dyn GamePlugin> {
    crate::plugins::for_steam(app_id)
}

/// Where a game comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Store {
    /// Steam: the app id is Steam's.
    Steam,
}

/// `Game.toml`'s name inside a game's folder.
pub const GAME_FILE: &str = "Game.toml";

/// `Game.toml`: the game's identity and state that travel with the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct GameFile {
    /// Where it comes from.
    pub store: Store,
    /// The store's id for it.
    pub app_id: u32,
    /// The profile in use.
    pub profile: String,
    /// Its name on Nexus Mods, looked up once (none: a plugin says it, or Nexus hasn't been asked or has no such game).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nexus_name: Option<String>,
    /// Nexus Mods' number for it, kept with the name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nexus_id: Option<u64>,
    /// The anti-cheat the player accepted the ban risk of (#59): not asked about again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anti_cheat_accepted: Option<String>,
    /// Whether a start outside Stroma plays the mods (#75: the folder DLL kept in the game's folder); none: not asked yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mods_outside_stroma: Option<bool>,
    /// The status bar's colour on the game's tabs, `#rrggbb` (#131); none: its artwork's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_bar_color: Option<String>,
}

impl GameFile {
    /// Its plugin, when Stroma has one.
    fn plugin(&self) -> Option<&'static dyn GamePlugin> {
        (self.store == Store::Steam).then(|| plugin_for(self.app_id)).flatten()
    }

    /// Its name on Nexus Mods: its plugin's, or else the one kept here.
    pub fn nexus_domain(&self) -> Option<&str> {
        self.plugin().map(|p| p.game().nexus_domain).or(self.nexus_name.as_deref())
    }
}

impl Document for GameFile {
    const HEADER: &'static str =
        "This game's identity and state. It travels with the library: where the game is installed on a
PC is kept in that PC's Stroma settings instead. Edit it while Stroma is closed.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("store", "The store it comes from: steam."),
        ("app-id", "The store's id for it (Steam: the number in its store page's address)."),
        ("profile", "The profile in use: the name of a folder in Profiles."),
        (
            "nexus-name",
            "The game on Nexus Mods, as its address names it (nexusmods.com/games/<name>). Stroma finds it by the game's
name; set it and nexus-id here when that found the wrong game.",
        ),
        ("nexus-id", "Nexus Mods' number for that game."),
        (
            "anti-cheat-accepted",
            "The anti-cheat whose ban risk was accepted for playing this game with mods: Stroma warns no more. Delete
the line to be warned again.",
        ),
        (
            "mods-outside-stroma",
            "Whether the game plays its mods when it is started outside Stroma (Steam, a shortcut, a launcher): true
keeps Stroma's small DLL in its folder, false takes it out. The game's right-click menu switches it (Mods Outside
Stroma).",
        ),
        (
            "status-bar-color",
            "The status bar's color while one of this game's tabs is open, as \"#rrggbb\". Without the line it comes from
the game's artwork. The game's tab in Settings sets it.",
        ),
    ];
}

/// `User\Games.toml`: where each managed game is installed on this PC, by its [`GameId`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ThisPc {
    #[serde(default)]
    games: BTreeMap<String, InstalledAt>,
    /// Whether a record changed since reading (so the file needs writing).
    #[serde(skip)]
    changed: bool,
}

/// One game's record in [`ThisPc`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct InstalledAt {
    install: PathBuf,
    /// The downloads folder the user chose for it on this PC (none: the game's own `Downloads\`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    downloads: Option<PathBuf>,
}

impl Document for ThisPc {
    const HEADER: &'static str =
        "Where the managed games are installed on this PC, each by its library's id and its folder there.
Stroma fills it in by asking each game's store, and again when a game moves.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("install", "The game's install folder (the one its store installs it to)."),
        (
            "downloads",
            "The folder its downloads are kept in on this PC, when not the game's own Downloads folder in its
library (left out: that one).",
        ),
    ];
}

impl ThisPc {
    fn load(data: &UserData) -> Self {
        Self::read_or_default(&data.games_file())
    }

    fn save_if_changed(&self, data: &UserData) -> Result<()> {
        if self.changed {
            self.write(&data.games_file())?;
        }
        Ok(())
    }

    /// Where `game` is installed: where the store has it (then recorded), as a launch goes there too, and an old folder often stays
    /// behind with some files when a game moves. The record is for a store that can't be read now.
    fn locate(&mut self, game: &str, from_store: Option<&SteamApp>) -> Option<PathBuf> {
        let recorded = self.games.get(game).map(|r| r.install.clone());
        if let Some(app) = from_store.filter(|app| app.folder.is_dir()) {
            if recorded.as_ref() != Some(&app.folder) {
                let how = if recorded.is_some() { "is in another folder now, says" } else { "found through" };
                log::info!("games: {game} {how} Steam");
                self.record(game, app.folder.clone());
            }
            return Some(app.folder.clone());
        }
        let there = recorded.filter(|folder| folder.is_dir());
        if there.is_none() {
            log::warn!("games: {game} isn't installed on this PC");
        }
        there
    }

    fn record(&mut self, game: &str, install: PathBuf) {
        let downloads = self.games.get(game).and_then(|r| r.downloads.clone());
        let at = InstalledAt { install, downloads };
        if self.games.get(game) != Some(&at) {
            self.games.insert(game.to_owned(), at);
            self.changed = true;
        }
    }
}

/// How a managed game is known: its library's id and its folder there (`<library id>/<folder>`, as the interface and
/// `Games.toml` name it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameId {
    /// Its library's id.
    pub library: String,
    /// Its folder in the library.
    pub folder: FolderName,
}

impl GameId {
    /// Reads `<library id>/<folder>`.
    pub fn parse(text: &str) -> Result<Self> {
        let (library, folder) = text.split_once('/').ok_or_else(|| Error::not_found("game", text))?;
        Ok(Self { library: library.to_owned(), folder: FolderName::new(folder)? })
    }
}

impl std::fmt::Display for GameId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.library, self.folder)
    }
}

/// A managed game as the interface sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    /// How it is known ([`GameId`] as text).
    pub id: String,
    /// Its folder name in its library (also its display name).
    pub name: String,
    /// Its library's folder.
    pub library: PathBuf,
    /// Where it comes from.
    pub store: Store,
    /// The store's id for it.
    pub app_id: u32,
    /// The profile in use.
    pub profile: String,
    /// Where it is installed on this PC, if found.
    pub install: Option<PathBuf>,
    /// The installed build, if the store says.
    pub build_id: Option<String>,
    /// Whether Stroma has a definition for it.
    pub supported: bool,
    /// Whether Stroma puts the scripts together that several of its mods change.
    pub merges_scripts: bool,
    /// Its name on Nexus Mods, when Stroma knows it ("Mod Manager Download" links name it).
    pub nexus_domain: Option<String>,
    /// Whether a start outside Stroma plays its mods (#75).
    pub outside: Outside,
    /// Whether that goes through its Launch Options in Steam ([`ManagedGame::is_through_steam`]).
    pub through_steam: bool,
    /// How its Launch Options in Steam are, when its mods need something there (`steam_options.rs`).
    pub steam_options: Option<steam_options::State>,
    /// The clean-ups' folders in `Found in Game Folder`, the newest first.
    pub found: Vec<String>,
    /// The status bar's colour the player picked for it, `#rrggbb`.
    pub color: Option<String>,
}

/// Whether it is a colour as `#rrggbb`.
fn is_color(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Whether a game plays its mods when it is started outside Stroma (#75; `folder_dll.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outside {
    /// Its plugin has no folder DLL for it, and Stroma doesn't start its exe either.
    Unsupported,
    /// It could; the player hasn't been asked yet.
    Unasked,
    /// It does.
    On,
    /// The player turned it off.
    Off,
}

/// An installed game that could be added, for the "Add a Game" list.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// The name it will get.
    pub name: String,
    /// Steam's app id.
    pub app_id: u32,
    /// Whether Stroma has a definition for it.
    pub supported: bool,
    /// Whether Stroma manages it already.
    pub managed: bool,
    /// Its name on Nexus Mods, for a game Stroma has a definition for ("Mod Manager Download" links name it).
    pub nexus_domain: Option<String>,
    /// The anti-cheat that may ban its players for mods (#59): its name, or "an anti-cheat" for a listed game.
    pub anti_cheat: Option<String>,
}

/// The folder name a Steam game gets: for a supported game its plugin's or its exe's own name, else Steam's (`The
/// Witcher 3: Wild Hunt` becomes `The Witcher 3 - Wild Hunt`).
pub fn name_for(app: &SteamApp) -> FolderName {
    let own = plugin_for(app.app_id).and_then(|p| {
        let called = p.called().map(str::to_owned);
        called.or_else(|| crate::desktop::exe_product_name(&app.folder.join(p.game().exe)))
    });
    let name = own.unwrap_or_else(|| app.name.clone());
    files::to_folder_name(&name, &format!("Steam app {}", app.app_id))
}

/// One managed game, opened: its `Game.toml` read and its active profile checked.
#[derive(Debug, Clone)]
pub struct ManagedGame {
    /// How it is known.
    pub id: GameId,
    /// Its folder name in its library.
    pub name: FolderName,
    /// Its setup (mods, profiles, ...).
    pub setup: GameSetup,
    file: GameFile,
    /// The active profile, as its folder is named.
    profile: FolderName,
}

/// How often each game's mods were asked to be made ready: an earlier asking does nothing once its turn comes.
static INDEX_TURNS: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());
/// Held while one game's mods are made ready.
static INDEX_WORK: Mutex<()> = Mutex::new(());
/// The threads making mods ready.
static INDEX_WORKS: Mutex<Vec<(ManagedGame, std::thread::JoinHandle<()>)>> = Mutex::new(Vec::new());
/// Held while those threads are waited for: who comes second waits for the same ones, which aren't in the list any more.
static INDEX_WAIT: Mutex<()> = Mutex::new(());
/// Held by what Stroma ends before it closes ([`before_closing`]).
static AT_WORK: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// Stroma closes only once the answer is dropped: a change the user made that takes a moment, and would be gone without a
/// word.
pub fn before_closing() -> std::sync::RwLockReadGuard<'static, ()> {
    AT_WORK.read().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Before Stroma closes: waits for what is at work ([`before_closing`]), then for the mods asked for
/// ([`index_is_current`]).
pub fn all_is_done() {
    drop(AT_WORK.write().unwrap_or_else(std::sync::PoisonError::into_inner));
    index_is_current();
}

/// Told when what a game's mods need of its store has changed with them ([`on_needs`]).
static ON_NEEDS: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();

/// Calls `f` from now on when what a start outside Stroma has to give a game has changed (`folder_dll::arguments`), which is
/// known only once its mods are ready.
pub fn on_needs(f: impl Fn() + Send + Sync + 'static) {
    let _ = ON_NEEDS.set(Box::new(f));
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Holds back the work on the mods asked for ([`ManagedGame::keep_index_current`]) while the answer is kept: a mod's folder is
/// to be moved or removed, and its files may be open. What was cut short is asked for again after.
#[must_use]
pub fn hold_index() -> HeldIndex {
    let _others_too = lock(&INDEX_WAIT);
    let works = std::mem::take(&mut *lock(&INDEX_WORKS));
    let games: Vec<ManagedGame> =
        works.iter().filter(|(_, work)| !work.is_finished()).map(|(game, _)| game.clone()).collect();
    for game in &games {
        *lock(&INDEX_TURNS).entry(game.id.to_string()).or_default() += 1;
    }
    for (_, work) in works {
        let _ = work.join();
    }
    HeldIndex(games)
}

/// See [`hold_index`].
pub struct HeldIndex(Vec<ManagedGame>);

impl Drop for HeldIndex {
    fn drop(&mut self) {
        for game in &self.0 {
            game.keep_index_current();
        }
    }
}

/// Waits until the mods asked for are ready ([`ManagedGame::keep_index_current`]): before Stroma closes, as a start outside it
/// plays them, and before a game's folder is moved or removed.
pub fn index_is_current() {
    let _others_too = lock(&INDEX_WAIT);
    let works = std::mem::take(&mut *lock(&INDEX_WORKS));
    for (_, work) in works {
        if work.join().is_err() {
            log::error!("getting the mods ready failed (the panic is above)");
        }
    }
}

impl ManagedGame {
    /// Its Steam app id, for a Steam game.
    pub fn steam_app_id(&self) -> Option<u32> {
        (self.file.store == Store::Steam).then_some(self.file.app_id)
    }

    /// The game's plugin, when Stroma has one: how its mods' archives are laid out, its names on Nexus Mods.
    pub fn plugin(&self) -> Option<&'static dyn GamePlugin> {
        self.file.plugin()
    }

    /// Whether files may be taken out of the game's folder: not where Stroma can't bring mods to the game itself yet,
    /// as the player would be left without any (#161).
    pub fn may_clean_folder(&self) -> Result<()> {
        match self.plugin() {
            Some(_) => Ok(()),
            None => Err(Error::refused(
                "Game",
                self.name.as_str(),
                "Stroma doesn't support it yet, so its folder stays as it is",
            )),
        }
    }

    /// The Nexus page of the mod `name`: its own, or that of a mod the plugin knows by a file (SKSE from its own site).
    pub fn page_of(&self, name: &str, info: &crate::library::mod_info::ModInfo) -> Option<u64> {
        let known = || {
            let dir = self.setup.mods_dir().join(name);
            let files = &self.plugin()?.needs()?.by_file;
            files.iter().find(|(file, _)| dir.join(file).is_file()).map(|(_, id)| *id)
        };
        info.nexus_id.or_else(known)
    }

    /// The game's name on Nexus Mods, when Stroma knows it.
    pub fn nexus_domain(&self) -> Option<&str> {
        self.file.nexus_domain()
    }

    /// Nexus Mods' number for the game, when Stroma knows it.
    pub fn nexus_game_id(&self) -> Option<u64> {
        self.plugin().map(|p| p.game().nexus_game_id).or(self.file.nexus_id)
    }

    /// The anti-cheat whose ban risk the player accepted for it (#59), if any.
    pub fn anti_cheat_accepted(&self) -> Option<&str> {
        self.file.anti_cheat_accepted.as_deref()
    }

    /// Keeps in `Game.toml` that the player accepted the ban risk of `what` (#59).
    pub fn accept_anti_cheat(&mut self, what: &str) -> Result<()> {
        log::info!("{}: the risk of {what} accepted for playing with mods", self.name);
        self.file.anti_cheat_accepted = Some(what.to_owned());
        self.file.write(&self.setup.dir.join(GAME_FILE))
    }

    /// Keeps which game it is on Nexus Mods in `Game.toml`.
    pub fn set_nexus_game(&mut self, found: crate::nexus::games::NexusGame) -> Result<()> {
        log::info!("{}: on Nexus Mods it is {} ({}, {})", self.name, found.name, found.domain, found.id);
        (self.file.nexus_name, self.file.nexus_id) = (Some(found.domain), Some(found.id));
        self.file.write(&self.setup.dir.join(GAME_FILE))
    }

    /// Opens the game `id` names (`<library id>/<folder>`), in its library wherever that is now.
    pub fn open(data: &UserData, id: &str) -> Result<Self> {
        let id = GameId::parse(id)?;
        let library = libraries::find(data, &id.library)?;
        Self::open_in(&library, id.folder)
    }

    /// Opens the game in `folder` of `library`. When `Game.toml` names a profile that isn't there (deleted or renamed
    /// outside Stroma), the first profile becomes active (a game without any gets a new one) and `Game.toml` says so.
    pub fn open_in(library: &Library, folder: FolderName) -> Result<Self> {
        let dir = library.dir.join(&folder);
        let file = GameFile::read(&dir.join(GAME_FILE))?.ok_or_else(|| Error::not_found("game", folder.as_str()))?;
        let setup = GameSetup::at(dir);
        let id = GameId { library: library.id.clone(), folder: folder.clone() };
        let name = folder;
        let mut game = match setup.existing_profile(&file.profile) {
            Ok(profile) => Self { id, name, setup: setup.with_profile(&profile), file, profile },
            Err(e @ (Error::NotFound { .. } | Error::InvalidName { .. })) => {
                setup.create_folders()?;
                let first = setup
                    .profile_names()?
                    .into_iter()
                    .next()
                    .ok_or_else(|| Error::not_found("profile", FIRST_PROFILE))?;
                log::warn!("{name}: {e}; using profile {first}");
                let mut game = Self { id, name, setup: setup.with_profile(&first), file, profile: first.clone() };
                game.set_main(&first)?;
                game
            }
            Err(e) => return Err(e),
        };
        if game.file.profile != game.profile.as_str() {
            // (Named with another case in Game.toml: written as the folder is named.)
            let main = game.profile.clone();
            game.set_main(&main)?;
        }
        Ok(game)
    }

    /// The active profile.
    pub fn profile(&self) -> &FolderName {
        &self.profile
    }

    /// The game's main (default) profile: the one Launch on Home and a start from Steam play. Only the user changes it,
    /// save where a game would be left without one ([`Self::open_in`]).
    pub fn default_profile(&self) -> &str {
        &self.file.profile
    }

    /// Gets the default profile's mods ready for the game's folder DLL, if it has one (`folder_dll::keep_current`). Not
    /// while the game runs: it may be reading them (`running.rs` does it once the game has ended). On a thread of its
    /// own, as merging mods takes a moment: one at a time, and only the last asked for a game ([`index_is_current`]
    /// waits for it).
    pub fn keep_index_current(&self) {
        let (id, name, setup) = (self.id.to_string(), self.name.clone(), self.setup.clone());
        let (profile, plugin) = (self.file.profile.clone(), self.plugin());
        let turn = {
            let mut turns = lock(&INDEX_TURNS);
            let turn = turns.entry(id.clone()).or_default();
            *turn += 1;
            *turn
        };
        let work = std::thread::spawn(move || {
            let _one_at_a_time = lock(&INDEX_WORK);
            if lock(&INDEX_TURNS).get(&id) != Some(&turn) || crate::running::is_running(&id) {
                return;
            }
            let Ok(profile) = setup.existing_profile(&profile) else { return };
            let setup = setup.with_profile(&profile); // (another one may be worked on)
            match setup.load_order(&profile) {
                Ok((now, _)) => {
                    // (a start outside Stroma plays the list as it was saved)
                    let order = setup.saved_beside(&profile, &now).unwrap_or(now);
                    // (asked for again: what this one makes would be old already; started meanwhile: the game reads them)
                    let wanted = |_: f32, _: &str| {
                        let is_last = lock(&INDEX_TURNS).get(&id) == Some(&turn);
                        if is_last && !crate::running::is_running(&id) {
                            Ok(())
                        } else {
                            Err(stroma_game_api::Error::Stopped)
                        }
                    };
                    let before = crate::folder_dll::arguments(&setup);
                    crate::folder_dll::keep_current(&setup, &order, &setup.profile_dir(&profile), plugin, &wanted);
                    if let Some(tell) = ON_NEEDS.get().filter(|_| crate::folder_dll::arguments(&setup) != before) {
                        tell();
                    }
                }
                Err(e) => log::warn!("{name}: the default profile's mod list can't be read: {e}"),
            }
        });
        let mut works = lock(&INDEX_WORKS);
        works.retain(|(_, w)| !w.is_finished());
        works.push((self.clone(), work));
    }

    /// Gets the default profile's mods ready before the folder DLL goes into the game's `folder` (#83): it would play what an
    /// earlier time left there, or nothing when the game was updated since.
    ///
    /// # Errors
    /// The default profile's mod list can't be read: the DLL would play an older one.
    pub fn make_index_ready(&self, folder: &Path) -> Result<()> {
        let _one_at_a_time = lock(&INDEX_WORK);
        let profile = self.setup.existing_profile(&self.file.profile)?;
        let (now, _) = self.setup.load_order(&profile)?;
        let order = self.setup.saved_beside(&profile, &now).unwrap_or(now);
        let dir = self.setup.profile_dir(&profile);
        crate::folder_dll::make_ready(&self.default_setup()?, &order, &dir, folder, self.plugin(), &|_, _| Ok(()));
        Ok(())
    }

    /// How the interface sees the game; finds where it is installed on the way ([`ThisPc::locate`]).
    fn describe(&self, data: &UserData, steam: Option<&Steam>, this_pc: &mut ThisPc, apps: &[SteamApp]) -> Game {
        let app = match self.file.store {
            Store::Steam => apps.iter().find(|a| a.app_id == self.file.app_id),
        };
        Game {
            id: self.id.to_string(),
            name: self.name.to_string(),
            library: self.setup.dir.parent().map_or_default(Path::to_path_buf),
            store: self.file.store,
            app_id: self.file.app_id,
            profile: self.profile.to_string(),
            install: this_pc.locate(&self.id.to_string(), app),
            build_id: app.and_then(|a| a.build_id.clone()),
            supported: plugin_for(self.file.app_id).is_some(),
            merges_scripts: self.plugin().is_some_and(GamePlugin::merges_scripts),
            nexus_domain: self.nexus_domain().map(str::to_owned),
            outside: self.outside(),
            through_steam: self.is_through_steam(),
            steam_options: steam.and_then(|steam| steam.state(data, self)),
            found: self.setup.found_folders(),
            // (one typed into the file that is no colour counts as none; the line stays)
            color: self.file.status_bar_color.clone().filter(|c| is_color(c)),
        }
    }

    /// Whether its mods play from Steam only when Steam starts it through Stroma (`steam_start.rs`): a game Stroma starts
    /// itself, without a folder DLL for the other starts (Skyrim, which SKSE's loader starts).
    pub fn is_through_steam(&self) -> bool {
        self.plugin()
            .is_some_and(|p| p.folder_dll().is_none() && matches!(p.start(), stroma_game_api::Start::Exe { .. }))
    }

    /// Whether a start outside Stroma plays the mods (#75). A game with Stroma's DLL in place from before it was asked
    /// (a launch of an earlier version put it there) does.
    pub fn outside(&self) -> Outside {
        if self.plugin().and_then(GamePlugin::folder_dll).is_none() && !self.is_through_steam() {
            return Outside::Unsupported;
        }
        match self.file.mods_outside_stroma {
            Some(true) => Outside::On,
            Some(false) => Outside::Off,
            None if crate::folder_dll::is_set_up(&self.setup) => Outside::On,
            None => Outside::Unasked,
        }
    }

    /// Keeps in `Game.toml` whether a start outside Stroma plays the mods (#75); the folder DLL follows
    /// (`folder_dll::follow`).
    pub fn set_outside(&mut self, on: bool) -> Result<()> {
        log::info!("{}: mods outside Stroma {}", self.name, if on { "on" } else { "off" });
        self.file.mods_outside_stroma = Some(on);
        self.file.write(&self.setup.dir.join(GAME_FILE))
    }

    /// Keeps the status bar's colour for this game (#131), `#rrggbb`; none: its artwork's again.
    pub fn set_color(&mut self, color: Option<String>) -> Result<()> {
        if let Some(wrong) = color.as_deref().filter(|c| !is_color(c)) {
            return Err(Error::refused("color", wrong, "it has to look like #3a7bd5"));
        }
        self.file.status_bar_color = color.map(|c| c.to_ascii_lowercase());
        self.file.write(&self.setup.dir.join(GAME_FILE))
    }

    /// How the interface sees the game (see [`managed`]).
    pub fn summary(&self, data: &UserData, apps: &[SteamApp]) -> Result<Game> {
        let mut this_pc = ThisPc::load(data);
        let game = self.describe(data, Steam::locate().as_ref(), &mut this_pc, apps);
        this_pc.save_if_changed(data)?;
        Ok(game)
    }

    /// Where the game's downloads are: the folder chosen on this PC while it is there, else `Downloads\` in its
    /// setup. The second answer says whether it is a chosen one.
    pub fn downloads_dir(&self, data: &UserData) -> (PathBuf, bool) {
        let chosen = ThisPc::load(data).games.get(&self.id.to_string()).and_then(|r| r.downloads.clone());
        match chosen.filter(|dir| dir.is_dir()) {
            Some(dir) => (dir, true),
            None => (self.setup.downloads_dir(), false),
        }
    }

    /// Keeps `dir` as the game's downloads folder on this PC (the setup's own `Downloads\`, or none: back to that).
    /// Needs the game's record there, which describing the game makes (`summary`, `managed`).
    pub fn set_downloads_dir(&self, data: &UserData, dir: Option<PathBuf>) -> Result<()> {
        let dir = dir.filter(|d| !d.as_os_str().eq_ignore_ascii_case(self.setup.downloads_dir()));
        let mut this_pc = ThisPc::load(data);
        let record = this_pc
            .games
            .get_mut(&self.id.to_string())
            .ok_or_else(|| Error::not_found("game installed on this PC", self.name.as_str()))?;
        if record.downloads != dir {
            log::info!(
                "{}: downloads folder {}",
                self.name,
                dir.as_deref().unwrap_or(Path::new("Downloads")).display()
            );
            record.downloads = dir;
            this_pc.changed = true;
        }
        this_pc.save_if_changed(data)
    }

    /// The active profile's load order, brought in step with the mod folders.
    pub fn load_order(&self) -> Result<(LoadOrder, SyncReport)> {
        self.setup.load_order(&self.profile)
    }

    /// Saves the active profile's load order.
    pub fn save_load_order(&self, order: &LoadOrder) -> Result<()> {
        self.setup.save_load_order(&self.profile, order)
    }

    /// Saves the changes to the active profile's mod list.
    pub fn save_mod_list(&self) -> Result<()> {
        self.setup.save_changes(&self.profile)
    }

    /// Works on `profile` from here on, its setup too.
    fn work_on(&mut self, profile: FolderName) {
        self.setup = self.setup.with_profile(&profile);
        self.profile = profile;
    }

    /// Its setup worked on with the default profile, which a start outside Stroma plays.
    pub fn default_setup(&self) -> Result<GameSetup> {
        Ok(self.setup.with_profile(&self.setup.existing_profile(&self.file.profile)?))
    }

    /// Works on `profile` (it must exist) without making it the one in use: a tab showing another profile than
    /// `Game.toml`'s (#29). Nothing is written.
    pub fn show_profile(&mut self, profile: &str) -> Result<()> {
        self.work_on(self.setup.existing_profile(profile)?);
        Ok(())
    }

    /// Makes another profile (it must exist) the main one, and works on it.
    pub fn switch_profile(&mut self, profile: &str) -> Result<()> {
        self.work_on(self.setup.existing_profile(profile)?);
        self.set_main(&self.profile.clone())
    }

    /// Creates a profile (empty, or a copy of another) and works on it. The main one stays: the user is asked.
    pub fn create_profile(&mut self, name: &str, copy_of: Option<&str>) -> Result<()> {
        let created = match copy_of {
            Some(from) => self.setup.copy_profile(from, name)?,
            None => self.setup.create_profile(name)?,
        };
        self.work_on(created);
        Ok(())
    }

    /// Renames a profile; the main one, and the one worked on, stay so under the new name.
    pub fn rename_profile(&mut self, old: &str, new: &str) -> Result<()> {
        let old = self.setup.existing_profile(old)?;
        let renamed = self.setup.rename_profile(&old, new)?;
        if self.file.profile == old.as_str() {
            self.set_main(&renamed)?;
        }
        if self.profile == old {
            self.work_on(renamed);
        }
        Ok(())
    }

    /// Deletes a profile. The main one goes only with another, `main`, to take over from it: that is done first (so
    /// `Game.toml` never names a deleted profile, even if deleting fails half way).
    pub fn delete_profile(&mut self, name: &str, main: Option<&str>) -> Result<()> {
        let doomed = self.setup.existing_profile(name)?;
        if self.file.profile == doomed.as_str() && self.setup.profile_names()?.len() > 1 {
            let next = main.map(|main| self.setup.existing_profile(main)).transpose()?.filter(|main| *main != doomed);
            let next = next.ok_or_else(|| {
                Error::refused("profile", doomed.to_string(), "it is the main profile: another has to take over first")
            })?;
            self.set_main(&next)?;
        }
        if self.profile == doomed {
            self.work_on(self.setup.existing_profile(&self.file.profile)?);
        }
        self.setup.delete_profile(&doomed) // (which refuses the last one)
    }

    /// Takes the game out of Stroma: its folder in its library is deleted with `delete` (its own `Downloads\` kept
    /// when `keep_downloads`: left alone in the folder, which then is no game any more) and this PC forgets where it
    /// is installed. A downloads folder the user chose elsewhere is never touched. The game itself stays installed.
    /// The caller has the game's lock, and gives it up first (`Stroma.lock` is in the folder).
    pub fn remove(&self, data: &UserData, keep_downloads: bool, delete: &dyn Fn(&Path) -> Result<()>) -> Result<()> {
        index_is_current();
        crate::folder_dll::remove(&self.setup)?;
        remove_folder(&self.setup, keep_downloads, delete)?;
        mover::give_up(&data.moves(), &self.id.to_string());
        let mut this_pc = ThisPc::load(data);
        if this_pc.games.remove(&self.id.to_string()).is_some() {
            this_pc.changed = true;
        }
        this_pc.save_if_changed(data)?;
        log::info!("games: removed {} from Stroma (downloads kept: {keep_downloads})", self.name);
        Ok(())
    }

    /// Moves the game's folder into the library `to` (a rename on the same drive; else copied, checked and only then deleted
    /// in the old place, safe from being cut short: `crate::mover`), and this PC's record of it with it. A chosen
    /// downloads folder elsewhere stays where it is. `cancel` stops a copy (nothing is left at `to` then);
    /// `progress` is told the bytes copied and the bytes to copy. The game's new id, or None if cancelled. The caller
    /// has given up the game's lock (the folder can't be renamed while it is open).
    pub fn move_to(
        self,
        data: &UserData,
        to: &Library,
        cancel: &std::sync::atomic::AtomicBool,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Option<Moved>> {
        index_is_current();
        let from = self.setup.dir.clone();
        let target = to.dir.join(self.name.as_str());
        if target.exists() {
            return Err(Error::exists("Game folder", target.display().to_string()));
        }
        let new_id = GameId { library: to.id.clone(), folder: self.name.clone() }.to_string();
        let old_id = self.id.to_string();
        let drive = |path: &Path| name_key(&crate::user_data::placement::drive_of(path));
        let renamed = if drive(&from) == drive(&target) {
            match std::fs::rename(&from, &target) {
                Ok(()) => true,
                // (another drive that is mounted in a folder of this one)
                Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => false,
                Err(e) => return Err(crate::error::io("move", &from)(e)),
            }
        } else {
            false
        };
        let (mut left, mut trouble) = (None, None);
        // (what doesn't work any more from here on doesn't undo the move: it is told)
        let mut told = |e: Error| {
            log::warn!("games: {} has moved, but not all that belongs to it: {e}", self.name);
            trouble = Some(e.to_string());
        };
        if renamed {
            mover::give_up(&data.moves(), &old_id);
            follow_record(data, &old_id, &new_id).unwrap_or_else(&mut told);
            follow_dll(data, &new_id).unwrap_or_else(&mut told);
        } else {
            let held = lock::GameLock::take(&from, self.name.as_str(), &lock::Holder::this(&data.dir))?;
            let it = Move::begin(&data.moves(), &from, &target, GAME_FILE, (&old_id, &new_id))?;
            if !it.bring(cancel, progress)? {
                return Ok(None);
            }
            mover::give_up(&data.moves(), &old_id);
            // (the old one goes only when the new one is a game here; if not, the next start tries once more)
            let gone = follow_record(data, &old_id, &new_id).and_then(|()| {
                follow_dll(data, &new_id).unwrap_or_else(&mut told);
                it.leave()
            });
            drop(held);
            left = match gone {
                Ok(()) => freed(&it, false),
                Err(e) => Some(e.to_string()),
            };
        }
        log::info!("games: moved {} from {} to {}", self.name, from.display(), target.display());
        Ok(Some(Moved { id: new_id, left, trouble }))
    }

    /// Writes `profile` (which exists) into `Game.toml` as the main one.
    fn set_main(&mut self, profile: &FolderName) -> Result<()> {
        if self.file.profile != profile.as_str() {
            log::info!("{}: main profile {} -> {profile}", self.name, self.file.profile);
            self.file.profile = profile.to_string();
            self.file.write(&self.setup.dir.join(GAME_FILE))?;
        }
        Ok(())
    }
}

/// This PC's record of the game follows it from the id `was` to `now`, which has to be a game that can be opened.
fn follow_record(data: &UserData, was: &str, now: &str) -> Result<()> {
    ManagedGame::open(data, now)?;
    let mut this_pc = ThisPc::load(data);
    if let Some(record) = this_pc.games.remove(was) {
        this_pc.games.insert(now.to_owned(), record);
        this_pc.changed = true;
    }
    this_pc.save_if_changed(data)
}

/// The folder DLL of the game `id` is told where its folder is now.
fn follow_dll(data: &UserData, id: &str) -> Result<()> {
    let game = ManagedGame::open(data, id)?;
    let Some(dll) = game.plugin().and_then(stroma_game_api::GamePlugin::folder_dll) else { return Ok(()) };
    crate::folder_dll::refresh(data, &game.setup, dll, crate::folder_dll::Plays::Default).map(drop)
}

/// Deletes the old folder of a game that has moved, and its note. Why something of it stays, when something does.
fn freed(it: &Move, again: bool) -> Option<String> {
    let stays = it.free(again, &mut |_, _| {}).and_then(|stays| it.close().map(|()| stays));
    let why = match stays {
        Ok(stays) => {
            let (path, why) = stays.first()?;
            let more = if stays.len() > 1 { format!(" (and {} more)", stays.len() - 1) } else { String::new() };
            format!("{path}{more}: {why}")
        }
        Err(e) => e.to_string(),
    };
    log::warn!("games: the old folder {} stays: {why}", it.from().display());
    Some(why)
}

/// What became of a move of a game that was cut short ([`settle_moves`]), for the interface to say.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "stands")]
pub enum CutMove {
    /// It is where it was, in the library `from`.
    Before { name: String, from: PathBuf },
    /// It is in the library `to`, with the id `now` instead of `was`; why something of the old folder stays, when something does.
    Arrived { name: String, to: PathBuf, was: String, now: String, left: Option<String> },
    /// It is in both, as it was used in the old one since.
    Both { name: String, from: PathBuf, to: PathBuf },
    /// It is elsewhere by now, and files of that move are left in the folder `at`, which is no game.
    Left { name: String, at: PathBuf },
    /// It waits for a drive, or something is wrong with it.
    Waits { name: String, why: String },
}

/// Where a game's folder is, by its id.
enum Place {
    At(PathBuf),
    /// Its library isn't connected.
    Away,
    /// Its library isn't one of this PC's any more.
    Unknown,
}

fn place_of(libraries: &[libraries::Found], id: &str) -> Place {
    let Ok(id) = GameId::parse(id) else { return Place::Unknown };
    match libraries.iter().find(|found| found.id == id.library) {
        Some(found) => found.library.as_ref().map_or(Place::Away, |at| Place::At(at.dir.join(&id.folder))),
        None => Place::Unknown,
    }
}

/// The ids of the games whose move is being settled ([`is_settling`]).
static SETTLING: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn settling() -> std::sync::MutexGuard<'static, Vec<String>> {
    SETTLING.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether a move of the game `id` that was cut short is being settled: until then it may be there twice, and nobody writes to it.
pub fn is_settling(id: &str) -> bool {
    settling().iter().any(|other| other == id)
}

/// The moves [`settle_moves`] is at.
pub struct Settling {
    /// The games that are only in their new place already, by their ids before and after.
    pub moved: Vec<(String, String)>,
    /// The work in the background.
    #[cfg_attr(not(test), allow(dead_code, reason = "only the tests wait for it"))]
    pub work: std::thread::JoinHandle<()>,
}

/// Settles the moves of games that were cut short, in the background: a copy may have to be read whole, or many files
/// deleted. Nobody opens these games meanwhile, as their locks are taken before this returns. `told`: each once it is settled.
pub fn settle_moves(data: &UserData, told: impl Fn(CutMove) + Send + 'static) -> Settling {
    let me = lock::Holder::this(&data.dir);
    let moves = if data.moves().is_dir() { mover::cut_short(&data.moves()) } else { Vec::new() };
    let libraries = if moves.is_empty() { Vec::new() } else { libraries::known(data) };
    let (mut taken, mut over_there) = (Vec::new(), Vec::new());
    for mut it in moves {
        let name = it.to().file_name().unwrap_or_default().to_string_lossy().into_owned();
        let (was, now) = (it.ids().0.to_owned(), it.ids().1.to_owned());
        let is_game = |dir: &Path| dir.join(GAME_FILE).is_file();
        // (by the libraries themselves: another drive may have got the letter of one, with a folder of the same name)
        let (from, to) = match (place_of(&libraries, &was), place_of(&libraries, &now)) {
            (Place::At(from), Place::At(to)) => (from, to),
            (Place::Unknown, _) | (_, Place::Unknown) => {
                log::info!(
                    "games: the move of {name} was cut short, and one of its libraries was removed since: given up"
                );
                it.close().unwrap_or_else(|e| log::warn!("games: {e}"));
                continue;
            }
            (Place::At(whole), Place::Away) | (Place::Away, Place::At(whole)) if is_game(&whole) => {
                // (it can be played, and there is nothing the user has to do)
                log::info!("games: the rest of the move of {name} waits for the other drive");
                continue;
            }
            _ => {
                let why = "one of its two drives isn't connected. Stroma goes on with it at a start with both";
                told(CutMove::Waits { name, why: why.to_owned() });
                continue;
            }
        };
        if !is_game(&from) && is_game(&to) {
            over_there.push((was.clone(), now.clone()));
        }
        let lock = |dir: &Path| is_game(dir).then(|| lock::GameLock::take(dir, &name, &me)).transpose();
        let held = lock(&from).and_then(|from| Ok((from, lock(&to)?)));
        it.relocate(from, to);
        settling().extend([was, now]);
        taken.push((it, name, held));
    }
    let data = data.clone();
    let work = std::thread::spawn(move || {
        for (it, name, held) in taken {
            let settled = held.and_then(|(from, to)| settle(&data, &it, &name, from, to));
            let (was, now) = it.ids();
            settling().retain(|id| id != was && id != now);
            log::info!("games: the move of {name} was cut short: {settled:?}");
            match settled {
                Ok(what) => what.into_iter().for_each(&told),
                Err(e) => told(CutMove::Waits { name, why: e.to_string() }),
            }
        }
    });
    Settling { moved: over_there, work }
}

/// Settles a move that was cut short, with the locks of the game's folder in the old place and the new one, if they are there.
/// None: there is nothing to say about it.
fn settle(
    data: &UserData,
    it: &Move,
    name: &str,
    old: Option<lock::GameLock>,
    new: Option<lock::GameLock>,
) -> Result<Option<CutMove>> {
    let name = name.to_owned();
    let library = |dir: &Path| dir.parent().unwrap_or(dir).to_owned();
    let (was, now) = it.ids();
    let dll = |id: &str| follow_dll(data, id).unwrap_or_else(|e| log::warn!("games: {id}: {e}"));
    Ok(Some(match it.settle()? {
        Stands::Before => {
            dll(was);
            drop(old);
            it.take_back()?;
            CutMove::Before { name, from: library(it.from()) }
        }
        Stands::Arrived => {
            follow_record(data, was, now)?; // (the old one goes only when the new one is a game here)
            dll(now);
            it.leave()?;
            drop(old); // (a file in the old folder, too)
            let left = freed(it, true);
            // (only now: until then nothing in the new place may change, as the old files are compared with it)
            drop(new);
            ManagedGame::open(data, now)?.keep_index_current();
            CutMove::Arrived { name, to: library(it.to()), was: was.to_owned(), now: now.to_owned(), left }
        }
        Stands::Both => {
            it.close()?;
            CutMove::Both { name, from: library(it.from()), to: library(it.to()) }
        }
        Stands::Over(left) => {
            it.close()?;
            return Ok(left.map(|at| CutMove::Left { name, at }));
        }
        Stands::Away => return Err(Error::refused("Drive", name, "one of its two drives went away")),
    }))
}

/// A game moved to another library ([`ManagedGame::move_to`]).
#[derive(Debug, Serialize)]
pub struct Moved {
    /// Its new id.
    pub id: String,
    /// Why its old folder couldn't be deleted, when it couldn't: the game is moved all the same.
    pub left: Option<String>,
    /// What of it doesn't follow yet: where a start outside Stroma looks for its mods, or this PC's record of it.
    pub trouble: Option<String>,
}

/// The managed games, library by library and in name order in each, each with where it is installed on this PC
/// (found again through the store when the record is missing or stale, and the record updated). A game folder that
/// can't be opened is logged and left out, so one broken `Game.toml` doesn't hide the others.
pub fn managed(data: &UserData, apps: &[SteamApp]) -> Result<Vec<Game>> {
    let mut this_pc = ThisPc::load(data);
    let steam = Steam::locate();
    let mut games = Vec::new();
    for library in libraries::available(data) {
        for folder in library.games()? {
            match ManagedGame::open_in(&library, folder.clone()) {
                Ok(game) => games.push(game.describe(data, steam.as_ref(), &mut this_pc, apps)),
                Err(e) => log::warn!("games: {} left out: {e}", library.dir.join(&folder).display()),
            }
        }
    }
    this_pc.save_if_changed(data)?;
    Ok(games)
}

/// The default profile of the game whose library folder is `dir`, as its `Game.toml` names it.
pub fn default_profile_in(dir: &Path) -> Option<String> {
    GameFile::read(&dir.join(GAME_FILE)).ok()?.map(|file| file.profile)
}

/// Every managed game of this PC's libraries that can be opened.
pub fn all(data: &UserData) -> Vec<ManagedGame> {
    let in_library = |library: &Library| {
        let folders = library.games().unwrap_or_default();
        folders.into_iter().filter_map(|folder| ManagedGame::open_in(library, folder).ok()).collect::<Vec<_>>()
    };
    libraries::available(data).iter().flat_map(in_library).collect()
}

/// The Nexus Mods names of the games this PC's libraries hold (Crimson Desert's "crimsondesert"): which "Mod Manager
/// Download" links are Stroma's (shell.rs). Read only, nothing made: it runs when a link starts Stroma.
pub fn nexus_domains(data: &UserData) -> Vec<String> {
    let mut domains = Vec::new();
    for library in libraries::available(data) {
        for folder in library.games().unwrap_or_default() {
            let file = GameFile::read(&library.dir.join(&folder).join(GAME_FILE)).ok().flatten();
            domains.extend(file.and_then(|f| f.nexus_domain().map(str::to_owned)));
        }
    }
    domains
}

/// The installed Steam games, for the "Add a Game" list: supported ones first, then by name.
pub fn candidates(data: &UserData, apps: &[SteamApp]) -> Result<Vec<Candidate>> {
    let managed: Vec<u32> = managed(data, apps)?.iter().filter(|g| g.store == Store::Steam).map(|g| g.app_id).collect();
    let mut list: Vec<Candidate> = apps
        .iter()
        .map(|app| Candidate {
            name: name_for(app).into(),
            app_id: app.app_id,
            supported: plugin_for(app.app_id).is_some(),
            managed: managed.contains(&app.app_id),
            nexus_domain: plugin_for(app.app_id).map(|p| p.game().nexus_domain.to_owned()),
            anti_cheat: crate::anticheat::risk(app.app_id, &app.folder).map(|r| r.what),
        })
        .collect();
    list.sort_by_cached_key(|c| (!c.supported, name_key(&c.name)));
    Ok(list)
}

/// Starts managing an installed Steam game: its folder, setup and records, in `own` (a folder of the user's own:
/// [`libraries::own_folder`]) or else its drive's library ([`libraries::for_game`], made when there is none). Adding
/// one that is managed already answers with it as it is.
pub fn add_steam_game(data: &UserData, apps: &[SteamApp], app_id: u32, own: Option<&Path>) -> Result<Game> {
    if let Some(game) = managed(data, apps)?.into_iter().find(|g| g.store == Store::Steam && g.app_id == app_id) {
        return Ok(game);
    }
    let app = find_app(apps, app_id)?;
    let library = match own {
        Some(dir) => libraries::own_folder(data, dir)?,
        None => libraries::for_game(data, &app.folder)?,
    };
    add_steam_game_to(data, &library, apps, app_id)
}

/// Deletes a game's folder in its library with `delete`, but for its `Downloads\` when `keep_downloads`. A failure half way
/// leaves a game that can be opened, or removed again: the mods, which are the likeliest to fail, go first, and
/// `Game.toml`, which makes the folder a game, last.
pub(crate) fn remove_folder(
    setup: &GameSetup,
    keep_downloads: bool,
    delete: &dyn Fn(&Path) -> Result<()>,
) -> Result<()> {
    if !keep_downloads || !setup.downloads_dir().is_dir() {
        return delete(&setup.dir);
    }
    let mut paths = in_order(setup)?;
    paths.retain(|path| !libraries::same_dir(path, &setup.downloads_dir()));
    paths.iter().try_for_each(|path| delete(path))
}

/// What is in a game's folder, the mods first and `Game.toml` last ([`remove_folder`]).
fn in_order(setup: &GameSetup) -> Result<Vec<PathBuf>> {
    let entries = std::fs::read_dir(&setup.dir).map_err(crate::error::io("read", &setup.dir))?;
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort_by_key(|path| (path.ends_with(GAME_FILE), !libraries::same_dir(path, &setup.mods_dir())));
    Ok(paths)
}

/// [`files::delete_for_good`] for [`remove_folder`]: a game's whole folder goes piece by piece in its order, where the
/// Recycle Bin takes it whole or not at all.
pub(crate) fn delete_for_good(path: &Path) -> Result<()> {
    if path.join(GAME_FILE).is_file() {
        in_order(&GameSetup::at(path))?.iter().try_for_each(|path| files::delete_for_good(path))?;
    }
    files::delete_for_good(path)
}

/// Whether the folder `dir` holds nothing but the downloads kept when its game was removed ([`remove_folder`]): the game
/// added again takes it over, or its backup.
pub(crate) fn is_left_behind(dir: &Path) -> bool {
    let setup = GameSetup::at(dir);
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.into_iter().all(|e| e.is_ok_and(|e| libraries::same_dir(&e.path(), &setup.downloads_dir())))
    })
}

/// The installed Steam game `app_id`.
pub fn find_app(apps: &[SteamApp], app_id: u32) -> Result<&SteamApp> {
    apps.iter().find(|a| a.app_id == app_id).ok_or_else(|| Error::not_found("installed Steam game", app_id.to_string()))
}

/// [`add_steam_game`] into a given library.
pub(crate) fn add_steam_game_to(data: &UserData, library: &Library, apps: &[SteamApp], app_id: u32) -> Result<Game> {
    let app = find_app(apps, app_id)?;
    let base = name_for(app);
    let mut name = base.clone();
    let mut n = 2;
    while library.dir.join(&name).exists() && !is_left_behind(&library.dir.join(&name)) {
        name = FolderName::new(&format!("{base} ({n})"))?;
        n += 1;
    }
    let dir = library.dir.join(&name);
    // (Game.toml first: cut short after it, the game opens next time and makes its folders then, ManagedGame::open;
    // cut short before, there is no game folder to leave out)
    GameFile {
        store: Store::Steam,
        app_id,
        profile: FIRST_PROFILE.into(),
        nexus_name: None,
        nexus_id: None,
        anti_cheat_accepted: None,
        mods_outside_stroma: None,
        status_bar_color: None,
    }
    .write(&dir.join(GAME_FILE))?;
    GameSetup::at(&dir).create_folders()?;
    let game = ManagedGame::open_in(library, name)?;
    let mut this_pc = ThisPc::load(data);
    this_pc.record(&game.id.to_string(), app.folder.clone());
    this_pc.save_if_changed(data)?;
    log::info!("games: added {} to {} (Steam app {app_id})", game.name, library.dir.display());
    game.summary(data, apps)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// User data and one library, in a temporary folder.
    pub(crate) fn setup() -> (tempfile::TempDir, UserData, Library) {
        let tmp = tempfile::tempdir().unwrap();
        let data = UserData { dir: tmp.path().join("AppData") };
        data.create_folders().unwrap();
        let library = libraries::add(&data, &tmp.path().join("Stroma")).unwrap();
        (tmp, data, library)
    }

    pub(crate) fn steam_app(tmp: &tempfile::TempDir, app_id: u32, name: &str) -> SteamApp {
        let folder = tmp.path().join("steamapps").join("common").join(files::to_folder_name(name, "app"));
        std::fs::create_dir_all(&folder).unwrap();
        SteamApp {
            app_id,
            name: name.into(),
            folder,
            build_id: Some("7".into()),
            depots: Vec::new(),
            last_played: None,
        }
    }

    /// A game Stroma can't start with mods keeps what is in its folder (#161).
    #[test]
    fn only_a_supported_games_folder_is_cleaned() {
        let (tmp, data, library) = setup();
        for (app_id, may) in [(20_900, true), (7, false)] {
            let app = steam_app(&tmp, app_id, &format!("Game {app_id}"));
            let added = add_steam_game_to(&data, &library, &[app], app_id).unwrap();
            let game = ManagedGame::open(&data, &added.id).unwrap();
            assert_eq!((game.may_clean_folder().is_ok(), added.supported), (may, may), "{app_id}");
        }
    }

    #[test]
    fn a_games_plugin_can_name_it() {
        let (tmp, _, _) = setup();
        let name = |id, steam| name_for(&steam_app(&tmp, id, steam)).to_string();
        assert_eq!(name(489_830, "The Elder Scrolls V: Skyrim Special Edition"), "Skyrim Special Edition");
        assert_eq!(name(1, "A Game: The Sequel"), "A Game - The Sequel", "Steam's, for a game without a plugin");
    }

    fn game_file(library: &Library, game: &str) -> GameFile {
        GameFile::read(&library.dir.join(game).join(GAME_FILE)).unwrap().unwrap()
    }

    pub(crate) fn id(library: &Library, game: &str) -> String {
        format!("{}/{game}", library.id)
    }

    #[test]
    fn a_mod_known_by_a_file_has_its_page_wherever_it_came_from() {
        use crate::library::mod_info::ModInfo;
        let (tmp, data, library) = setup();
        let apps = [steam_app(&tmp, 489_830, "Skyrim")];
        add_steam_game_to(&data, &library, &apps, 489_830).unwrap();
        let name = std::fs::read_dir(&library.dir).unwrap().flatten().find(|e| e.path().join(GAME_FILE).is_file());
        let game = ManagedGame::open(&data, &id(&library, &name.unwrap().file_name().to_string_lossy())).unwrap();
        crate::testing::files(&game.setup.mods_dir(), &[("SKSE\\skse64_loader.exe", ""), ("Other\\Data\\a.esp", "")]);
        assert_eq!(game.page_of("SKSE", &ModInfo::default()), Some(30379));
        assert_eq!(
            game.page_of("SKSE", &ModInfo { nexus_id: Some(5), ..ModInfo::default() }),
            Some(5),
            "its own first"
        );
        assert_eq!(game.page_of("Other", &ModInfo::default()), None);
    }

    #[test]
    fn a_color_is_kept_for_the_game_and_only_a_color() {
        let (tmp, data, library) = setup();
        let apps = [steam_app(&tmp, 489_830, "Skyrim")];
        let game = add_steam_game_to(&data, &library, &apps, 489_830).unwrap();
        let open = || ManagedGame::open(&data, &game.id).unwrap();
        assert_eq!(game.color, None);
        open().set_color(Some("#3A7bd5".into())).unwrap();
        assert_eq!(open().summary(&data, &apps).unwrap().color.as_deref(), Some("#3a7bd5"));
        for wrong in ["", "red", "#fff", "#12345g", "#1234567", "#\u{e4}\u{e4}\u{e4}"] {
            assert!(open().set_color(Some(wrong.into())).is_err(), "{wrong}");
        }
        let file = PathBuf::from(&game.library).join(&game.name).join(GAME_FILE);
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, text.replace("#3a7bd5", "blue")).unwrap();
        assert_eq!(open().summary(&data, &apps).unwrap().color, None, "typed into the file, and no color");
        open().set_color(None).unwrap();
        assert!(!std::fs::read_to_string(&file).unwrap().contains("\nstatus-bar-color"));
    }

    #[test]
    fn the_mods_are_ready_before_the_folder_dll_goes_in() {
        let (tmp, data, library) = setup();
        let app = steam_app(&tmp, 20900, "The Witcher");
        crate::testing::files(&app.folder, &[("System\\witcher.exe", ""), ("Data\\a.txt", "the game's")]);
        add_steam_game_to(&data, &library, std::slice::from_ref(&app), 20900).unwrap();
        let name = std::fs::read_dir(&library.dir).unwrap().flatten().find(|e| e.path().join(GAME_FILE).is_file());
        let mut game = ManagedGame::open(&data, &id(&library, &name.unwrap().file_name().to_string_lossy())).unwrap();
        let index = game.setup.generated_dir().join(crate::session::INDEX);
        // (left by an earlier time the switch was on)
        crate::testing::files(&game.setup.generated_dir(), &[(crate::session::INDEX, "an old one")]);
        crate::testing::files(&game.setup.mods_dir(), &[("New\\Data\\new.txt", "")]);
        game.make_index_ready(&app.folder).unwrap();
        assert!(!crate::folder_dll::is_set_up(&game.setup), "nothing in the game's folder yet");
        assert_ne!(std::fs::read(&index).unwrap(), b"an old one", "made from the mods as they are now");
        assert_eq!(stroma_vfs::made::changed(&index, &app.folder), None, "and for the game as it is now");
        game.set_outside(true).unwrap();
        crate::folder_dll::follow(&data, &game, Some(&app.folder)).unwrap();
        assert!(crate::folder_dll::is_set_up(&game.setup) && !crate::folder_dll::outdated(&game.setup));
        // (a list that can't be read isn't an empty one: said, and the one made before stays)
        let before = std::fs::read(&index).unwrap();
        let list = game.setup.profile_dir(&game.setup.existing_profile(&game.file.profile).unwrap());
        let list = list.join("Load order.toml");
        std::fs::write(&list, "not = [a list").unwrap();
        assert!(game.make_index_ready(&app.folder).is_err());
        assert_eq!(std::fs::read(&index).unwrap(), before);
    }

    #[test]
    fn the_game_found_on_nexus_is_kept() {
        let (tmp, data, library) = setup();
        let added = add_steam_game_to(&data, &library, &[steam_app(&tmp, 7, "Game")], 7).unwrap();
        let mut game = ManagedGame::open(&data, &added.id).unwrap();
        assert_eq!((game.nexus_domain(), game.nexus_game_id()), (None, None));
        let found = crate::nexus::games::NexusGame { domain: "game".into(), id: 5, name: "Game".into() };
        game.set_nexus_game(found).unwrap();
        game.create_profile("Second", None).unwrap();
        game.switch_profile("Second").unwrap(); // (writes the file again)
        let game = ManagedGame::open(&data, &added.id).unwrap();
        assert_eq!((game.nexus_domain(), game.nexus_game_id()), (Some("game"), Some(5)));
        assert_eq!(nexus_domains(&data), ["game"]);
    }

    #[test]
    fn moving_a_game_takes_its_record_along() {
        let (tmp, data, library) = setup();
        let apps = [steam_app(&tmp, 7, "Game")];
        let added = add_steam_game_to(&data, &library, &apps, 7).unwrap();
        let game = ManagedGame::open(&data, &added.id).unwrap();
        std::fs::create_dir_all(game.setup.mods_dir().join("A")).unwrap();
        std::fs::write(game.setup.mods_dir().join("A").join("a.bin"), "mod").unwrap();
        let other = libraries::add(&data, &tmp.path().join("Other")).unwrap();
        let new_id = game.move_to(&data, &other, &std::sync::atomic::AtomicBool::new(false), &mut |_, _| {});
        let new_id = new_id.unwrap().unwrap().id;
        assert!(other.dir.join("Game").join("Mods").join("A").join("a.bin").is_file());
        assert!(!library.dir.join("Game").exists());
        assert!(ThisPc::load(&data).games.contains_key(&new_id));
        let moved = managed(&data, &apps).unwrap();
        assert_eq!((moved.len(), moved[0].id.as_str()), (1, new_id.as_str()));
    }

    #[test]
    fn a_games_move_that_was_cut_short_is_settled_at_the_start() {
        let (tmp, data, library) = setup();
        let apps = [steam_app(&tmp, 7, "Game")];
        let added = add_steam_game_to(&data, &library, &apps, 7).unwrap();
        let other = libraries::add(&data, &tmp.path().join("Other")).unwrap();
        let (from, to) = (library.dir.join("Game"), other.dir.join("Game"));
        std::fs::create_dir_all(from.join("Mods\\A")).unwrap();
        std::fs::write(from.join("Mods\\A\\a.bin"), "mod").unwrap();
        let new_id = GameId { library: other.id.clone(), folder: FolderName::new("Game").unwrap() }.to_string();
        let begin = || Move::begin(&data.moves(), &from, &to, GAME_FILE, (&added.id, &new_id)).unwrap();
        let settled = || {
            let (tell, told) = std::sync::mpsc::channel();
            settle_moves(&data, move |what| drop(tell.send(what))).work.join().unwrap();
            told.iter().collect::<Vec<_>>()
        };
        let bring = |it: Move| it.bring(&std::sync::atomic::AtomicBool::new(false), &mut |_, _| {}).unwrap();
        let ids = || managed(&data, &apps).unwrap().into_iter().map(|game| game.id).collect::<Vec<_>>();
        assert!(settled().is_empty());

        drop(begin()); // (cut short before it had copied all)
        let partial = other.dir.join("Game.moving");
        std::fs::create_dir_all(&partial).unwrap();
        std::fs::copy(from.join(GAME_FILE), partial.join(GAME_FILE)).unwrap();
        assert_eq!(ids(), [added.id.as_str()], "the half copy is no game");
        assert!(matches!(&settled()[..], [CutMove::Before { from, .. }] if *from == library.dir));
        assert!(!partial.exists() && settled().is_empty());

        bring(begin());
        std::fs::write(from.join("Mods\\A\\new.bin"), "used since").unwrap();
        assert!(matches!(&settled()[..], [CutMove::Both { .. }]));
        assert_eq!(ids().len(), 2, "both stay");
        assert!(settled().is_empty(), "said once");
        std::fs::remove_dir_all(&to).unwrap();

        bring(begin());
        let held = lock::GameLock::take(&from, "Game", &lock::Holder::this(&data.dir)).unwrap();
        assert!(matches!(&settled()[..], [CutMove::Waits { .. }]), "open in another Stroma");
        drop(held);
        let told = settled();
        assert!(matches!(&told[..], [CutMove::Arrived { to, left: None, .. }] if *to == other.dir), "{told:?}");
        assert!(!is_settling(&added.id) && !is_settling(&new_id));
        assert_eq!(ids(), [new_id.as_str()]);
        assert!(!from.exists() && to.join("Mods\\A\\a.bin").is_file());
        assert!(ThisPc::load(&data).games.contains_key(&new_id));

        // (its new library was removed from Stroma since: the old one is all there is, and stays)
        index_is_current(); // (made on a thread of its own, which has files open in there)
        crate::files::rename(&to, &from).unwrap(); // (a virus scanner may have the new files open for a moment)
        bring(begin());
        libraries::forget(&data, &other.id).unwrap();
        assert!(settled().is_empty() && settled().is_empty());
        assert_eq!(ids(), [added.id.as_str()]);
    }

    #[test]
    fn who_waits_for_the_mods_second_waits_too() {
        let (tmp, data, library) = setup();
        let added = add_steam_game_to(&data, &library, &[steam_app(&tmp, 7, "Game")], 7).unwrap();
        let game = ManagedGame::open(&data, &added.id).unwrap();
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (let_go, held) = std::sync::mpsc::channel::<()>();
        let work = std::thread::spawn({
            let done = done.clone();
            move || {
                let _ = held.recv();
                done.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        });
        lock(&INDEX_WORKS).push((game, work));
        let first = std::thread::spawn(index_is_current);
        // (until the first has taken it; other tests have works of their own in the list)
        while lock(&INDEX_WORKS).iter().any(|(game, _)| game.id.to_string() == added.id) {
            std::thread::yield_now();
        }
        let second = std::thread::spawn({
            let done = done.clone();
            move || {
                index_is_current();
                done.load(std::sync::atomic::Ordering::SeqCst)
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(50));
        let_go.send(()).unwrap();
        assert!(second.join().unwrap(), "the work is done");
        first.join().unwrap();
    }

    #[test]
    fn removing_a_game_keeps_its_downloads_when_asked() {
        let (tmp, data, library) = setup();
        let apps = [steam_app(&tmp, 7, "Game"), steam_app(&tmp, 8, "Other")];
        for (app, keep) in [(7, true), (8, false)] {
            let added = add_steam_game_to(&data, &library, &apps, app).unwrap();
            let game = ManagedGame::open(&data, &added.id).unwrap();
            std::fs::create_dir_all(game.setup.downloads_dir()).unwrap();
            std::fs::write(game.setup.downloads_dir().join("a.zip"), "zip").unwrap();
            let dir = game.setup.dir.clone();
            game.remove(&data, keep, &delete_for_good).unwrap();
            assert_eq!(dir.join("Downloads").join("a.zip").is_file(), keep);
            assert!(!dir.join(GAME_FILE).exists());
            assert!(!ThisPc::load(&data).games.contains_key(&added.id));
        }
        assert!(managed(&data, &apps).unwrap().is_empty());
        let again = add_steam_game_to(&data, &library, &apps, 7).unwrap();
        assert_eq!(again.name, "Game", "(its downloads are found again)");
        assert!(ManagedGame::open(&data, &again.id).unwrap().setup.downloads_dir().join("a.zip").is_file());
    }

    #[test]
    fn a_game_stays_one_until_the_rest_of_it_is_gone() {
        let (tmp, data, library) = setup();
        let added = add_steam_game_to(&data, &library, &[steam_app(&tmp, 7, "Game")], 7).unwrap();
        let setup = ManagedGame::open(&data, &added.id).unwrap().setup;
        let refused = |path: &Path| Err(Error::refused("folder", path.display().to_string(), "too large"));
        assert!(remove_folder(&setup, true, &refused).is_err());
        let gone = std::cell::RefCell::new(Vec::new());
        remove_folder(&setup, true, &|path| {
            gone.borrow_mut().push(path.file_name().unwrap().to_string_lossy().into_owned());
            Ok(())
        })
        .unwrap();
        let gone = gone.into_inner();
        assert_eq!((gone[0].as_str(), gone.last().unwrap().as_str()), ("Mods", GAME_FILE));
        assert!(!gone.contains(&"Downloads".to_owned()));
        std::fs::remove_file(setup.dir.join(GAME_FILE)).unwrap();
        let other = add_steam_game_to(&data, &library, &[steam_app(&tmp, 7, "Game")], 7).unwrap();
        assert_eq!(other.name, "Game (2)", "(a folder with more in it isn't taken over)");
    }

    #[test]
    fn adding_a_game_twice_gives_the_same_game() {
        let (tmp, data, library) = setup();
        let apps = [steam_app(&tmp, 1, "The Game: Remastered")];
        let game = add_steam_game_to(&data, &library, &apps, 1).unwrap();
        assert_eq!(game.name, "The Game - Remastered");
        assert_eq!(game.id, id(&library, "The Game - Remastered"));
        assert_eq!(game.library, library.dir);
        assert_eq!((game.profile.as_str(), game.build_id.as_deref()), (FIRST_PROFILE, Some("7")));
        assert_eq!(game.install.as_deref(), Some(apps[0].folder.as_path()));
        assert_eq!(add_steam_game(&data, &apps, 1, None).unwrap().id, game.id);
        assert_eq!(managed(&data, &apps).unwrap().len(), 1);
        assert!(candidates(&data, &apps).unwrap()[0].managed);
        assert!(matches!(add_steam_game(&data, &apps, 2, None), Err(Error::NotFound { .. })));
    }

    #[test]
    fn only_the_user_changes_the_main_profile() {
        let (tmp, data, library) = setup();
        let apps = [steam_app(&tmp, 1, "Test Game")];
        add_steam_game_to(&data, &library, &apps, 1).unwrap();
        let mut game = ManagedGame::open(&data, &id(&library, "Test Game")).unwrap();
        game.create_profile("Testing", None).unwrap();
        assert_eq!(game.profile().as_str(), "Testing", "a new profile is worked on");
        assert_eq!(game_file(&library, "Test Game").profile, FIRST_PROFILE, "and isn't the main one unasked");
        game.switch_profile("testing").unwrap();
        assert_eq!(game_file(&library, "Test Game").profile, "Testing");
        game.switch_profile("default").unwrap();
        assert_eq!(game_file(&library, "Test Game").profile, FIRST_PROFILE, "named as the folder is");
        assert!(matches!(game.switch_profile("Nope"), Err(Error::NotFound { .. })));
        game.show_profile("testing").unwrap();
        assert_eq!(game.profile().as_str(), "Testing", "a tab's profile is worked on");
        assert_eq!(game_file(&library, "Test Game").profile, FIRST_PROFILE, "the one in use stays");
        assert!(matches!(game.show_profile("Nope"), Err(Error::NotFound { .. })));
        game.switch_profile("Default").unwrap();

        game.rename_profile("Default", "Main").unwrap();
        assert_eq!(game.profile().as_str(), "Main");
        game.show_profile("Testing").unwrap();
        game.rename_profile("Testing", "Tried").unwrap();
        assert_eq!(game.profile().as_str(), "Tried", "a tab's profile is followed");
        assert_eq!(game_file(&library, "Test Game").profile, "Main", "and doesn't become the main one");
        game.rename_profile("Tried", "Testing").unwrap();
        for next in [None, Some("main")] {
            assert!(matches!(game.delete_profile("main", next), Err(Error::Refused { .. })), "none takes over");
        }
        game.delete_profile("main", Some("testing")).unwrap();
        assert_eq!(game.profile().as_str(), "Testing");
        assert_eq!(game_file(&library, "Test Game").profile, "Testing");
        assert!(matches!(game.delete_profile("Testing", None), Err(Error::Refused { .. })));
        assert!(ManagedGame::open(&data, &id(&library, "Other")).is_err());
        assert!(ManagedGame::open(&data, "no-such-library/Test Game").is_err());
    }

    #[test]
    fn a_missing_active_profile_falls_back_to_the_first() {
        let (tmp, data, library) = setup();
        let apps = [steam_app(&tmp, 1, "Test Game")];
        add_steam_game_to(&data, &library, &apps, 1).unwrap();
        let dir = library.dir.join("Test Game");
        GameFile { profile: "Gone".into(), ..game_file(&library, "Test Game") }.write(&dir.join(GAME_FILE)).unwrap();
        let open = || ManagedGame::open(&data, &id(&library, "Test Game")).unwrap();
        assert_eq!(open().profile().as_str(), FIRST_PROFILE);
        assert_eq!(game_file(&library, "Test Game").profile, FIRST_PROFILE);

        std::fs::remove_dir_all(dir.join("Profiles")).unwrap();
        assert_eq!(open().profile().as_str(), FIRST_PROFILE, "made again");
    }

    #[test]
    fn a_broken_game_doesnt_hide_the_others() {
        let (tmp, data, library) = setup();
        let apps = [steam_app(&tmp, 1, "Good"), steam_app(&tmp, 2, "Broken")];
        add_steam_game_to(&data, &library, &apps, 1).unwrap();
        add_steam_game_to(&data, &library, &apps, 2).unwrap();
        std::fs::write(library.dir.join("Broken").join(GAME_FILE), "store = 5").unwrap();
        std::fs::create_dir_all(library.dir.join("Not a game")).unwrap();
        let names: Vec<_> = managed(&data, &apps).unwrap().into_iter().map(|g| g.name).collect();
        assert_eq!(names, ["Good"]);
    }

    #[test]
    fn games_in_two_libraries_are_told_apart() {
        let (tmp, data, first) = setup();
        let second = libraries::add(&data, &tmp.path().join("Second")).unwrap();
        let apps = [steam_app(&tmp, 1, "Test Game")];
        add_steam_game_to(&data, &first, &apps, 1).unwrap();
        add_steam_game_to(&data, &second, &apps, 1).unwrap();
        let ids: Vec<_> = managed(&data, &apps).unwrap().into_iter().map(|g| g.id).collect();
        assert_eq!(ids, [id(&first, "Test Game"), id(&second, "Test Game")]);
    }

    #[test]
    fn a_moved_game_is_found_again_through_the_store() {
        let (tmp, data, library) = setup();
        let mut apps = [steam_app(&tmp, 1, "Test Game")];
        add_steam_game_to(&data, &library, &apps, 1).unwrap();
        apps[0] = steam_app(&tmp, 1, "Moved Here");
        std::fs::remove_dir_all(tmp.path().join("steamapps").join("common").join("Test Game")).unwrap();
        let game = &managed(&data, &apps).unwrap()[0];
        assert_eq!(game.install.as_deref(), Some(apps[0].folder.as_path()));
        let this_pc = ThisPc::load(&data);
        assert_eq!(this_pc.games[&id(&library, "Test Game")].install, apps[0].folder);
        assert!(managed(&data, &[]).unwrap()[0].install.is_some(), "the record is used while its folder is there");
    }

    #[test]
    fn a_moved_game_counts_where_the_store_has_it_although_its_old_folder_stayed() {
        let (tmp, data, library) = setup();
        let mut apps = [steam_app(&tmp, 1, "Test Game")];
        add_steam_game_to(&data, &library, &apps, 1).unwrap();
        let old = std::mem::replace(&mut apps[0], steam_app(&tmp, 1, "Moved Here")).folder;
        std::fs::write(old.join("left.ini"), "by a mod").unwrap();
        let install = |apps: &[SteamApp]| managed(&data, apps).unwrap()[0].install.clone();
        assert_eq!(install(&apps).as_ref(), Some(&apps[0].folder));
        assert_eq!(install(&[]).as_ref(), Some(&apps[0].folder), "the record followed");
        std::fs::remove_dir_all(&apps[0].folder).unwrap();
        assert_eq!(install(&apps), None, "neither is there, and the old one is no game any more");
    }
}
