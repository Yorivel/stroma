//! Setups of other mod managers, brought into Stroma: their mods, the mods' order and their profiles.
//!
//! - [`mo2`] reads Mod Organizer 2's instances, [`vortex`] Vortex's games. Both answer with a [`Setup`]; only from their
//!   own files, which are never written to.
//! - [`bring_in`] copies a setup's mods into a game of Stroma's, through the same steps as an install
//!   (`GameSetup::stage_folder`), and makes its profiles. A mod knows where it came from (`ModInfo::imported_from`), so a
//!   second import copies only what isn't there yet: one that was stopped or failed half way is simply done again.
//! - Where the game has an order of its mods of its own ([`stroma_game_api::ModOrder`]) and it says otherwise than the
//!   manager's list, rules make the same mods win ([`order`]).

pub mod mo2;
pub mod moving;
mod order;
mod programs;
pub mod vortex;
pub mod vortex_out;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::MutexGuard;

use serde::{Deserialize, Serialize};

use self::programs::{OtherProgram, OtherPrograms};
use stroma_game_api::GamePlugin;

use crate::error::{io, Error, Result};
use crate::files::{self, name_key, same_name, FolderName};
use crate::library::check::{Judge, Kind as TroubleKind};
use crate::library::load_order::{Entry, LoadOrder, PluginEntry};
use crate::library::mod_info::ModInfo;
use crate::library::GameSetup;
use crate::profile_folders::{self, Kind, Pair};

/// The managers whose setups Stroma reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Manager {
    /// Mod Organizer 2.
    Mo2,
    /// Vortex.
    Vortex,
}

impl Manager {
    /// Its name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Mo2 => "Mod Organizer 2",
            Self::Vortex => "Vortex",
        }
    }
}

/// Which setup is meant, as the interface passes it back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupRef {
    /// Whose it is.
    pub manager: Manager,
    /// The folder it is in: an instance of MO2's, Vortex's own folder.
    pub dir: PathBuf,
    /// The game, by the manager's own name for it.
    pub game: String,
}

/// A mod of a setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherMod {
    /// What the manager knows it by.
    pub id: String,
    /// The name it gets.
    pub name: String,
    /// Its files.
    pub dir: PathBuf,
    /// What is known of it.
    pub info: ModInfo,
}

/// A line of a profile, the mods that win further down (Stroma's order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// A heading.
    Separator(String),
    /// A mod ([`OtherMod::id`]), and whether it is on.
    Mod(String, bool),
}

/// A profile of a setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherProfile {
    /// Its name.
    pub name: String,
    /// Its mods.
    pub lines: Vec<Line>,
    /// The mods in its list whose folders aren't there.
    pub gone: Vec<String>,
    /// That order itself, when it isn't as in the file.
    pub plugins: Option<Vec<u8>>,
    /// Where the manager keeps its order of the game's plugin files ([`stroma_game_api::PluginFiles`]); it may not be there.
    pub plugin_list: Option<PathBuf>,
    /// The profile's own folder, where it keeps its own copy of the game's list of mods.
    pub dir: Option<PathBuf>,
    /// The profile plays with the settings in [`Self::dir`], not the game's shared ones.
    pub own_settings: bool,
    /// The profile has its own saved games, in the folder `saves` in [`Self::dir`].
    pub own_saves: bool,
}

/// A manager's setup of one game.
#[derive(Debug, Clone)]
pub struct Setup {
    /// Which one it is.
    pub at: SetupRef,
    /// The instance's name (MO2 has several).
    pub name: String,
    /// The folder the game is in.
    pub game_folder: Option<PathBuf>,
    /// The mods its profiles list.
    pub mods: Vec<OtherMod>,
    /// The profiles.
    pub profiles: Vec<OtherProfile>,
    /// The programs it runs.
    pub programs: OtherPrograms,
    /// The profile in use.
    pub main: Option<String>,
}

/// The setups on this PC. One that can't be read is logged and left out.
pub fn find() -> Vec<Setup> {
    let mut found = Vec::new();
    for dir in mo2::instances() {
        found.push(mo2::read(&dir));
    }
    for base in vortex::folders() {
        match vortex::read_all(&base) {
            Ok(games) => found.extend(games.into_iter().map(Ok)),
            Err(e) => found.push(Err(e)),
        }
    }
    let read = found.into_iter().filter_map(|setup| {
        setup.inspect_err(|e| log::warn!("another mod manager's setup couldn't be read: {e}")).ok()
    });
    read.filter(|setup| !setup.mods.is_empty()).collect()
}

/// The setup `at`, read now.
pub fn read(at: &SetupRef) -> Result<Setup> {
    match at.manager {
        Manager::Mo2 => mo2::read(&at.dir),
        Manager::Vortex => {
            let games = vortex::read_all(&at.dir)?;
            games.into_iter().find(|s| s.at.game == at.game).ok_or_else(|| Error::not_found("Vortex setup", &at.game))
        }
    }
}

/// How an import's mods came.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Came {
    /// The other manager has them too.
    #[default]
    Copied,
    /// It doesn't have them any more.
    Moved,
    /// They were moved, and moved back since.
    MovedBack,
    /// It has them too, and they are the same files: Stroma is being tried out.
    Trying,
    /// They were tried out, and taken out of Stroma since.
    TakenOut,
}

/// What an import did: told at its end, and kept until the next one ([`Imported::at`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Imported {
    /// When it ended, in seconds since 1970.
    pub when: u64,
    /// The other manager's name, and its setup's.
    pub manager: String,
    /// The setup's name there.
    pub setup: String,
    /// The user stopped it: the mods copied so far stay, and what wasn't at its turn yet is missing.
    pub stopped: bool,
    /// Vortex's mods are in the game's folder still.
    pub deployed: bool,
    /// The one of the profiles that was in use there.
    pub main: Option<String>,
    /// How many mods were in the game already.
    pub already: usize,
    /// The mods copied in now, by the names they have.
    pub mods: Vec<String>,
    /// Those the game gets nothing from as they are (Fix Files sorts them).
    pub to_fix: Vec<String>,
    /// What couldn't be copied, and why.
    pub failed: Vec<(String, String)>,
    /// The mods that the profiles list, though they aren't there: their folders are gone.
    pub gone: Vec<String>,
    /// The profiles made.
    pub profiles: Vec<String>,
    /// Those of them that brought saves of their own.
    pub own_saves: Vec<String>,
    /// Those of them that brought settings of their own.
    pub own_settings: Vec<String>,
    /// Those of them whose order of plugins wasn't there to bring, though their mods have plugins.
    pub unsorted: Vec<String>,
    /// The mods that were on there, but off in the game's own list: off in a profile made.
    pub off: Vec<String>,
    /// Whether the other manager has the mods still.
    pub came: Came,
    /// Those of them whose originals aren't gone, or not all of them, and why.
    pub stay: Vec<(String, String)>,
    /// Why a move was stopped, when it wasn't the user.
    pub because: Option<String>,
    /// The programs that are among the game's tools now.
    pub tools: Vec<String>,
    /// Those that aren't: they name a folder of the other manager's.
    pub tools_left: Vec<String>,
}

impl Imported {
    /// Adds what `before`, which this import went on with, had brought already: the report is of all of it.
    pub fn go_on_from(&mut self, before: Self) {
        let add = |all: &mut Vec<String>, before: Vec<String>| {
            let new: Vec<_> = before.into_iter().filter(|name| !all.contains(name)).collect();
            all.splice(0..0, new);
        };
        self.already = self.already.saturating_sub(before.mods.len());
        add(&mut self.mods, before.mods);
        add(&mut self.to_fix, before.to_fix);
        add(&mut self.profiles, before.profiles);
        add(&mut self.own_saves, before.own_saves);
        add(&mut self.own_settings, before.own_settings);
        add(&mut self.unsorted, before.unsorted);
        add(&mut self.off, before.off);
        add(&mut self.tools, before.tools);
        add(&mut self.gone, before.gone);
        self.main = self.main.take().or(before.main);
    }

    /// Where a game's last one is kept.
    pub fn at(game: &GameSetup) -> PathBuf {
        game.generated_dir().join("Import.toml")
    }
}

impl files::Document for Imported {
    const HEADER: &'static str =
        "What the last import from another mod manager brought into this game: its report in Stroma shows it.
Safe to delete (the report is gone then; the mods and profiles stay).";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("when", "When it ended, in seconds since 1970."),
        ("already", "How many of the mods were here already."),
        ("mods", "The mods copied in."),
        ("to-fix", "Those of them the game gets nothing from as they are."),
        ("failed", "What couldn't be copied, and why."),
        ("gone", "Mods in the other manager's lists whose folders weren't there."),
        ("unsorted", "Profiles whose order of plugins wasn't found."),
        ("off", "Mods that are off because the game's own list had them off."),
        ("came", "\"copied\"; \"moved\": the other manager doesn't have the mods any more; \"moved-back\": it has them again; \
\"trying\": both have the same files; \"taken-out\": they were, and are out of Stroma again."),
        ("stay", "Those of them whose originals are still there, and why."),
        ("tools-left", "Programs that didn't become tools."),
    ];
}

/// A setup's mods against what a game has.
pub struct Compared<'a> {
    /// Those it doesn't have yet, and what they take in bytes.
    pub copy: Vec<(&'a OtherMod, u64)>,
    /// The names of those it has, by their ids.
    pub there: HashMap<&'a str, FolderName>,
}

/// Which of the setup's mods an earlier import brought into `game`.
pub fn compare<'a>(setup: &'a Setup, game: &GameSetup) -> Result<Compared<'a>> {
    let mut from = HashMap::new();
    // (one whose files weren't there to copy when it came in isn't here yet: they may be there now)
    let is_empty = |name: &FolderName| {
        setup.at.manager == Manager::Vortex && vortex_out::came_in_empty(&game.mods_dir().join(name))
    };
    for name in game.mod_names()?.into_iter().filter(|name| !is_empty(name)) {
        if let Some(dir) = game.mod_info(&name).imported_from {
            from.insert(name_key(&dir), name);
        }
    }
    let (mut copy, mut there) = (Vec::new(), HashMap::new());
    for m in &setup.mods {
        match from.get(&name_key(&m.dir.display().to_string())) {
            Some(name) => drop(there.insert(m.id.as_str(), name.clone())),
            None => copy.push((m, files::size_of(&m.dir))),
        }
    }
    Ok(Compared { copy, there })
}

/// Where [`bring_in`] puts a setup, and how.
pub struct Target<'a> {
    /// The game's setup in Stroma.
    pub game: &'a GameSetup,
    /// What the game does with a file.
    pub judge: Judge<'a>,
    /// The game's own list of plugins on this PC, when it has one.
    pub plugin_list: Vec<PathBuf>,
    /// Set to stop it.
    pub stop: &'a AtomicBool,
    /// Takes the game's turn, held while its mods or profiles change.
    pub turn: &'a dyn Fn() -> MutexGuard<'static, ()>,
    /// The mods are moved, not copied.
    pub moving: Option<&'a moving::Moved>,
}

/// Refuses `setup` when the drive of `game` has no room for its `total` bytes.
fn has_room(setup: &Setup, game: &GameSetup, total: u64) -> Result<()> {
    match crate::desktop::disk_space(&game.dir) {
        Some(space) if space.free < total => {
            let (needs, free) = (total.div_ceil(1 << 30), space.free >> 30);
            let reason = format!("it takes {needs} GB, and the drive has {free} GB free");
            Err(Error::refused("Setup", &setup.name, reason))
        }
        _ => Ok(()),
    }
}

/// Copies the mods of `setup` into the game and makes the profiles named in `profiles`. The setup's own files stay as
/// they are. A mod that can't be copied is named, and the others go on; `told`: the bytes copied and to copy.
pub fn bring_in(setup: &Setup, into: &Target, profiles: &[String], told: &mut dyn FnMut(u64, u64)) -> Result<Imported> {
    let game = into.game;
    // (one that a cut left on its way out is here all the same: it would come twice, or be lost with its list)
    for moved in moving::Moved::all(game) {
        let _turn = (into.turn)();
        moved.recover(game)?;
    }
    let was_empty = game.mod_names()?.is_empty();
    let Compared { copy, there: mut names } = compare(setup, game)?;
    let made = into.moving.map_or(&[][..], |moving| &moving.note.made);
    let is_made = |name: &String| made.iter().any(|(there, _)| there == name);
    let wanted = || setup.profiles.iter().filter(|p| profiles.contains(&p.name) && !is_made(&p.name));
    let saves: u64 = wanted().filter_map(|p| saves_of(p, into)).map(|(dir, _)| files::size_of(&dir)).sum();
    let total = copy.iter().map(|(_, size)| size).sum::<u64>() + saves;
    if into.moving.is_none() {
        has_room(setup, game, total)?;
        // (they are copies now: a list of an earlier move doesn't speak of them any more)
        for moved in moving::Moved::all(game) {
            copy.iter().try_for_each(|(m, _)| moved.forget(&m.dir))?;
        }
    }
    let (manager, name) = (setup.at.manager.name().to_owned(), setup.name.clone());
    let mut done = Imported { manager, setup: name, already: names.len(), ..Imported::default() };
    done.gone = wanted().flat_map(|p| p.gone.iter().cloned()).collect();
    done.gone.sort();
    done.gone.dedup();
    // (made before it was cut short: they came with this import all the same)
    let there_still = game.profile_names()?;
    for (there, here) in made.iter().filter(|(_, here)| there_still.iter().any(|name| **name == **here)) {
        done.profiles.push(here.clone());
        if setup.main.as_ref() == Some(there) {
            done.main = Some(here.clone());
        }
    }
    if into.moving.is_some_and(moving::Moved::is_trial) {
        done.came = Came::Trying;
    } else if let Some(moving) = into.moving {
        done.came = Came::Moved;
        done.stay = settled(moving, setup, game, &names)?;
    }
    let mut before: u64 = copy.iter().map(|(_, size)| size).sum();
    if !bring_mods(&copy, setup.at.manager, into, &mut names, &mut done, &mut |bytes| told(bytes.min(total), total)) {
        return Ok(done);
    }
    // (all of them before a profile is made: a cancelled import makes none, so the next one makes none twice)
    let mut copied = Vec::new();
    for profile in wanted() {
        let saves = copy_saves(profile, into, &mut |bytes| {
            before += bytes;
            told(before.min(total), total);
        });
        if matches!(saves, Err(Error::Stopped)) {
            done.stopped = true;
            return Ok(done);
        }
        copied.push((profile, saves));
    }
    for (profile, saves) in copied {
        let mut order = order_of(profile, &names);
        match plugins_of(setup, profile, into, &names) {
            Some(plugins) => order.plugins = plugins,
            None => done.unsorted.push(profile.name.clone()),
        }
        let _turn = (into.turn)();
        let made = make_profile(game, &profile.name, setup.at.manager, was_empty, &order)?.to_string();
        if setup.main.as_ref() == Some(&profile.name) {
            done.main = Some(made.clone());
        }
        // (the mods and their order are in: without these the profile is still a whole one)
        let more =
            order::follow_games_order(into, &made, order::list_of(setup, profile, into).as_deref()).and_then(|off| {
                done.off.extend(off);
                bring_settings(profile, into, &made)
            });
        match saves.and_then(|saves| saves.map(|saves| saves.put_into(game, &made)).transpose()) {
            Ok(brought) => done.own_saves.extend(brought.map(|()| made.clone())),
            Err(e) => {
                log::warn!("import: {made}: its saves: {e}");
                done.failed.push((made.clone(), format!("its saves didn't come along: {e}")));
            }
        }
        match more {
            Ok(brought) => done.own_settings.extend(brought.then(|| made.clone())),
            Err(e) => {
                log::warn!("import: {made}: {e}");
                done.failed.push((made.clone(), format!("its order or settings didn't come along: {e}")));
            }
        }
        if let Some(moving) = into.moving {
            moving.made(&profile.name, &made)?;
        }
        done.profiles.push(made);
    }
    if let Some(folder) = into.judge.game.or(setup.game_folder.as_deref()).filter(|_| !setup.programs.list.is_empty()) {
        match programs::bring(&setup.programs, into, folder, &names) {
            Ok((added, left)) => (done.tools, done.tools_left) = (added, left),
            Err(e) => {
                log::warn!("import: the programs: {e}");
                done.failed.push(("Tools".into(), e.to_string()));
            }
        }
    }
    done.off.sort();
    done.off.dedup();
    Ok(done)
}

/// Gives the profile `made` the settings of its own that `profile` had there; whether it has some now.
fn bring_settings(profile: &OtherProfile, into: &Target, made: &str) -> Result<bool> {
    let (Some(plugin), Some(from)) = (into.judge.plugin, &profile.dir) else { return Ok(false) };
    let to = into.game.profile_dir(&FolderName::new(made)?);
    settings_into(&to, &profile_folders::pairs(plugin, Kind::Settings, &to), profile, from)
}

/// Fills the settings `pairs` of the profile at `to` with those that `profile` had in its folder `from`. One that had only
/// its own saves gets settings too where the shared ones would send the game to Mod Organizer 2's folder for them.
fn settings_into(to: &Path, pairs: &[Pair], profile: &OtherProfile, from: &Path) -> Result<bool> {
    let name = |pair: &Pair| pair.own.file_name().unwrap_or_default().to_owned();
    let theirs = |pair: &Pair| Some(from.join(name(pair))).filter(|at| profile.own_settings && at.is_file());
    let sent_away = |pair: &Pair| std::fs::read(&pair.real).is_ok_and(|text| mo2::without_its_saves(&text).is_some());
    let needed = |pair: &Pair| pair.file && (theirs(pair).is_some() || (profile.own_saves && sent_away(pair)));
    if profile_folders::has(to, Kind::Settings) || !pairs.iter().any(needed) {
        return Ok(false);
    }
    profile_folders::start_with(to, Kind::Settings, |new| {
        for pair in pairs {
            // (what the other manager's profile has none of is as the game has it now)
            let (source, to) = (theirs(pair).unwrap_or_else(|| pair.real.clone()), new.join(name(pair)));
            if pair.file && source.is_file() {
                let text = std::fs::read(&source).map_err(io("read", &source))?;
                let text = mo2::without_its_saves(&text).unwrap_or(text);
                std::fs::write(&to, text).map_err(io("write", &to))?;
                // (read-only is how players keep the game from changing one)
                let permissions = std::fs::metadata(&source).map_err(io("read", &source))?.permissions();
                std::fs::set_permissions(&to, permissions).map_err(io("change", &to))?;
            } else if !pair.file && source.is_dir() {
                files::copy_dir(&source, &to)?;
            }
        }
        Ok(())
    })?;
    Ok(true)
}

/// The folder with the saves of its own that `profile` had there, and the name that folder has in a profile of Stroma's;
/// None where it shares the game's, or the game keeps its saves in more than one folder.
fn saves_of(profile: &OtherProfile, into: &Target) -> Option<(PathBuf, String)> {
    let dir = profile.dir.as_ref().filter(|_| profile.own_saves)?.join("saves");
    let [place] = into.judge.plugin?.profile_folders().saves else { return None };
    let name = place.rsplit('\\').next().filter(|name| *name != "*")?;
    Some((dir, name.to_owned()))
}

/// A profile's saves, copied beside the game's mods and not in a profile yet. Dropped before that, they are gone.
struct CopiedSaves {
    at: PathBuf,
    name: String,
}

impl CopiedSaves {
    /// Makes them the own ones of the profile `made`.
    fn put_into(self, game: &GameSetup, made: &str) -> Result<()> {
        let to = game.profile_dir(&FolderName::new(made)?);
        if profile_folders::has(&to, Kind::Saves) {
            return Err(Error::refused("Profile", made, "it has saves of its own already"));
        }
        profile_folders::start_with(&to, Kind::Saves, |new| {
            files::rename(&self.at, &new.join(&self.name)).map_err(io("move", &self.at))
        })
    }
}

impl Drop for CopiedSaves {
    fn drop(&mut self) {
        if let Err(e) = files::missing_ok(std::fs::remove_dir_all(&self.at)) {
            log::warn!("{} couldn't be cleared: {e}", self.at.display());
        }
    }
}

/// Copies the saves of its own that `profile` had there; `copied`: the bytes so far.
fn copy_saves(profile: &OtherProfile, into: &Target, copied: &mut dyn FnMut(u64)) -> Result<Option<CopiedSaves>> {
    let Some((from, name)) = saves_of(profile, into) else { return Ok(None) };
    let saves = CopiedSaves { at: into.game.staging_place(), name };
    std::fs::create_dir_all(&saves.at).map_err(io("create", &saves.at))?;
    // (none yet: the profile starts without any)
    if from.is_dir() && !files::copy_dir_with(&from, &saves.at, into.stop, copied)? {
        return Err(Error::Stopped);
    }
    Ok(Some(saves))
}

/// Brings the mods of `copy` in, one after the other, and adds them to `names` and to what is `done`. False: it was stopped.
fn bring_mods<'a>(
    copy: &[(&'a OtherMod, u64)],
    from: Manager,
    into: &Target,
    names: &mut HashMap<&'a str, FolderName>,
    done: &mut Imported,
    told: &mut dyn FnMut(u64),
) -> bool {
    let mut before = 0;
    for &(m, size) in copy {
        // (one that is only tried out stays as it is there)
        if let Some(why) = into.moving.filter(|moving| !moving.is_trial()).and_then(|_| moving::busy()) {
            (done.stopped, done.because) = (true, Some(why.to_owned()));
            return false;
        }
        if into.stop.load(std::sync::atomic::Ordering::Relaxed) {
            done.stopped = true;
            return false;
        }
        let mut so_far = before;
        let copied = bring_mod(m, from, into, &mut |bytes| {
            so_far += bytes;
            told(so_far);
        });
        match copied {
            Ok(CameIn { name, fix, stays, waits }) => {
                done.stay.extend(stays.map(|why| (name.to_string(), why)));
                if fix {
                    done.to_fix.push(name.to_string());
                }
                done.mods.push(name.to_string());
                names.insert(m.id.as_str(), name);
                if let Some(why) = waits {
                    (done.stopped, done.because) = (true, Some(why.to_owned()));
                    return false;
                }
            }
            Err(Error::Stopped) => {
                done.stopped = true;
                return false;
            }
            Err(e) => {
                log::warn!("import: {}: {e}", m.name);
                // (its drive or the library's is away: none of the others would come in either)
                let library = &into.game.dir;
                if let Some(folder) = [m.dir.parent(), Some(library)].into_iter().flatten().find(|dir| !dir.is_dir()) {
                    let because = format!("{} isn't there any more: is its drive connected?", folder.display());
                    (done.stopped, done.because) = (true, Some(because));
                    return false;
                }
                done.failed.push((m.name.clone(), e.to_string()));
            }
        }
        before += size;
        told(before);
    }
    true
}

/// Finishes the moves that were cut short, of the mods that are here (`names`): those whose originals stay, and why.
fn settled(
    moving: &moving::Moved,
    setup: &Setup,
    game: &GameSetup,
    names: &HashMap<&str, FolderName>,
) -> Result<Vec<(String, String)>> {
    let mut stay = moving.settle(game)?;
    let is_there = |id: &str| setup.mods.iter().any(|m| m.id == id && m.dir.exists() && !mo2::is_overwrite(m));
    let copies = names.iter().filter(|(id, name)| is_there(id) && !stay.iter().any(|(told, _)| told == name.as_str()));
    let copies: Vec<_> = copies.map(|(_, name)| (name.to_string(), "it was copied in earlier".to_owned())).collect();
    stay.extend(copies);
    stay.sort();
    Ok(stay)
}

/// A mod that is in.
pub struct CameIn {
    /// What it is called here.
    pub name: FolderName,
    /// The game gets nothing from it as it is.
    pub fix: bool,
    /// Why its original isn't gone, or not all of it, for one that was meant to be moved.
    pub stays: Option<String>,
    /// Why nothing of its original could be deleted yet: the move stops here, and goes on with that.
    pub waits: Option<&'static str>,
}

/// Copies or moves one mod in ([`copy_mod`]).
fn bring_mod(m: &OtherMod, from: Manager, into: &Target, copied: &mut dyn FnMut(u64)) -> Result<CameIn> {
    let Some(moving) = into.moving else { return copy_mod(m, from, into, copied, &|_| Ok(())) };
    let is_overwrite = mo2::is_overwrite(m);
    let why = if is_overwrite {
        None
    } else {
        match moving.bring(m, into, copied)? {
            moving::Brought::In(came) => return Ok(came),
            moving::Brought::OnlyCopied(why) => Some(why),
        }
    };
    moving.forget(&m.dir)?;
    crate::mover::has_room(&into.game.dir, files::size_of(&m.dir))?;
    let originals = moving.is_trial().then(|| moving::Moved::originals(&m.dir));
    // (its lists before the mod: cut short in between, the trial's end wouldn't know of it)
    let list =
        |at: &Path| originals.as_ref().map_or(Ok(()), |originals| moving.copied(&m.dir, originals.as_deref(), at));
    let came = copy_mod(m, from, into, copied, &list)?;
    Ok(CameIn { stays: why.filter(|_| !moving.is_trial()), ..came })
}

/// Copies one mod in. `list`: called with the folder it is ready in, before it gets its place.
fn copy_mod(
    m: &OtherMod,
    from: Manager,
    into: &Target,
    copied: &mut dyn FnMut(u64),
    list: &dyn Fn(&Path) -> Result<()>,
) -> Result<CameIn> {
    if from == Manager::Vortex && vortex_out::has_moved(&m.dir)? {
        let why = "its files are in the game's folder, where Vortex moved them: take Vortex's mods out of there, then \
                   import again";
        return Err(Error::refused("Mod", m.name.clone(), why));
    }
    let known = ModInfo { imported_from: Some(m.dir.display().to_string()), ..m.info.clone() };
    // (Mod Organizer 2 gives the game all of a mod in there, also a folder nobody knows: a plugin's pictures, a tool)
    let all_in = into.judge.plugin.and_then(GamePlugin::mods_start_in).filter(|_| from == Manager::Mo2);
    let staged = into.game.stage_folder(&m.dir, known, all_in, into.judge, into.stop, copied)?;
    // (an empty one is there for a tool to write into)
    let fix = staged.look().trouble.as_ref().is_some_and(|t| t.kind != TroubleKind::Empty);
    list(&staged.root())?;
    crate::mover::cut();
    let name = {
        let _turn = (into.turn)();
        let name = into.game.free_mod_name(&files::to_folder_name(&m.name, "Mod"))?;
        into.game.finish(staged, &name, false)?;
        name
    };
    crate::mover::cut();
    Ok(CameIn { name, fix, stays: None, waits: None })
}

/// The profile's order of the game's plugin files, by the first list that names one its mods bring; None: no list does.
/// Vortex keeps that of the profile in use in the game's own list, and in the profile's only what it was when another one
/// was last switched to; its Purge Mods may empty the former.
fn plugins_of(
    setup: &Setup,
    profile: &OtherProfile,
    into: &Target,
    names: &HashMap<&str, FolderName>,
) -> Option<Vec<PluginEntry>> {
    let Some(files) = into.judge.plugin.and_then(|p| p.plugin_files()) else { return Some(Vec::new()) };
    let on = |m: &&OtherMod| profile.lines.iter().any(|l| matches!(l, Line::Mod(id, true) if *id == m.id));
    // (a mod that was moved is only here)
    let dir_of = |m: &OtherMod| match names.get(m.id.as_str()).filter(|_| !m.dir.exists()) {
        Some(name) => into.game.mods_dir().join(name),
        None => m.dir.clone(),
    };
    let brought: HashSet<String> = setup
        .mods
        .iter()
        .filter(on)
        .flat_map(|m| files::files_in(&dir_of(m)).unwrap_or_default())
        .filter_map(|(file, _)| file.file_name().map(|name| name_key(&name.to_string_lossy())))
        .filter(|name| files.endings.iter().any(|ending| name.ends_with(&name_key(ending))))
        .collect();
    if brought.is_empty() {
        return Some(Vec::new());
    }
    let kept = profile.plugins.as_deref().map(crate::plugin_files::order_in);
    let is_in_use = setup.at.manager == Manager::Vortex && setup.main.as_ref() == Some(&profile.name);
    let lists = into.plugin_list.iter().filter(|_| is_in_use).chain(&profile.plugin_list);
    let read = |list: &PathBuf| match files::missing_ok(std::fs::read(list)) {
        Ok(text) => text.map(|text| crate::plugin_files::order_in(&text)),
        Err(e) => {
            log::warn!("import: {}: {e}", list.display());
            None
        }
    };
    kept.into_iter()
        .chain(lists.filter_map(read))
        .find(|order| order.iter().any(|p| brought.contains(&name_key(&p.name))))
}

/// The profile's order with the names the mods have in Stroma; a mod that isn't there is left out.
fn order_of(profile: &OtherProfile, names: &HashMap<&str, FolderName>) -> LoadOrder {
    let entry = |line: &Line| match line {
        Line::Separator(label) => files::label(label).ok().map(|label| Entry::Separator { label }),
        Line::Mod(id, enabled) => {
            names.get(id.as_str()).map(|name| Entry::Mod { name: name.clone(), enabled: *enabled, choice: None })
        }
    };
    LoadOrder { entries: profile.lines.iter().filter_map(entry).collect(), ..LoadOrder::default() }
}

/// Makes the profile `name` with `order`. One of that name that is there keeps its own list and the new one says where it
/// is from, unless the game had no mods at all (`fresh`): that is only the empty one a new game starts with.
fn make_profile(game: &GameSetup, name: &str, from: Manager, fresh: bool, order: &LoadOrder) -> Result<FolderName> {
    let wanted = files::to_folder_name(name, "Imported");
    let there = game.profile_names()?;
    let taken = |n: &FolderName| there.iter().any(|p| same_name(p, n));
    let made = if !taken(&wanted) {
        game.create_profile(&wanted)?
    } else if fresh && game.saved_load_order(&wanted)?.enabled_count() == 0 {
        game.existing_profile(&wanted)?
    } else {
        let named = FolderName::new(&format!("{wanted} ({})", from.name()))?;
        let mut free = named.clone();
        for n in 2.. {
            if !taken(&free) {
                break;
            }
            free = FolderName::new(&format!("{named} ({n})"))?;
        }
        game.create_profile(&free)?
    };
    game.save_load_order(&made, order)?;
    game.load_order(&made)?; // (the game's other mods join it, off)
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Document as _;
    use crate::testing::files;

    /// A game in Stroma, as Cyberpunk 2077 has its mods.
    fn game(tmp: &tempfile::TempDir) -> GameSetup {
        let game = GameSetup::at(tmp.path().join("Library").join("Game"));
        game.create_folders().unwrap();
        game
    }

    fn import(setup: &Setup, game: &GameSetup, profiles: &[&str], stop: &AtomicBool) -> Imported {
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let judge = Judge { plugin: crate::games::plugin_for(1_091_500), game: None };
        let target =
            Target { game, judge, plugin_list: Vec::new(), stop, turn: &|| TURN.lock().unwrap(), moving: None };
        let profiles: Vec<String> = profiles.iter().map(|p| (*p).to_owned()).collect();
        bring_in(setup, &target, &profiles, &mut |done, total| assert!(done <= total)).unwrap()
    }

    /// A profile's order as text: `# Heading`, `+On`, `-Off`.
    fn order(game: &GameSetup, profile: &str) -> Vec<String> {
        let order = game.saved_load_order(&FolderName::new(profile).unwrap()).unwrap();
        let line = |e: &Entry| match e {
            Entry::Separator { label } => format!("# {label}"),
            Entry::Mod { name, enabled, .. } => format!("{}{name}", if *enabled { '+' } else { '-' }),
        };
        order.entries.iter().map(line).collect()
    }

    fn organizer(tmp: &tempfile::TempDir) -> PathBuf {
        let dir = tmp.path().join("MO2");
        files(
            &dir,
            &[
                ("ModOrganizer.ini", "[General]\r\ngameName=Cyberpunk 2077\r\ngamePath=@ByteArray(C:\\\\Games\\\\Night City)\r\nselected_profile=@ByteArray(Main)\r\n\r\n[Settings]\r\nmod_directory=%BASE_DIR%/my mods\r\n"),
                ("my mods/Roads/archive/pc/mod/roads.archive", "roads"),
                ("my mods/Roads/meta.ini", "[General]\nmodid=107\nversion=1.2\ncomments=my \\\"note\\\"\n[installedFiles]\n1\\modid=107\n1\\fileid=55\n"),
                ("my mods/Rain/loose.archive", "rain"),
                ("my mods/Rain/r6/tweaks/rain.yaml.mohidden", "hidden"),
                ("my mods/Papers/readme.txt", "nothing for the game"),
                ("my mods/Looks_separator/meta.ini", ""),
                ("overwrite/r6/cache/made.txt", "by a tool"),
                ("profiles/Main/modlist.txt", "# This file was automatically generated\r\n+Rain\r\n-Papers\r\n-Looks_separator\r\n+Roads\r\n+Gone\r\n*DLC: Phantom\r\n"),
                ("profiles/Default/modlist.txt", "-Rain\n+Roads\n"),
            ],
        );
        dir
    }

    #[test]
    fn an_mo2_instance_comes_in_whole_and_once() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, game) = (organizer(&tmp), game(&tmp));
        let before = crate::files::files_in(&dir).unwrap().len();
        let setup = mo2::read(&dir).unwrap();
        assert_eq!(setup.game_folder.as_deref(), Some(Path::new(r"C:\Games\Night City")));
        assert_eq!((setup.mods.len(), setup.main.as_deref()), (4, Some("Main")));

        let go = AtomicBool::new(false);
        let done = import(&setup, &game, &["Main", "Default"], &go);
        assert_eq!((done.mods.len(), done.already, done.failed.len()), (4, 0, 0));
        assert_eq!(done.to_fix, ["Papers"]);
        assert_eq!(done.main.as_deref(), Some("Main"));
        assert_eq!((&*done.manager, &*done.gone), ("Mod Organizer 2", &["Gone".to_owned()][..]), "listed, not there");
        let kept = Imported::at(&game);
        done.write(&kept).unwrap();
        assert_eq!(Imported::read(&kept).unwrap(), Some(done), "its report is as it was");
        let over = "+Overwrite (Mod Organizer 2)";
        assert_eq!(order(&game, "Main"), ["+Roads", "# Looks", "-Papers", "+Rain", over], "the winner last");
        assert_eq!(order(&game, "Default"), ["+Roads", "-Rain", over, "-Papers"], "the new game's empty one is used");
        let roads = game.mod_info(&FolderName::new("Roads").unwrap());
        assert_eq!(
            (roads.nexus_id, roads.nexus_file_id, roads.notes.as_deref()),
            (Some(107), Some(55), Some("my \"note\""))
        );
        let mods = game.mods_dir();
        assert!(mods.join(r"Roads\archive\pc\mod\roads.archive").is_file() && !mods.join(r"Roads\meta.ini").exists());
        assert!(mods.join(r"Rain\archive\pc\mod\loose.archive").is_file(), "laid out as an install's");
        assert!(mods.join(r"Rain\r6\tweaks\rain.yaml.mohidden").is_file(), "hidden still");
        assert_eq!(crate::files::files_in(&dir).unwrap().len(), before, "the instance is as it was");

        let again = import(&setup, &game, &["Main"], &go);
        assert_eq!((again.mods.len(), again.already), (0, 4), "nothing twice");
        // (nor one that was updated in Stroma since)
        let newer =
            game.stage_folder(&dir.join("my mods/Rain"), ModInfo::default(), None, Judge::default(), &go, &mut |_| {});
        game.finish(newer.unwrap(), &FolderName::new("Rain").unwrap(), false).unwrap();
        assert_eq!(import(&setup, &game, &[], &go).already, 4);
        assert_eq!(again.profiles, ["Main (Mod Organizer 2)"], "the first keeps its own list");
    }

    #[test]
    fn a_game_with_an_order_of_its_own_keeps_it() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, folder, game) = (tmp.path().join("MO2"), tmp.path().join("Witcher"), game(&tmp));
        let own = "function A()\n{\n\tx = 1;\n}\n";
        let (one, two, three) = (own.replace('1', "10"), own.replace('1', "20"), own.replace('1', "30"));
        files(&folder, &[("content/content0/scripts/a.ws", own)]);
        files(
            &dir,
            &[
                ("ModOrganizer.ini", "[General]\ngameName=The Witcher 3: Wild Hunt\nselected_profile=Main\n"),
                ("mods/One/Mods/modOne/content/scripts/a.ws", &one),
                ("mods/Two/modTwo/content/scripts/a.ws", &two),
                ("mods/Three/Mods/modThree/content/scripts/a.ws", &three),
                ("mods/Alone/root/bin/x64_dx12/a.asi", "code"),
                ("profiles/Main/modlist.txt", "+Alone\n+Three\n+Two\n+One\n"),
                (
                    "profiles/Main/mods.settings",
                    "[modThree]\nEnabled=1\nPriority=3\n[modOne]\nPriority=1\n[modTwo]\nPriority=2\n",
                ),
                ("profiles/Main/settings.ini", "[General]\nLocalSettings=true\n"),
                ("profiles/Main/input.settings", "its own keys"),
            ],
        );
        let setup = mo2::read(&dir).unwrap();
        let judge = Judge { plugin: crate::games::plugin_for(292_030), game: Some(&folder) };
        let turn = std::sync::Mutex::new(());
        let turn: &'static std::sync::Mutex<()> = Box::leak(Box::new(turn));
        let stop = AtomicBool::new(false);
        let target = Target {
            game: &game,
            judge,
            plugin_list: Vec::new(),
            stop: &stop,
            turn: &|| turn.lock().unwrap(),
            moving: None,
        };
        let done = bring_in(&setup, &target, &["Main".to_owned()], &mut |_, _| ()).unwrap();
        assert_eq!((done.failed, done.to_fix), (vec![], vec![]));
        assert_eq!(order(&game, "Main"), ["+One", "+Two", "+Three", "+Alone"], "the list as it was");
        assert!(game.mods_dir().join(r"Alone\bin\x64_dx12\a.asi").is_file(), "its root is the game's folder");
        let profile = FolderName::new("Main").unwrap();
        let settings = game.profile_dir(&profile).join(r"Settings\input.settings");
        assert_eq!(std::fs::read_to_string(settings).unwrap(), "its own keys");

        let list = game.saved_load_order(&profile).unwrap();
        let (index, layers) = crate::session::compile(&game, &list, &folder, judge.plugin).unwrap();
        let over = crate::session::wins_over(&list, &layers);
        let mod_files = crate::session::mod_files(&index, &layers, &over);
        let clashes = judge.plugin.unwrap().clashes(&folder, &mod_files, &game.generated_dir());
        let sides =
            |c: &stroma_game_api::Clash| [&c.won, &c.lost].map(|s| crate::session::owner(&layers[s.order]).to_owned());
        assert_eq!(clashes.found.iter().map(sides).collect::<Vec<_>>(), [["One", "Two"], ["One", "Three"]]);
    }

    #[test]
    fn a_stopped_import_goes_on_where_it_was() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, game) = (organizer(&tmp), game(&tmp));
        let setup = mo2::read(&dir).unwrap();
        let done = import(&setup, &game, &["Main"], &AtomicBool::new(true));
        assert!(done.stopped && done.mods.is_empty() && done.profiles.is_empty());
        assert_eq!(game.profile_names().unwrap().len(), 1, "no half profile");
        // (a mod of the user's own of the same name stays as it is)
        files(&game.mods_dir(), &[("Rain/archive/pc/mod/own.archive", "mine")]);
        let done = import(&setup, &game, &["Main"], &AtomicBool::new(false));
        assert!(done.mods.contains(&"Rain (2)".to_owned()) && !done.stopped);
        assert!(game.mods_dir().join(r"Rain\archive\pc\mod\own.archive").is_file());
        assert!(order(&game, "Main").contains(&"-Rain".to_owned()), "the game's other mods join it, off");
    }

    #[test]
    fn vortex_comes_in_by_its_rules() {
        let tmp = tempfile::tempdir().unwrap();
        let (base, game) = (tmp.path().join("Vortex"), game(&tmp));
        vortex::tests::write_state(&base, &tmp.path().join("Staging"));
        let mut all = vortex::read_all(&base).unwrap();
        assert_eq!(all.len(), 1, "a game without mods isn't listed");
        let setup = all.remove(0);
        assert_eq!(setup.game_folder.as_deref(), Some(Path::new(r"C:\Games\Night City")));
        let its = |list: &str| Some(base.join("cyberpunk2077").join("profiles").join(list).join("plugins.txt"));
        assert!(setup.profiles.iter().any(|p| p.plugin_list == its("bbb")));
        let done = import(&setup, &game, &["Default", "Default (2)"], &AtomicBool::new(false));
        assert_eq!((done.mods.len(), done.failed.len(), done.main.as_deref()), (3, 0, Some("Default (2)")));
        assert_eq!(order(&game, "Default"), ["-Cool Rain", "+My Roads", "+Patch"], "Rain before Roads, by its rule");
        assert_eq!(order(&game, "Default (2)"), ["+Cool Rain", "-My Roads", "-Patch"]);
        let roads = game.mod_info(&FolderName::new("My Roads").unwrap());
        assert_eq!((roads.nexus_id, roads.version.as_deref()), (Some(107), Some("1.2")));
        let rain = game.mod_info(&FolderName::new("Cool Rain").unwrap());
        assert!(rain.source.is_some_and(|a| a.ends_with(r"downloads\cyberpunk2077\Rain-9-1.zip")));
        assert_eq!(rain.fomod[0].chosen, ["Dark"], "what its installer was answered there");
        assert_eq!(game.mod_info(&FolderName::new("Patch").unwrap()).source, None, "never a way out of the downloads");
        assert!(!game.mods_dir().join(r"My Roads\__folder_managed_by_vortex").exists());
        // (one whose files Vortex moved into the game's folder doesn't come in without them)
        std::fs::remove_dir_all(game.mods_dir().join("Patch")).unwrap();
        let mark = serde_json::json!({ "target": base.join("state.v2").join("CURRENT") }).to_string();
        files(&tmp.path().join("Staging"), &[("Patch-12-1-0-1600000001/r6/tweaks/b.yaml.vortex_lnk", &mark)]);
        let done = import(&setup, &game, &["Default"], &AtomicBool::new(false));
        assert!(done.mods.is_empty() && done.failed[0].1.contains("where Vortex moved them"), "{:?}", done.failed);
        // (and one that came in without them, as until 0.66.0, comes in once more)
        files(&game.mods_dir(), &[("Cool Rain/r6/tweaks/c.yaml.vortex_lnk", &mark)]);
        assert_eq!(import(&setup, &game, &["Default"], &AtomicBool::new(false)).mods, ["Cool Rain (2)"]);
        assert_eq!(import(&setup, &game, &["Default"], &AtomicBool::new(false)).mods, [""; 0]);
        let gone: Vec<_> = setup.profiles.iter().map(|p| (&*p.name, p.gone.len())).collect();
        assert_eq!(gone, [("Default", 1), ("Default (2)", 0)], "on, but its files are gone");
        assert!(base.join("state.v2").is_dir() && vortex::read_all(&base).is_ok(), "its own is left alone");
    }

    /// The profile's plugins as text: `*On.esp`, `Off.esp`.
    fn plugins(game: &GameSetup, profile: &str) -> Vec<String> {
        let order = game.saved_load_order(&FolderName::new(profile).unwrap()).unwrap();
        order.plugins.iter().map(|p| format!("{}{}", if p.enabled { "*" } else { "" }, p.name)).collect()
    }

    fn import_skyrim(setup: &Setup, game: &GameSetup, profiles: &[&str], list: &Path) -> Imported {
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let judge = Judge { plugin: crate::games::plugin_for(489_830), game: None };
        let (stop, plugin_list) = (AtomicBool::new(false), vec![list.to_owned()]);
        let target = Target { game, judge, plugin_list, stop: &stop, turn: &|| TURN.lock().unwrap(), moving: None };
        let profiles: Vec<String> = profiles.iter().map(|p| (*p).to_owned()).collect();
        bring_in(setup, &target, &profiles, &mut |_, _| {}).unwrap()
    }

    #[test]
    fn what_the_games_own_list_had_off_comes_in_off() {
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let tmp = tempfile::tempdir().unwrap();
        let (dir, game) = (tmp.path().join("MO2"), game(&tmp));
        files(
            &dir,
            &[
                ("ModOrganizer.ini", "[General]\ngameName=The Witcher 3\nselected_profile=Main\n"),
                ("mods/One/Mods/modOne/content/a.bundle", "x"),
                ("mods/Both/Mods/modA/content/b.bundle", "x"),
                ("mods/Both/Mods/modB/content/c.bundle", "x"),
                ("mods/Fine/Mods/modFine/content/d.bundle", "x"),
                ("profiles/Main/modlist.txt", "+Fine\n+Both\n+One\n"),
                (
                    "profiles/Main/mods.settings",
                    "[modOne]\nEnabled=0\nPriority=0\n[modA]\nEnabled=0\nPriority=1\n[modB]\nEnabled=1\nPriority=2\n",
                ),
            ],
        );
        let setup = mo2::read(&dir).unwrap();
        let folder = tmp.path().join("The Witcher 3");
        std::fs::create_dir_all(&folder).unwrap();
        let judge = Judge { plugin: crate::games::plugin_for(292_030), game: Some(&folder) };
        let stop = AtomicBool::new(false);
        let turn = &|| TURN.lock().unwrap();
        let target = Target { game: &game, judge, plugin_list: Vec::new(), stop: &stop, turn, moving: None };
        let done = bring_in(&setup, &target, &["Main".to_owned()], &mut |_, _| {}).unwrap();
        assert_eq!((done.off, done.failed), (vec!["One".to_owned()], Vec::new()));
        assert_eq!(order(&game, &done.profiles[0]), ["-One", "+Both", "+Fine"], "one of Both's two was on");
    }

    #[test]
    fn skyrims_plugins_keep_their_order() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, game) = (tmp.path().join("MO2"), game(&tmp));
        files(
            &dir,
            &[
                ("ModOrganizer.ini", "[General]\ngameName=Skyrim Special Edition\nselected_profile=Main\n"),
                ("mods/Homes/Homes.esp", "x"),
                ("mods/Homes/Patch.esp", "x"),
                ("mods/Weather/Weather.esp", "x"),
                ("mods/Music/music/a.xwm", "x"),
                ("profiles/Main/modlist.txt", "+Weather\n+Homes\n+Music\n"),
                ("profiles/Main/plugins.txt", "# made by a tool\r\n*Weather.esp\r\nPatch.esp\r\n*Homes.esp\r\n"),
                ("profiles/New/modlist.txt", "+Weather\n-Homes\n"),
                ("profiles/Quiet/modlist.txt", "-Weather\n-Homes\n+Music\n"),
            ],
        );
        let setup = mo2::read(&dir).unwrap();
        // (the game's own list isn't Mod Organizer 2's)
        let own = tmp.path().join("Plugins.txt");
        std::fs::write(&own, "*Homes.esp\r\n*Weather.esp\r\n").unwrap();
        let done = import_skyrim(&setup, &game, &["Main", "New", "Quiet"], &own);
        assert_eq!((done.mods.len(), done.failed.len(), done.to_fix.len()), (3, 0, 0));
        assert_eq!(plugins(&game, "Main"), ["*Weather.esp", "Patch.esp", "*Homes.esp"]);
        assert!(plugins(&game, "New").is_empty() && plugins(&game, "Quiet").is_empty());
        assert_eq!(done.unsorted, ["New"], "one without plugins has nothing to sort");
    }

    #[test]
    fn a_skyrim_profiles_own_saves_and_settings_come_along() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, game) = (tmp.path().join("MO2"), game(&tmp));
        let redirect = "[General]\r\nsLocalSavePath=__MO_Saves\\\r\nsLanguage=ENGLISH\r\n";
        files(
            &dir,
            &[
                ("ModOrganizer.ini", "[General]\ngameName=Skyrim Special Edition\nselected_profile=Main\n"),
                ("mods/Music/music/a.xwm", "x"),
                ("mods/Music/meta.ini", "[General]\ninstallationFile=Music 1.7z\n"),
                ("downloads/Music 1.7z", "x"),
                ("profiles/Main/modlist.txt", "+Music\n"),
                ("profiles/Main/settings.ini", "[General]\nLocalSaves=true\nLocalSettings=true\n"),
                ("profiles/Main/skyrim.ini", "[General]\r\nsIntroSequence=\r\n"),
                ("profiles/Main/skyrimcustom.ini", redirect),
                ("profiles/Main/saves/Save1.ess", "one"),
                ("profiles/Main/saves/Save1.skse", "more"),
                ("profiles/Shared/modlist.txt", "+Music\n"),
                ("profiles/Shared/settings.ini", "[General]\nLocalSaves=false\nLocalSettings=false\n"),
                ("profiles/Shared/saves/Old.ess", "from when it had its own"),
            ],
        );
        // (as a player keeps the game from changing it)
        let ini = dir.join("profiles/Main/skyrim.ini");
        let mut permissions = std::fs::metadata(&ini).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&ini, permissions).unwrap();

        let own = tmp.path().join("Plugins.txt");
        let done = import_skyrim(&mo2::read(&dir).unwrap(), &game, &["Main", "Shared"], &own);
        assert_eq!(done.failed, Vec::new());
        let archive = game.mod_info(&FolderName::new("Music").unwrap()).source;
        assert_eq!(archive.map(PathBuf::from), Some(dir.join(r"downloads\Music 1.7z")), "named without its folder");
        let main = game.profile_dir(&FolderName::new("Main").unwrap());
        assert_eq!(std::fs::read_to_string(main.join(r"Saves\Saves\Save1.ess")).unwrap(), "one");
        assert!(main.join(r"Saves\Saves\Save1.skse").is_file());
        let settings = |name: &str| std::fs::read_to_string(main.join("Settings").join(name)).unwrap();
        assert_eq!(settings("Skyrim.ini"), "[General]\r\nsIntroSequence=\r\n");
        assert_eq!(settings("SkyrimCustom.ini"), "[General]\r\nsLanguage=ENGLISH\r\n", "not Mod Organizer 2's folder");
        let shared = game.profile_dir(&FolderName::new("Shared").unwrap());
        assert!(!shared.join("Saves").exists() && !shared.join("Settings").exists());
        assert!(dir.join("profiles/Main/saves/Save1.ess").is_file(), "theirs stay");
    }

    #[test]
    fn own_saves_need_settings_that_dont_send_the_game_elsewhere() {
        let tmp = tempfile::tempdir().unwrap();
        let documents = tmp.path().join("Documents");
        let to = tmp.path().join("Profile");
        let pair = |name: &str| Pair { real: documents.join(name), own: to.join("Settings").join(name), file: true };
        let pairs = [pair("Skyrim.ini"), pair("SkyrimCustom.ini")];
        let profile = with_own_saves(tmp.path().join("MO2"));
        let bring = || settings_into(&to, &pairs, &profile, profile.dir.as_ref().unwrap()).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        files(
            &documents,
            &[("Skyrim.ini", "[General]\n"), ("SkyrimCustom.ini", "[General]\nsLocalSavePath=Saves\\\n")],
        );
        bring();
        assert!(!to.join("Settings").exists(), "the shared ones do");
        files(&documents, &[("SkyrimCustom.ini", "[General]\nSLocalSavePath = __MO_Saves\\")]);
        bring();
        let own = |name: &str| std::fs::read_to_string(to.join("Settings").join(name)).unwrap();
        assert_eq!((own("Skyrim.ini"), own("SkyrimCustom.ini")), ("[General]\n".into(), "[General]\n".into()));
    }

    /// A profile that shares the settings and has its own saves.
    fn with_own_saves(dir: PathBuf) -> OtherProfile {
        OtherProfile {
            name: "Main".into(),
            lines: Vec::new(),
            gone: Vec::new(),
            plugins: None,
            plugin_list: None,
            dir: Some(dir),
            own_settings: false,
            own_saves: true,
        }
    }

    #[test]
    fn the_programs_come_along_as_tools() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, game) = (tmp.path().join("MO2"), game(&tmp));
        let folder = tmp.path().join("Skyrim");
        let at = |path: &str| tmp.path().join(path).display().to_string().replace('\\', "/");
        let programs = [
            ("Skyrim", at("Skyrim/SkyrimSE.exe"), String::new()),
            ("SKSE", at("Skyrim/skse64_loader.exe"), String::new()),
            ("Edit", at("Tools/SSEEdit.exe"), format!(r#"-sse -D:\"{}\""#, at("Skyrim/Data"))),
            ("BodySlide x64", at("MO2/mods/Body/CalienteTools/BodySlide/BodySlide x64.exe"), String::new()),
            ("Grass", at("Tools/Grass.exe"), format!(r#"-o:\"{}\""#, at("MO2/mods/My Output/Grass"))),
            ("Lost", at("Tools/Lost.exe"), format!("-o {}", at("MO2/overwrite"))),
            ("Gone", at("Tools/Gone.exe"), String::new()),
            ("Its Own", at("MO2/overwrite/Own.exe"), String::new()),
            ("Starts There", at("Tools/Starts.exe"), String::new()),
        ];
        let list: Vec<String> = (programs.iter().zip(1..))
            .map(|((title, exe, given), n)| {
                format!("{n}\\title={title}\n{n}\\binary={exe}\n{n}\\arguments={given}\n{n}\\hide=false\n")
            })
            .collect();
        let ini = format!(
            "[General]\ngameName=Skyrim Special Edition\nselected_profile=Main\n[customExecutables]\nsize=9\n{}9\\workingDirectory={}\n",
            list.concat(),
            at("MO2/overwrite")
        );
        files(
            &dir,
            &[
                ("ModOrganizer.ini", ini.as_str()),
                ("mods/Body/CalienteTools/BodySlide/BodySlide x64.exe", "x"),
                ("mods/Body/meshes/a.nif", "x"),
                ("mods/My Output/meta.ini", ""),
                ("overwrite/Own.exe", "x"),
                ("profiles/Main/modlist.txt", "+Body\n+My Output\n"),
                ("profiles/Main/settings.ini", "[custom_overwrites]\nBodySlide%20x64=My Output\n"),
            ],
        );
        files(&folder, &[("SkyrimSE.exe", "x"), ("skse64_loader.exe", "x")]);
        files(
            &tmp.path().join("Tools"),
            &[("SSEEdit.exe", "x"), ("Grass.exe", "x"), ("Lost.exe", "x"), ("Starts.exe", "x")],
        );
        let mut setup = mo2::read(&dir).unwrap();
        setup.game_folder = Some(folder);
        let own = tmp.path().join("Plugins.txt");
        let done = import_skyrim(&setup, &game, &["Main"], &own);
        assert_eq!(
            (done.failed.len(), done.to_fix.len(), done.tools_left),
            (0, 0, ["Lost", "Its Own", "Starts There"].map(String::from).to_vec())
        );
        assert_eq!(done.tools, ["Edit", "BodySlide x64", "Grass"]);
        let tools = crate::library::tools::tools(&game).unwrap();
        assert_eq!(tools[0].arguments.replace('/', "\\"), r#"-sse -D:"%GAME%\Data""#);
        assert_eq!(tools[1].exe, r"Mods\Body\Data\CalienteTools\BodySlide\BodySlide x64.exe");
        assert_eq!(tools[1].output, "My Output");
        assert!(game.mods_dir().join(r"My Output\Data").is_dir(), "to write into");
        assert_eq!(tools[2].arguments.replace('/', "\\"), r#"-o:"%MODS%\My Output\Data\Grass""#);
        // (the mod gets another name: its tools follow)
        crate::library::tools::rename_mod(&game, "My Output", "Grass Cache").unwrap();
        let tools = crate::library::tools::tools(&game).unwrap();
        let output = game.mods_dir().join(r"Grass Cache\Data\Grass").display().to_string();
        let given = crate::library::tools::arguments(&game, &tools[2], Path::new("X"));
        assert_eq!(given.concat().replace('/', "\\"), format!("-o:{output}"));
        crate::library::tools::rename_mod(&game, "Grass Cache", "My Output").unwrap();
        // (again: nothing twice)
        assert_eq!(import_skyrim(&setup, &game, &["Main"], &own).tools, Vec::<String>::new());
    }

    #[test]
    fn a_cancelled_copy_of_saves_leaves_nothing() {
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let tmp = tempfile::tempdir().unwrap();
        let (dir, game) = (tmp.path().join("MO2"), game(&tmp));
        files(&dir, &[("saves/Save1.ess", "one")]);
        let profile = with_own_saves(dir);
        let judge = Judge { plugin: crate::games::plugin_for(489_830), game: None };
        let stop = AtomicBool::new(true);
        let target = Target {
            game: &game,
            judge,
            plugin_list: Vec::new(),
            stop: &stop,
            turn: &|| TURN.lock().unwrap(),
            moving: None,
        };
        assert!(matches!(copy_saves(&profile, &target, &mut |_| {}), Err(Error::Stopped)));
        let left = std::fs::read_dir(game.staging_place().parent().unwrap()).map_or(0, Iterator::count);
        assert_eq!(left, 0);
    }

    #[test]
    fn root_builders_folder_comes_in_beside_the_exe() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, game) = (tmp.path().join("MO2"), game(&tmp));
        files(
            &dir,
            &[
                ("ModOrganizer.ini", "[General]\ngameName=Skyrim Special Edition\nselected_profile=Main\n"),
                ("mods/SKSE/Root/skse64_loader.exe", "x"),
                ("mods/SKSE/Root/skse64_1_6_1170.dll", "x"),
                ("mods/SKSE/Scripts/a.pex", "x"),
                ("mods/Fixes/Root/d3dx9_42.dll", "x"),
                ("mods/Fixes/SKSE/Plugins/EngineFixes.dll", "x"),
                ("mods/Packed/Data/Packed.esp", "x"),
                ("profiles/Main/modlist.txt", "+Fixes\n+SKSE\n+Packed\n"),
            ],
        );
        let own = tmp.path().join("Plugins.txt");
        let done = import_skyrim(&mo2::read(&dir).unwrap(), &game, &["Main"], &own);
        assert_eq!((done.mods.len(), done.failed.len(), done.to_fix.len()), (3, 0, 0));
        for file in [
            "Packed/Data/Packed.esp",
            "SKSE/skse64_loader.exe",
            "SKSE/skse64_1_6_1170.dll",
            "SKSE/Data/Scripts/a.pex",
            "Fixes/d3dx9_42.dll",
            "Fixes/Data/SKSE/Plugins/EngineFixes.dll",
        ] {
            assert!(game.mods_dir().join(file).is_file(), "{file}");
        }
    }

    #[test]
    fn a_mod_of_mod_organizer_goes_whole_into_the_games_data() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, game) = (tmp.path().join("MO2"), game(&tmp));
        let ini = format!(
            "[General]\ngameName=Skyrim Special Edition\nselected_profile=Main\n[customExecutables]\nsize=1\n1\\title=Patch\n1\\binary={0}/Patch.exe\n1\\workingDirectory={0}\n",
            dir.join("mods/Patcher/PATCH").display().to_string().replace('\\', "/")
        );
        files(
            &dir,
            &[
                ("ModOrganizer.ini", ini.as_str()),
                // (a folder nobody knows beside one everybody does: the plugin looks for its pictures there)
                ("mods/Weathers/SKSE/Plugins/Weathers.dll", "x"),
                ("mods/Weathers/Weathers/Resources/Buttons.png", "x"),
                // (a tool in a folder, which isn't a wrapper to take off)
                ("mods/Patcher/PATCH/Patch.exe", "x"),
                ("mods/Patcher/PATCH/7-zip/7z.dll", "x"),
                ("mods/Patcher/meta.ini", ""),
                ("profiles/Main/modlist.txt", "+Weathers\n+Patcher\n"),
            ],
        );
        let mut setup = mo2::read(&dir).unwrap();
        setup.game_folder = Some(tmp.path().join("Skyrim"));
        let done = import_skyrim(&setup, &game, &["Main"], &tmp.path().join("Plugins.txt"));
        assert_eq!((done.failed.len(), done.to_fix.len(), done.tools_left.len()), (0, 0, 0));
        for file in [
            "Weathers/Data/SKSE/Plugins/Weathers.dll",
            "Weathers/Data/Weathers/Resources/Buttons.png",
            "Patcher/Data/PATCH/Patch.exe",
            "Patcher/Data/PATCH/7-zip/7z.dll",
        ] {
            assert!(game.mods_dir().join(file).is_file(), "{file}");
        }
        let tools = crate::library::tools::tools(&game).unwrap();
        assert_eq!(tools[0].exe, r"Mods\Patcher\Data\PATCH\Patch.exe");
        assert!(
            tools[0].start_in.is_empty() || tools[0].start_in.ends_with(r"Patcher\Data\PATCH"),
            "{}",
            tools[0].start_in
        );
    }

    #[test]
    fn vortex_has_the_order_in_use_in_the_games_own_list() {
        let tmp = tempfile::tempdir().unwrap();
        let (base, own) = (tmp.path().join("Vortex"), tmp.path().join("Plugins.txt"));
        files(
            &base,
            &[
                ("skyrimse/mods/A/a.esp", "x"),
                ("skyrimse/mods/B/b.esp", "x"),
                ("skyrimse/profiles/one/plugins.txt", "*a.esp\n*b.esp\n"),
                ("skyrimse/profiles/two/plugins.txt", "*b.esp\na.esp\n"),
            ],
        );
        let of = |id: &str| OtherMod {
            id: id.into(),
            name: id.into(),
            dir: base.join("skyrimse/mods").join(id),
            info: ModInfo::default(),
        };
        let profile = |id: &str| OtherProfile {
            name: id.into(),
            lines: vec![Line::Mod("A".into(), true), Line::Mod("B".into(), true)],
            gone: Vec::new(),
            plugins: None,
            plugin_list: Some(base.join("skyrimse/profiles").join(id).join("plugins.txt")),
            dir: None,
            own_settings: false,
            own_saves: false,
        };
        let setup = Setup {
            at: SetupRef { manager: Manager::Vortex, dir: base.clone(), game: "skyrimse".into() },
            name: "Vortex".into(),
            game_folder: None,
            mods: vec![of("A"), of("B")],
            profiles: vec![profile("one"), profile("two")],
            programs: OtherPrograms::default(),
            main: Some("one".into()),
        };
        std::fs::write(&own, "b.esp\n*a.esp\n").unwrap();
        let first = game(&tmp);
        assert_eq!(import_skyrim(&setup, &first, &["one", "two"], &own).unsorted.len(), 0);
        assert_eq!(plugins(&first, "one"), ["b.esp", "*a.esp"], "the one in use: the game's list");
        assert_eq!(plugins(&first, "two"), ["*b.esp", "a.esp"], "another: its own");
        // (after Purge Mods in Vortex the game's list names none of them)
        std::fs::write(&own, "*ccSomething.esl\n").unwrap();
        let second = GameSetup::at(tmp.path().join("Library").join("Again"));
        second.create_folders().unwrap();
        import_skyrim(&setup, &second, &["one"], &own);
        assert_eq!(plugins(&second, "one"), ["*a.esp", "*b.esp"]);
    }

    /// The setups on this PC, or the Vortex folder `STROMA_VORTEX` names: read only (`cargo test real_setups -- --ignored
    /// --nocapture`).
    #[test]
    #[ignore = "reads the setups of this PC"]
    fn real_setups() {
        let named = std::env::var("STROMA_VORTEX").ok().map(|dir| vortex::read_all(Path::new(&dir)).unwrap());
        for setup in named.unwrap_or_else(find) {
            println!("{} {:?}: {} mods, main {:?}", setup.at.manager.name(), setup.at, setup.mods.len(), setup.main);
            let archives = setup.mods.iter().filter(|m| m.info.source.is_some()).count();
            println!("  {archives} archives known; programs: {:#?}", setup.programs.list);
            for profile in setup.profiles {
                println!(
                    "  {}: {} lines, {:?}",
                    profile.name,
                    profile.lines.len(),
                    profile.lines.iter().take(4).collect::<Vec<_>>()
                );
            }
        }
    }

    /// Brings the Mod Organizer instance `STROMA_MO2` into the library folder `STROMA_LIBRARY` for the game `STROMA_GAME`
    /// (its Steam app id `STROMA_APP_ID`), says what came of it, and gets its profile ready as a launch does.
    #[test]
    #[ignore = "copies a real setup"]
    fn real_import() {
        let var = |name: &str| std::env::var(name).unwrap();
        let (folder, game) = (PathBuf::from(var("STROMA_GAME")), GameSetup::at(var("STROMA_LIBRARY")));
        game.create_folders().unwrap();
        let judge =
            Judge { plugin: crate::games::plugin_for(var("STROMA_APP_ID").parse().unwrap()), game: Some(&folder) };
        let setup = mo2::read(Path::new(&var("STROMA_MO2"))).unwrap();
        let turn: &'static std::sync::Mutex<()> = Box::leak(Box::default());
        let stop = AtomicBool::new(false);
        let target = Target {
            game: &game,
            judge,
            plugin_list: Vec::new(),
            stop: &stop,
            turn: &|| turn.lock().unwrap(),
            moving: None,
        };
        let main = setup.main.clone().unwrap();
        let start = std::time::Instant::now();
        let done = bring_in(&setup, &target, &[main], &mut |_, _| ()).unwrap();
        println!(
            "{} mods in {:?}; to fix {:#?}; failed {:#?}",
            done.mods.len(),
            start.elapsed(),
            done.to_fix,
            done.failed
        );
        let profile = FolderName::new(&done.profiles[0]).unwrap();
        let order = game.saved_load_order(&profile).unwrap();
        order.rules.iter().for_each(|rule| println!("{rule}"));
        let start = std::time::Instant::now();
        let found = crate::conflicts::find(&game, &order, &folder, judge.plugin, None).unwrap();
        println!("conflicts in {:?}; unread {:#?}", start.elapsed(), found.unread);
        for of in &found.mods {
            for lost in of.loses.iter().filter(|c| c.inside.is_none()) {
                println!("{} loses {} to {:?} {:?}", of.name, lost.path, lost.mods, lost.values);
            }
            let packed = of.loses.iter().filter_map(|c| c.inside.as_ref().map(|i| i.files)).sum::<usize>();
            if packed > 0 {
                println!("{} loses {packed} packed files", of.name);
            }
        }
        let start = std::time::Instant::now();
        let dir = game.profile_dir(&profile);
        let name = crate::session::INDEX;
        let ready = crate::session::prepare(&game, &order, &dir, &folder, judge.plugin, name, &|_, _| Ok(())).unwrap();
        println!("ready in {:?}; {:#?}", start.elapsed(), ready.notes);
    }
}
