//! The import's Move (#132): the mods come out of the other manager's folder instead of being copied, one after the other, so
//! that a power cut or an ended process loses nothing and only the largest mod needs room meanwhile.
//!
//! For each mod:
//! 1. Its files come into the staging folder: on the same drive each gets a second name (a hard link), else a copy that is
//!    written out, read again and compared (`mover::copy_checked`). An install's steps lay the mod out from there.
//! 2. Which of its files became which is written down ([`FileList`]), with what the import takes out (`meta.ini`).
//! 3. The mod gets its place in the game, and the drive writes everything out.
//! 4. The originals on the list are deleted, one by one. What isn't on it, or was changed since, stays.
//!
//! A mod that was laid out so that a file of it is missing or new (one that was only an archive) couldn't be given back: it is
//! copied, and its original stays.
//!
//! What was moved is kept in the game's folder, in `Moved Here\<setup>\`: a [`Note`], a list for each mod, and the lists of the
//! other manager's profiles with all of their mods. It drops those that are gone from its own when it is opened: they are put
//! back in between, at the place they had ([`merged`]), when the setup is read and when the mods are moved back.
//! Nothing says how far a
//! move got but what is there: a mod with a list whose original is still there wasn't finished, and going on does that first.
//! [`Moved::back`] puts everything where it was: the lines in the lists there first, then one mod after the other. A mod is only
//! taken out of Stroma once it was looked at out of everybody's reach ([`HELD`]) and is as it was given back.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::BufRead as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use super::{mo2, CameIn, Manager, OtherMod, Setup, SetupRef, Target};
use crate::error::{io, Error, Result};
use crate::files::{self, literal, missing_ok, name_key, same_name, Document, FolderName};
use crate::library::check::Kind as TroubleKind;
use crate::library::meta_ini::OF_MANAGERS;
use crate::library::mod_info::{self, ModInfo};
use crate::library::GameSetup;
use crate::mover::{self, Checked};
use crate::user_data::placement::{self, Placement, Places};

mod trial;
pub use trial::{not_tried, Ended};

/// The folder in a game's own.
const DIR: &str = "Moved Here";
const NOTE: &str = "Move.toml";
const LIST: &str = "Files.txt";
const LISTS: &str = "Lists";
/// Beside a mod's list: its original is gone, or stays for good. A mod in its old place is another one from then on.
const OVER: &str = "Over.txt";
/// Beside a mod's list while it is brought back: what of it was put there ([`FileList`]).
const COMING: &str = "Coming Back.txt";
/// Beside it: the mod itself, for the moment in which it is looked at once more before it goes. Whole, whenever it is there.
const HELD: &str = "On Its Way";
/// The other manager's lists in a profile: of its mods, and of the game's plugins.
const MOD_LIST: &str = "modlist.txt";
const PLUGIN_LISTS: [&str; 2] = ["plugins.txt", "loadorder.txt"];

/// How far a move is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// Not all of the mods are here yet.
    Moving,
    /// It is over.
    #[default]
    Done,
    /// The mods are on their way back.
    Back,
    /// They are in both, and share their files: they are being tried out ([`trial`]).
    Trying,
}

/// A move as it is written down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Note {
    /// How far it is.
    pub state: State,
    /// The setup's name there.
    pub setup: String,
    /// The profiles that come along.
    pub profiles: Vec<String>,
    /// Those of them that are made, by their names there and here: going on doesn't make them twice.
    #[serde(default)]
    pub made: Vec<(String, String)>,
    /// How many mods it is about.
    pub mods: usize,
    /// The setup.
    pub at: SetupRef,
}

impl Document for Note {
    const HEADER: &'static str =
        "What was moved into this game from another mod manager. Move Back in the import's report needs \
this folder.
Safe to delete once you are sure that you want to keep the mods here.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("state", "\"moving\": not all are here yet; \"done\"; \"back\": they are on their way back; \"trying\": they are in both, \
and share their files."),
        ("profiles", "The profiles that come along."),
        ("made", "Those that are here already: their names there and here."),
        ("mods", "How many mods it is about."),
    ];
}

/// The setups whose mods were moved into a game, or are being moved.
#[derive(Debug, Clone)]
pub struct Moved {
    dir: PathBuf,
    /// What is written down of it.
    pub note: Note,
}

/// Which files of a mod became which, as it is kept ([`FileList::write`]).
#[derive(Debug, Default, PartialEq, Eq)]
struct FileList {
    /// Where the mod was.
    from: PathBuf,
    folders: BTreeSet<String>,
    /// Their paths there, and here.
    files: Vec<(String, String, Checked)>,
    /// The other manager's own files, which are kept beside the list.
    taken: Vec<String>,
    /// The files that the game's plugin made here.
    made: Vec<String>,
    /// The folder that a mod without files was put into, with its `\\` (empty: none): what a tool wrote into it since.
    into: Option<String>,
}

/// The lists of a setup's mods.
#[derive(Default)]
struct Lists {
    /// Where each is, by the folder the mod was in.
    mods: BTreeMap<PathBuf, PathBuf>,
    /// The mods whose lists can't be read, and why.
    broken: Vec<(String, String)>,
}

/// What came of giving a mod back.
enum Given {
    /// All of it is there; the files it had here.
    All(BTreeMap<String, mover::Stamp>),
    /// Nothing more is to be brought: why not.
    Refused(String),
}

/// A list of a profile there, with the mods that were moved in it.
struct MergedList {
    /// Where Stroma keeps it, and where it is there.
    kept: PathBuf,
    there: PathBuf,
    text: Vec<u8>,
}

/// How a mod came in.
pub enum Brought {
    /// It is here.
    In(CameIn),
    /// Not at all: it can only be copied, and why.
    OnlyCopied(String),
}

/// What [`Moved::back`] did.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Back {
    /// The mods that are back, and not here any more.
    pub mods: Vec<String>,
    /// Those that are still here, or weren't given back whole, and why.
    pub left: Vec<(String, String)>,
    /// Those that are in neither: they were deleted here since.
    pub gone: Vec<String>,
    /// It was stopped: the rest can go on later.
    pub stopped: bool,
    /// Why, when it wasn't the user.
    pub because: Option<String>,
    /// The folders with the lists of profiles that aren't there any more (renamed, say): they are kept.
    pub lists: Vec<String>,
}

/// Why the mods of `setup` can't be moved into `game`, only copied; None: they can.
pub fn refused(setup: &Setup, game: &GameSetup) -> Option<String> {
    if setup.at.manager != Manager::Mo2 {
        return Some("Vortex keeps the same files in the game's folder too, so its mods can only be copied".into());
    }
    refused_in(&setup.at.dir, &setup.programs.mods_dir, game)
}

/// Why nothing may be moved into `game` out of `mods`, where the instance of Mod Organizer 2 in `dir` has its mods.
fn refused_in(dir: &Path, mods: &Path, game: &GameSetup) -> Option<String> {
    if !crate::desktop::has_hard_links(&game.dir) {
        return Some(
            "the library's drive isn't formatted with NTFS, which Stroma needs to keep track of the files".into(),
        );
    }
    let mut places = placement::check(mods, &Places::of_this_pc(mods)).into_iter();
    let place = places.find_map(|place| match place {
        Placement::CloudSync(service) => Some(format!("its mods are in a {service} folder")),
        Placement::NetworkDrive => Some("its mods are on a network drive".into()),
        Placement::InsideGame => Some("its mods are inside a game's folder".into()),
        _ => None,
    });
    let real = |path: &Path| mover::real(path).unwrap_or_else(|_| path.to_owned());
    let (mods, library) = (real(mods), real(&game.dir));
    let inside_library = || {
        let is_inside = placement::is_within(&mods, &library) || placement::is_within(&library, &mods);
        is_inside.then(|| "its mods are in Stroma's own folder".into())
    };
    let shared = || {
        let mut others = mo2::instances().into_iter().filter(|other| !crate::libraries::same_dir(other, dir));
        others.find_map(|dir| match mo2::mods_dir(&dir) {
            Ok(theirs)
                if placement::is_within(&real(&theirs), &mods) || placement::is_within(&mods, &real(&theirs)) =>
            {
                Some(format!("another instance of Mod Organizer 2, in {}, uses the same mods", dir.display()))
            }
            Ok(_) => None,
            Err(e) => {
                Some(format!("another instance of Mod Organizer 2 may use the same mods, and can't be read: {e}"))
            }
        })
    };
    place.or_else(inside_library).or_else(shared)
}

/// What moving the mods of `setup` that aren't in `game` yet needs meanwhile, in bytes, and the largest of them where that is what
/// counts (another drive).
pub fn needs(setup: &Setup, game: &GameSetup, copy: &[(&OtherMod, u64)]) -> (u64, Option<String>) {
    let copied: u64 = copy.iter().filter(|(m, _)| !can_move(m)).map(|(_, size)| size).sum();
    let volume = |path: &Path| crate::desktop::volume_of(path).map(|(volume, _)| volume);
    if volume(&setup.programs.mods_dir).is_some_and(|theirs| volume(&game.dir) == Some(theirs)) {
        return (copied, None);
    }
    let largest = copy.iter().filter(|(m, _)| can_move(m)).max_by_key(|(_, size)| *size);
    largest.map_or((copied, None), |(m, size)| (copied + size, Some(m.name.clone())))
}

/// Why nothing may be moved right now: Mod Organizer 2 works on the same files.
pub fn busy() -> Option<&'static str> {
    #[cfg(test)]
    return tests::BUSY.with(std::cell::Cell::get);
    #[cfg(not(test))]
    crate::desktop::exe_runs(Path::new("ModOrganizer.exe")).then_some("Mod Organizer 2 is open: close it first")
}

/// The mods of `game` by the folder they came from.
///
/// # Errors
///
/// One of them can't be read: it may be one that was moved.
fn by_origin(game: &GameSetup) -> Result<HashMap<String, FolderName>> {
    let mut all = HashMap::new();
    for name in game.mod_names()? {
        if let Some(from) = game.mod_info_to_change(&name)?.imported_from {
            all.insert(name_key(&from), name);
        }
    }
    Ok(all)
}

/// The mod of `here` ([`by_origin`]) that was at `from`.
fn mod_from<'a>(here: &'a HashMap<String, FolderName>, from: &Path) -> Option<&'a FolderName> {
    here.get(&name_key(&from.display().to_string()))
}

impl Moved {
    /// All of `game`'s; one that can't be read is logged and left out.
    pub fn all(game: &GameSetup) -> Vec<Self> {
        let top = game.dir.join(DIR);
        let read = |name: String| {
            let dir = top.join(name);
            let note = Note::read(&dir.join(NOTE)).unwrap_or_else(|e| {
                log::warn!("a move from another mod manager can't be read: {e}");
                None
            });
            note.map(|note| Self { dir, note })
        };
        files::subfolders(&top).unwrap_or_default().into_iter().filter_map(read).collect()
    }

    /// That of the setup `at`.
    pub fn of(game: &GameSetup, at: &SetupRef) -> Option<Self> {
        let is_it =
            |it: &Self| it.note.at.manager == at.manager && crate::libraries::same_dir(&it.note.at.dir, &at.dir);
        Self::all(game).into_iter().find(is_it)
    }

    /// Writes down that the mods of `setup` move into `game`, with `profiles`. One that was cut short goes on.
    /// `tries`: the originals stay for now.
    pub fn begin(game: &GameSetup, setup: &Setup, profiles: &[String], tries: bool) -> Result<Self> {
        let known = Self::of(game, &setup.at);
        if let Some(known) = known.as_ref().filter(|known| known.note.state == State::Back) {
            let why =
                "its mods are on their way back: finish that first (Finish Moving Back... in the import's report)";
            return Err(Error::refused("Setup", known.note.setup.clone(), why));
        }
        if !tries {
            // (a trial ends in its own ways: some of its mods would come and go that nobody asked about)
            known.as_ref().map_or(Ok(()), Self::is_no_trial)?;
        }
        let mods = setup.mods.iter().filter(|m| can_move(m)).count();
        let mut it = known.unwrap_or_else(|| {
            let name = files::to_folder_name(&setup.name, "Setup");
            let named = |n: usize| if n == 1 { name.to_string() } else { format!("{name} ({n})") };
            let (state, setup, at) = (State::Done, setup.name.clone(), setup.at.clone());
            let dir = free_folder(&game.dir.join(DIR), named);
            Self { dir, note: Note { state, setup, profiles: Vec::new(), made: Vec::new(), mods, at } }
        });
        it.keep_lists(&[])?;
        if it.note.state == State::Done {
            it.note.made.clear();
        }
        let state = if tries { State::Trying } else { State::Moving };
        (it.note.profiles, it.note.mods, it.note.state) = (profiles.to_vec(), mods, state);
        it.save()?;
        Ok(it)
    }

    fn save(&self) -> Result<()> {
        self.note.write(&self.dir.join(NOTE))
    }

    /// The setup as it is now, with the mods that were moved, each at the place it had.
    ///
    /// # Errors
    ///
    /// It can't be read, or its mods' folder isn't there (a drive that is away: they aren't gone).
    pub fn setup(&self, game: &GameSetup) -> Result<Setup> {
        let gone = self.gone(game)?;
        let lists = self.merged_lists(Some(&gone), &[])?.into_iter().map(|list| (list.there, list.text)).collect();
        let gone: Vec<String> = gone.into_iter().map(|(name, _)| name).collect();
        let setup = mo2::read_with(&self.note.at.dir, &lists, &gone)?;
        if setup.programs.mods_dir.is_dir() {
            Ok(setup)
        } else {
            Err(Error::not_found("Folder", setup.programs.mods_dir.display().to_string()))
        }
    }

    /// The mods that aren't there any more but here, by their names there, and where their lists are.
    fn gone(&self, game: &GameSetup) -> Result<Vec<(String, PathBuf)>> {
        let here = by_origin(game)?;
        let gone = self.lists()?.mods.into_iter().filter(|(from, _)| !from.exists() && mod_from(&here, from).is_some());
        Ok(gone.map(|(from, dir)| (title(&from), dir)).collect())
    }

    /// Keeps the lists of the profiles there as they are now, and with all that they ever had: which of it counts is decided when
    /// they are used. `half`: the mods that are only half there. The other manager may have listed them anew when it was opened, at
    /// a place of its own: the one that is kept counts.
    fn keep_lists(&self, half: &[(String, PathBuf)]) -> Result<()> {
        for list in self.merged_lists(None, half)? {
            if !fs::read(&list.kept).is_ok_and(|kept| kept == list.text) {
                files::write_atomic(&list.kept, &list.text)?;
            }
        }
        Ok(())
    }

    /// Writes the mods `of` into the lists there, at their places. (Those whose folders aren't there it drops when it is opened.)
    fn write_lists(&self, of: &[(String, PathBuf)], half: &[(String, PathBuf)]) -> Result<()> {
        for MergedList { there, text, .. } in self.merged_lists(Some(of), half)? {
            if !fs::read(&there).is_ok_and(|now| now == text) {
                replace(&text, &there)?;
            }
        }
        Ok(())
    }

    /// The profiles there; none when the instance was deleted.
    fn profiles(&self) -> Result<Vec<(String, PathBuf)>> {
        let dir = &self.note.at.dir;
        if dir.join(mo2::FILE).exists() {
            mo2::profiles(dir)
        } else {
            Ok(Vec::new())
        }
    }

    /// The lists there, with the mods `of` (their names there, and where their lists are) at the places they have in those that
    /// are kept; None: with all that is in those. `half`: those whose places there don't count.
    fn merged_lists(&self, of: Option<&[(String, PathBuf)]>, half: &[(String, PathBuf)]) -> Result<Vec<MergedList>> {
        let ((names, files), mut all) = (names_of(of.unwrap_or_default())?, Vec::new());
        let (half_names, half_files) = names_of(half)?;
        let is_mod = |line: &str| line.starts_with(['+', '-']).then(|| name_key(&line[1..]));
        let is_plugin = |line: &str| Some(name_key(line.trim_start_matches('*'))).filter(|name| !name.starts_with('#'));
        for (name, there) in self.profiles()? {
            for file in std::iter::once(MOD_LIST).chain(PLUGIN_LISTS) {
                let (kept, there) = (self.dir.join(LISTS).join(&name).join(file), there.join(file));
                let read = |path: &Path| missing_ok(fs::read(path)).map_err(io("read", path));
                let Some(now) = read(&there)? else { continue };
                let was = read(&kept)?.unwrap_or_default();
                let text = if file == MOD_LIST {
                    merged(&now, &was, &is_mod, of.map(|_| &names), &half_names)
                } else {
                    merged(&now, &was, &is_plugin, of.map(|_| &files), &half_files)
                };
                all.push(MergedList { kept, there, text });
            }
        }
        Ok(all)
    }

    /// The lists of the mods. (A folder without one is of a mod that didn't come in.)
    fn lists(&self) -> Result<Lists> {
        let (top, mut lists) = (self.dir.join("Mods"), Lists::default());
        for name in files::subfolders(&top)? {
            let dir = top.join(&name);
            match origin(&dir) {
                Ok(Some(from)) => drop(lists.mods.insert(from, dir)),
                Ok(None) => {}
                Err(e) => lists.broken.push((name, e.to_string())),
            }
        }
        Ok(lists)
    }

    /// How many of its mods are here.
    pub fn over(&self, game: &GameSetup) -> usize {
        let count = || -> Result<usize> {
            let here = by_origin(game)?;
            Ok(self.lists()?.mods.keys().filter(|from| mod_from(&here, from).is_some()).count())
        };
        count().unwrap_or_else(|e| {
            log::warn!("which mods were moved from {} isn't known: {e}", self.note.setup);
            0
        })
    }

    /// The profile `name` is made, and is called `here` in Stroma.
    pub fn made(&self, name: &str, here: &str) -> Result<()> {
        let at = self.dir.join(NOTE);
        let mut note = Note::read(&at)?.unwrap_or_else(|| self.note.clone());
        note.made.push((name.to_owned(), here.to_owned()));
        note.write(&at)
    }

    /// The move is over, or stopped for good: what was moved stays here, and what of it is still there is the other manager's.
    /// (But for a file that is still one with Stroma's: it may go whenever nobody uses it any more.)
    pub fn close(&mut self, game: &GameSetup) -> Result<()> {
        self.reachable()?;
        let here = by_origin(game)?;
        for (from, dir) in self.lists()?.mods {
            if dir.join(OVER).exists() {
                continue;
            }
            let shared = mod_from(&here, &from).and_then(|name| {
                let list = FileList::read(&dir.join(LIST)).ok()?;
                list.part(&game.mods_dir().join(name))
            });
            if shared.is_none() {
                is_over(&dir)?;
            }
        }
        self.note.state = State::Done;
        self.note.made.clear();
        self.save()
    }

    /// Refuses while a drive is away that the setup or its mods were on: what isn't there now isn't gone.
    fn reachable(&self) -> Result<()> {
        let mods = self.lists()?.mods;
        let tops = mods.keys().chain([&self.note.at.dir]).filter_map(|path| path.ancestors().last());
        let away = tops.collect::<BTreeSet<_>>().into_iter().find(|top| !top.is_dir());
        away.map_or(Ok(()), |top| {
            let why = format!("its drive {} isn't there: connect it first", top.display());
            Err(Error::refused("Setup", self.note.setup.clone(), why))
        })
    }

    /// Puts the mods in their places again that were on their way when a way back was cut short.
    pub fn recover(&self, game: &GameSetup) -> Result<()> {
        for dir in self.mod_dirs()? {
            for name in files::subfolders(&dir.join(HELD))? {
                let held = dir.join(HELD).join(&name);
                let to = game.free_mod_name(&FolderName::new(&name)?)?;
                files::rename(&held, &game.mods_dir().join(&to)).map_err(io("move", &held))?;
                log::warn!(
                    "import: {name} was on its way when moving back was cut short, and is in the mods again: {to}"
                );
            }
        }
        Ok(())
    }

    /// The folder of each mod that something is kept of.
    fn mod_dirs(&self) -> Result<Vec<PathBuf>> {
        let top = self.dir.join("Mods");
        Ok(files::subfolders(&top)?.into_iter().map(|name| top.join(name)).collect())
    }

    /// Drops the list of the mod that was at `from`: it is copied now, and its original isn't this list's to delete.
    pub fn forget(&self, from: &Path) -> Result<()> {
        let dir = self.place(from);
        missing_ok(fs::remove_dir_all(literal(&dir))).map(drop).map_err(io("delete", &dir))
    }

    /// Moves the mod `m` in. `copied`: the bytes that are in, of its size.
    pub fn bring(&self, m: &OtherMod, into: &Target, copied: &mut dyn FnMut(u64)) -> Result<Brought> {
        let (folders, found) = match mover::walk(&m.dir) {
            Ok(there) => there,
            Err(e) => return Ok(Brought::OnlyCopied(e.to_string())),
        };
        let known = ModInfo { imported_from: Some(m.dir.display().to_string()), ..m.info.clone() };
        let all_in = into.judge.plugin.and_then(stroma_game_api::GamePlugin::mods_start_in);
        let mut checked = BTreeMap::new();
        let mut origins: HashMap<(u32, u64), Vec<String>> = HashMap::new();
        let mut is_unlinked = false;
        let staged = into.game.stage_with(&m.dir, known, all_in, into.judge, into.stop, &mut |all| {
            files::create_dirs(folders.iter().map(|dir| literal(&all.join(dir))))?;
            let is_linked = link_all(&m.dir, all, &found);
            if is_linked {
                checked = found.iter().map(|(path, stamp)| (path.clone(), linked(*stamp))).collect();
                copied(found.values().map(|(size, _)| size).sum());
            } else if self.is_trial() {
                is_unlinked = true;
                return Ok(false);
            } else {
                mover::has_room(all, found.values().map(|(size, _)| size).sum())?;
                let files: Vec<_> = found.iter().map(|(path, stamp)| (path.clone(), *stamp)).collect();
                let mut told = 0;
                let brought = mover::copy_checked(&m.dir, all, &files, &mut checked, into.stop, &mut |done, _| {
                    copied((done / 2).saturating_sub(told));
                    told = told.max(done / 2);
                })?;
                if !brought {
                    return Ok(false);
                }
            }
            // (laid out they are the same files under other names: that is how each is found again)
            let paths: Vec<_> = found.keys().collect();
            let ids = files::at_once(&paths, |path| crate::desktop::file_id(&literal(&all.join(path))));
            for (path, id) in paths.into_iter().zip(ids) {
                origins.entry(id.unwrap_or_default()).or_default().push(path.clone());
            }
            Ok(true)
        });
        if is_unlinked {
            return Ok(Brought::OnlyCopied("Windows couldn't give its files a second name".into()));
        }
        let staged = staged?;
        let mut list = FileList { from: m.dir.clone(), folders, ..FileList::default() };
        let root = staged.root();
        let laid_out = files::files_in(&root)?;
        let ids = files::at_once(&laid_out, |(file, _)| crate::desktop::file_id(&literal(file)));
        for ((file, _), id) in laid_out.iter().zip(ids) {
            let new = file.strip_prefix(&root).unwrap_or(file).display().to_string();
            let origin = id.and_then(|id| origins.get_mut(&id)?.pop());
            match origin.and_then(|old| checked.remove_entry(&old)) {
                Some((old, checked)) => list.files.push((old, new, checked)),
                None => list.made.push(new),
            }
        }
        // (Stroma's own notes on the mod go there)
        if list.files.iter().any(|(_, new, _)| same_name(new, mod_info::FILE)) {
            return Ok(Brought::OnlyCopied(format!(
                "it has a {} of its own, which Stroma needs the name of",
                mod_info::FILE
            )));
        }
        let is_own = |path: &str| OF_MANAGERS.iter().any(|own| same_name(own, path));
        if let Some(missing) = checked.keys().find(|path| !is_own(path)) {
            return Ok(Brought::OnlyCopied(format!(
                "Stroma sorted its files in a way that can't be taken back ({missing} isn't in it as it was)"
            )));
        }
        list.taken = checked.into_keys().collect();
        if list.files.is_empty() {
            list.into = Some(all_in.map_or_else(String::new, |folder| format!("{folder}\\")));
        }
        // (an empty one is there for a tool to write into)
        let fix = staged.look().trouble.as_ref().is_some_and(|t| t.kind != TroubleKind::Empty);
        mover::cut();
        self.keep(&list)?;
        mover::cut();
        let name = {
            let _turn = (into.turn)();
            let name = into.game.free_mod_name(&files::to_folder_name(&m.name, "Mod"))?;
            into.game.finish(staged, &name, false)?;
            name
        };
        mover::cut();
        if self.is_trial() {
            return Ok(Brought::In(CameIn { name, fix, stays: None, waits: None }));
        }
        // (copying takes minutes, in which it may have been opened: the original goes when the move goes on)
        if let Some(why) = busy() {
            return Ok(Brought::In(CameIn { name, fix, stays: None, waits: Some(why) }));
        }
        let to = into.game.mods_dir().join(&name);
        let stays = self.free(&list, &to, false).unwrap_or_else(|e| Some(e.to_string()));
        Ok(Brought::In(CameIn { name, fix, stays, waits: None }))
    }

    /// Finishes the mods that are in, but whose originals aren't gone yet: what stays of them, and why.
    ///
    /// # Errors
    ///
    /// The other manager was opened, or a drive is away: the rest is for the next time.
    pub fn settle(&self, game: &GameSetup) -> Result<Vec<(String, String)>> {
        self.reachable()?;
        let (here, mut stays) = (by_origin(game)?, Vec::new());
        for (from, dir) in self.lists()?.mods {
            let Some(name) = mod_from(&here, &from).filter(|_| !dir.join(OVER).exists()) else { continue };
            if !from.exists() {
                is_over(&dir)?;
                continue;
            }
            if let Some(why) = busy() {
                return Err(Error::refused("Setup", self.note.setup.clone(), why));
            }
            let freed =
                FileList::read(&dir.join(LIST)).and_then(|list| self.free(&list, &game.mods_dir().join(name), true));
            if let Some(why) = freed.unwrap_or_else(|e| Some(e.to_string())) {
                stays.push((name.to_string(), why));
            }
        }
        Ok(stays)
    }

    /// Where the list of the mod that was at `from` is kept, or will be: by its name. (Another with that name is there only
    /// when the other manager's folder of mods is elsewhere now.)
    fn place(&self, from: &Path) -> PathBuf {
        let name = from.file_name().unwrap_or_default().to_string_lossy();
        let mut n = 1;
        loop {
            let dir = self.dir.join("Mods").join(if n == 1 { name.to_string() } else { format!("{name} ({n})") });
            let is_its = |known: Option<PathBuf>| known.is_none_or(|known| crate::libraries::same_dir(&known, from));
            if origin(&dir).is_ok_and(is_its) {
                return dir;
            }
            n += 1;
        }
    }

    /// Keeps `list`, with the files that were taken out of the mod. (Cut short, the mod isn't in yet and its original is whole:
    /// it is written again then.)
    fn keep(&self, list: &FileList) -> Result<()> {
        let dir = self.place(&list.from);
        files::create_dirs([literal(&dir)])?;
        for old in [OVER, COMING, trial::COPIED, trial::ORIGINALS, trial::GOING] {
            mover::remove(&dir.join(old))?;
        }
        for file in &list.taken {
            let from = list.from.join(file);
            mover::write_new(&dir.join(file), &fs::read(&from).map_err(io("read", &from))?)?;
        }
        list.write(&dir.join(LIST))
    }

    /// Deletes the original of a mod that is at `to` now, once the drive has written all of that out: what stays, and why. What
    /// stays is another file than the one here then, unless a program has it open.
    fn free(&self, list: &FileList, to: &Path, again: bool) -> Result<Option<String>> {
        let freed = self.delete_original(list, to, again);
        if matches!(freed, Ok(None)) {
            is_over(&self.place(&list.from))?;
            return freed;
        }
        let Some(file) = list.part(to) else { return freed };
        let why = freed.unwrap_or_else(|e| Some(e.to_string())).unwrap_or_default();
        Ok(Some(format!(
            "{why}; {file} is one file in both for now, so what changes it in one changes it in the other: delete that mod in \
             Mod Organizer 2 once no program uses it"
        )))
    }

    fn delete_original(&self, list: &FileList, to: &Path, again: bool) -> Result<Option<String>> {
        let info = to.join(mod_info::FILE);
        mover::flush(&info).map_err(io("write", &info))?;
        let kept = self.place(&list.from);
        for file in &list.taken {
            let (old, kept) = (list.from.join(file), kept.join(file));
            if fs::read(&old).is_ok_and(|old| fs::read(&kept).is_ok_and(|kept| kept == old)) {
                mover::remove(&old)?;
            }
        }
        mover::cut();
        let stays = mover::delete_moved(&list.from, to, &list.files, again, &mut |_, _| {})?;
        Ok(stays.first().map(|(file, why)| {
            let more = if stays.len() > 1 { format!(", and {} more", stays.len() - 1) } else { String::new() };
            format!("not all of it is gone from {}: {file} ({why}){more}", list.from.display())
        }))
    }

    /// Stops for good: the mod that was in work ends whole in Stroma, and the others stay where they are. What of them is still
    /// there, and why.
    ///
    /// # Errors
    ///
    /// The other manager is open, or a drive is away.
    pub fn stop(&mut self, game: &GameSetup) -> Result<Vec<(String, String)>> {
        if let Some(why) = busy() {
            return Err(Error::refused("Setup", self.note.setup.clone(), why));
        }
        self.is_no_trial()?;
        if self.note.state != State::Back {
            let stays = self.settle(game)?;
            self.close(game)?;
            return Ok(stays);
        }
        self.reachable()?;
        self.recover(game)?;
        let (here, mut stays) = (by_origin(game)?, Vec::new());
        for (from, dir) in self.lists()?.mods {
            if let Some(name) = mod_from(&here, &from) {
                stays.extend(undo(&dir, &game.mods_dir().join(name))?.map(|why| (name.to_string(), why)));
            }
        }
        self.finish(game)?;
        Ok(stays)
    }

    /// The end of a way back: the mods that are back have their places in the lists there, and what was kept of them goes. The
    /// folders with the lists that are kept, as their profiles aren't there.
    fn finish(&mut self, game: &GameSetup) -> Result<Vec<String>> {
        let (lists, here) = (self.lists()?, by_origin(game)?);
        let (stay, back): (Vec<_>, Vec<_>) =
            lists.mods.into_iter().partition(|(from, _)| mod_from(&here, from).is_some());
        let theirs = back.iter().filter(|(from, _)| from.exists()).map(|(from, dir)| (title(from), dir.clone()));
        let theirs: Vec<_> = theirs.collect();
        // (a drive that is away has none of them either)
        self.reachable()?;
        self.write_lists(&theirs, &[])?;
        let kept = self.without_profile(&theirs)?;
        mover::cut();
        if stay.is_empty() && lists.broken.is_empty() && kept.is_empty() {
            fs::remove_dir_all(literal(&self.dir)).map_err(io("delete", &self.dir))?;
            // (only when it was the last one)
            let _ = fs::remove_dir(game.dir.join(DIR));
            return Ok(kept);
        }
        for (_, dir) in back {
            fs::remove_dir_all(literal(&dir)).map_err(io("delete", &dir))?;
        }
        self.close(game)?;
        Ok(kept)
    }

    /// The folders of the kept lists that name one of the mods `of` and whose profiles aren't there any more: the only place that
    /// still knows their order.
    fn without_profile(&self, of: &[(String, PathBuf)]) -> Result<Vec<String>> {
        let there: BTreeSet<String> = self.profiles()?.iter().map(|(name, _)| name_key(name)).collect();
        let (names, _) = names_of(of)?;
        let (top, mut kept) = (self.dir.join(LISTS), Vec::new());
        for name in files::subfolders(&top)?.into_iter().filter(|name| !there.contains(&name_key(name))) {
            let at = top.join(&name).join(MOD_LIST);
            let list = missing_ok(fs::read(&at)).map_err(io("read", &at))?.unwrap_or_default();
            let list = String::from_utf8_lossy(&list);
            if list.lines().any(|line| line.get(1..).is_some_and(|name| names.contains(&name_key(name.trim_end())))) {
                log::warn!("import: the profile {name} isn't there any more: its lists stay in {}", at.display());
                kept.push(top.join(name).display().to_string());
            }
        }
        Ok(kept)
    }

    /// Puts every mod back to where it was, as it is now, and into the lists of the profiles there. One that can't be given
    /// back whole stays here. `told`: the bytes that are back, and of how many.
    ///
    /// # Errors
    ///
    /// The other manager's setup can't be read or its mods' folder isn't there (nothing was moved then), or a file can't be
    /// written.
    pub fn back(&mut self, game: &GameSetup, stop: &AtomicBool, told: &mut dyn FnMut(u64, u64)) -> Result<Back> {
        self.is_no_trial()?;
        let mods_dir = mo2::read(&self.note.at.dir)?.programs.mods_dir;
        if !mods_dir.is_dir() {
            return Err(Error::not_found("Folder", mods_dir.display().to_string()));
        }
        if let Some(why) = busy() {
            return Ok(Back { stopped: true, because: Some(why.to_owned()), ..Back::default() });
        }
        self.recover(game)?;
        let (lists, here) = (self.lists()?, by_origin(game)?);
        let is_place = |from: &Path| from.parent().is_some_and(|was| is_same_folder(was, &mods_dir));
        // (their lines before the mods: opened in between, the other manager would list what it finds at places of its own)
        let ready = lists.mods.iter().filter(|(from, _)| mod_from(&here, from).is_some() && is_place(from));
        let ready: Vec<_> = ready.map(|(from, dir)| (title(from), dir.clone())).collect();
        let half: Vec<_> = ready.iter().filter(|(_, dir)| dir.join(COMING).exists()).cloned().collect();
        self.keep_lists(&half)?;
        self.note.state = State::Back;
        self.save()?;
        mover::cut();
        self.write_lists(&ready, &half)?;
        let mut done = Back { left: lists.broken, ..Back::default() };
        let size = |dir: &PathBuf| {
            let list = FileList::read(&dir.join(LIST));
            list.map_or(0, |list| list.files.iter().map(|(.., was)| was.size).sum::<u64>())
        };
        let sizes: Vec<u64> = lists.mods.values().map(size).collect();
        let (mut before, total) = (0, sizes.iter().sum());
        for ((from, dir), size) in lists.mods.iter().zip(sizes) {
            let first = before;
            before += size;
            told(first, total);
            done.because = busy().map(str::to_owned);
            if done.because.is_some() || stop.load(Ordering::Relaxed) {
                done.stopped = true;
                return Ok(done);
            }
            let Some(name) = mod_from(&here, from) else {
                if !from.exists() {
                    done.gone.push(title(from));
                }
                continue;
            };
            if !is_place(from) {
                let (was, now) = (from.parent().unwrap_or(from).display(), mods_dir.display());
                let why = format!("it stays in Stroma: it was in {was}, and Mod Organizer 2 has its mods in {now} now");
                done.left.push((name.to_string(), why));
                continue;
            }
            // (what changed meanwhile is copied again, from its start: the bar stays where it is)
            let mut most = 0;
            let mut copied = |bytes: u64| {
                most = bytes.min(size).max(most);
                told(first + most, total);
            };
            let why = match give_away(game, name, dir, stop, &mut copied) {
                Ok(None) => {
                    done.mods.push(name.to_string());
                    continue;
                }
                Ok(Some(why)) => why,
                Err(Error::Stopped) => {
                    (done.stopped, done.because) = (true, busy().map(str::to_owned));
                    return Ok(done);
                }
                Err(e) if dir.join(HELD).join(name).exists() => {
                    let because = format!("{name} is out of the mods, and is put there again when you go on: {e}");
                    (done.stopped, done.because) = (true, Some(because));
                    return Ok(done);
                }
                Err(_) if !mods_dir.is_dir() => {
                    let because = format!("{} isn't there any more: is its drive connected?", mods_dir.display());
                    (done.stopped, done.because) = (true, Some(because));
                    return Ok(done);
                }
                Err(e) => e.to_string(),
            };
            let half = undo(dir, &game.mods_dir().join(name)).unwrap_or_else(|e| Some(e.to_string()));
            let half = half.map_or_else(String::new, |half| format!("; {half}"));
            done.left.push((name.to_string(), why + &half));
        }
        mover::cut();
        // (it would write its own lists over these)
        done.because = busy().map(str::to_owned);
        if done.because.is_some() {
            done.stopped = true;
            return Ok(done);
        }
        done.lists = self.finish(game)?;
        told(total, total);
        Ok(done)
    }
}

/// Writes down that the original of the mod whose list is in `dir` isn't this move's to delete any more.
fn is_over(dir: &Path) -> Result<()> {
    let at = dir.join(OVER);
    if at.exists() {
        return Ok(());
    }
    mover::write_new(&at, b"This mod's original is dealt with: Stroma deletes nothing there any more.\r\n")
}

/// The names of the mods `of`, and those of their files, as they are compared.
fn names_of(of: &[(String, PathBuf)]) -> Result<(BTreeSet<String>, BTreeSet<String>)> {
    let mut files = BTreeSet::new();
    for (_, dir) in of {
        let list = FileList::read(&dir.join(LIST))?;
        files.extend(list.files.iter().filter_map(|(old, ..)| old.rsplit('\\').next().map(name_key)));
    }
    Ok((of.iter().map(|(name, _)| name_key(name)).collect(), files))
}

/// Whether the two are one folder, however they are written.
fn is_same_folder(a: &Path, b: &Path) -> bool {
    let is_one = || Some(mover::same_path(&mover::real(a).ok()?, &mover::real(b).ok()?));
    mover::same_path(a, b) || is_one() == Some(true)
}

/// Gives the mod `name`, whose list is in `dir`, back and takes it out of the game. Why it stays, if it does. `told`: how much
/// of it was copied, in bytes.
///
/// # Errors
///
/// [`Error::Stopped`]: `stop` was set, or the other manager was opened. With any other the mod may be in [`HELD`], whole.
fn give_away(
    game: &GameSetup,
    name: &FolderName,
    dir: &Path,
    stop: &AtomicBool,
    told: &mut dyn FnMut(u64),
) -> Result<Option<String>> {
    let (list, at) = (FileList::read(&dir.join(LIST))?, game.mods_dir().join(name));
    let held = dir.join(HELD).join(name);
    for _ in 0..3 {
        let seen = match give_back(&list, dir, &at, stop, told)? {
            Given::All(seen) => seen,
            Given::Refused(why) => return Ok(Some(why)),
        };
        mover::cut();
        // (it lists what it finds at places of its own: only what is half there is put right the next time)
        if busy().is_some() {
            return Err(Error::Stopped);
        }
        // (what was changed in it meanwhile isn't there yet)
        match game.take_away(name, &held, &|away| Ok(mover::walk(away)?.1 == seen)) {
            Ok(true) => return Ok(None),
            Ok(false) => {}
            Err(e) if !at.exists() && !held.exists() => {
                log::warn!("{name} is back, but a profile may still have it: {e}");
                return Ok(None);
            }
            Err(e) => return Err(e),
        }
    }
    Ok(Some("it stays in Stroma: something keeps changing its files".into()))
}

/// Takes away what came back of the mod at `at` whose list is in `dir`, as far as it is still here. What of it stays there.
fn undo(dir: &Path, at: &Path) -> Result<Option<String>> {
    let marker = dir.join(COMING);
    if !marker.exists() {
        return Ok(None);
    }
    let (coming, mut stays) = (FileList::read(&marker)?, None);
    for (old, new, was) in &coming.files {
        let (there, here) = (coming.from.join(old), at.join(new));
        mover::remove(&mover::partial(&there))?;
        let Some(found) = stamp_of(&there)? else { continue };
        let is_ours = || Ok::<_, Error>(is_as(found, was) || is_same(&there, &here, &AtomicBool::new(false))?);
        if literal(&here).is_file() && is_ours()? {
            mover::remove(&there)?;
        } else {
            stays = Some(format!("{} is still there too", there.display()));
        }
    }
    for file in &coming.taken {
        let there = coming.from.join(file);
        if fs::read(literal(&there)).is_ok_and(|now| fs::read(dir.join(file)).is_ok_and(|kept| kept == now)) {
            mover::remove(&there)?;
        }
    }
    for folder in coming.folders.iter().rev() {
        // (one that has something else in it stays)
        let _ = mover::remove_dir(&if folder.is_empty() { coming.from.clone() } else { coming.from.join(folder) });
    }
    mover::remove(&marker)?;
    Ok(stays)
}

/// The size and date of the file at `path`; None: there is none.
fn stamp_of(path: &Path) -> Result<Option<mover::Stamp>> {
    let meta = missing_ok(fs::symlink_metadata(literal(path))).map_err(io("read", path))?;
    Ok(meta.map(|meta| mover::stamp(&meta)))
}

/// Whether a file is the one that `was`. A drive that isn't formatted with NTFS keeps its date less exactly: to 2 seconds.
const fn is_as((size, time): mover::Stamp, was: &Checked) -> bool {
    const MILLISECOND: i128 = 1_000_000;
    let is_rounded = time % (10 * MILLISECOND) == 0 && (time - was.time).abs() <= 2000 * MILLISECOND;
    size == was.size && (time == was.time || is_rounded)
}

/// The list `now` with those lines of the one that `was` which it lost and that are `wanted` (None: all): each after the one it came after.
/// `key`: what a line is about, if about something. `half`: what is taken out of `now` first where it `was` there.
fn merged(
    now: &[u8],
    was: &[u8],
    key: &dyn Fn(&str) -> Option<String>,
    wanted: Option<&BTreeSet<String>>,
    half: &BTreeSet<String>,
) -> Vec<u8> {
    // (plugins.txt is in Windows' own letters: then a byte is a letter, and the same byte again at the end)
    let is_text = std::str::from_utf8(now).is_ok() && std::str::from_utf8(was).is_ok();
    let read = |list: &[u8]| {
        if is_text {
            String::from_utf8_lossy(list).into_owned()
        } else {
            list.iter().map(|byte| char::from(*byte)).collect()
        }
    };
    let (now_text, was) = (read(now), read(was));
    let key = |line: &str| key(line.trim_start_matches('\u{feff}').trim_end());
    let mut lines: Vec<&str> = now_text.split_inclusive('\n').collect();
    let before: BTreeSet<String> =
        was.split_inclusive('\n').filter_map(key).filter(|name| half.contains(name)).collect();
    lines.retain(|line| key(line).is_none_or(|name| !before.contains(&name)));
    let mut keys: Vec<Option<String>> = lines.iter().map(|line| key(line)).collect();
    let known: BTreeSet<String> = keys.iter().flatten().cloned().collect();
    // (those that came before all others go right before the first of these: what is new there stays above them)
    let next = was
        .split_inclusive('\n')
        .filter_map(key)
        .find_map(|name| keys.iter().position(|key| *key == Some(name.clone())));
    let first = next.or_else(|| keys.iter().position(Option::is_some)).unwrap_or(keys.len());
    let (mut at, mut has_more) = (first, false);
    for line in was.split_inclusive('\n') {
        let Some(name) = key(line) else { continue };
        if let Some(found) = keys.iter().position(|key| key.as_ref() == Some(&name)) {
            at = found + 1;
        } else if wanted.is_none_or(|wanted| wanted.contains(&name)) && !known.contains(&name) {
            lines.insert(at, line);
            keys.insert(at, Some(name));
            (at, has_more) = (at + 1, true);
        }
    }
    if !has_more {
        return now.to_vec();
    }
    let end = if now_text.contains("\r\n") || !now_text.contains('\n') { "\r\n" } else { "\n" };
    let last = lines.len() - 1;
    let ended = |(n, line): (usize, &&str)| match line.trim_end_matches(['\r', '\n']) {
        text if n < last || line.ends_with('\n') => format!("{text}{end}"),
        text => text.to_owned(),
    };
    let text: String = lines.iter().enumerate().map(ended).collect();
    if is_text {
        text.into_bytes()
    } else {
        text.chars().filter_map(|letter| u8::try_from(letter).ok()).collect()
    }
}

/// The name of the mod that was at `from`.
fn title(from: &Path) -> String {
    from.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Where the mod was whose list is in `dir`; none: there is no list.
fn origin(dir: &Path) -> Result<Option<PathBuf>> {
    let at = dir.join(LIST);
    let Some(file) = missing_ok(fs::File::open(literal(&at))).map_err(io("read", &at))? else { return Ok(None) };
    let mut first = String::new();
    std::io::BufReader::new(file).read_line(&mut first).map_err(io("read", &at))?;
    let from = first.trim_end_matches(['\r', '\n']).strip_prefix("from\t").map(PathBuf::from);
    from.map(Some).ok_or_else(|| Error::Parse { path: at, message: "it doesn't say where the mod was".into() })
}

/// The first folder in `top` that isn't there yet, of those `named` by their numbers.
fn free_folder(top: &Path, named: impl Fn(usize) -> String) -> PathBuf {
    let mut n = 1;
    while top.join(named(n)).exists() {
        n += 1;
    }
    top.join(named(n))
}

/// Writes `content` in the place of the file at `path`. (Cut short it leaves nothing of a name that the next try doesn't use again:
/// this is another program's folder.)
fn replace(content: &[u8], path: &Path) -> Result<()> {
    let partial = path.with_extension("moving");
    mover::write_new(&partial, content)?;
    mover::flush(&partial).map_err(io("write", &partial))?;
    files::rename(&partial, path).map_err(io("replace", path))
}

/// Whether `m` is moved: what tools wrote is copied, as the other manager needs its folder.
fn can_move(m: &OtherMod) -> bool {
    !mo2::is_overwrite(m)
}

const fn linked((size, time): mover::Stamp) -> Checked {
    Checked { size, time, sum: String::new() }
}

/// Gives the file `from` the second name `to`; false: another drive, or too many names.
fn link(from: &Path, to: &Path) -> bool {
    #[cfg(test)]
    if tests::NO_LINKS.with(std::cell::Cell::get) {
        return false;
    }
    fs::hard_link(from, to).is_ok()
}

/// Gives each of `found` in `from` a second name in `to`; false: not possible, and nothing is there.
fn link_all(from: &Path, to: &Path, found: &BTreeMap<String, mover::Stamp>) -> bool {
    let link_one = |path: &&String| {
        let (from, to) = (literal(&from.join(path)), literal(&to.join(path)));
        // (of a link that would be another link, not the file)
        !fs::symlink_metadata(&from).is_ok_and(|meta| meta.is_symlink()) && link(&from, &to)
    };
    let paths: Vec<&String> = found.keys().collect();
    // (another drive says so at the first one)
    if !paths.first().is_none_or(link_one) {
        return false;
    }
    let all = files::at_once(paths.get(1..).unwrap_or_default(), link_one).into_iter().all(|done| done);
    if !all {
        for path in paths {
            let _ = fs::remove_file(literal(&to.join(path)));
        }
    }
    all
}

/// Brings the mod at `at` back to where the files on `list` were, with what was changed, added, hidden or removed in it since;
/// `kept`: where those are that were taken out. What it puts there is written down first ([`COMING`]), for [`undo`].
fn give_back(list: &FileList, kept: &Path, at: &Path, stop: &AtomicBool, told: &mut dyn FnMut(u64)) -> Result<Given> {
    let (_, here) = mover::walk(at)?;
    let is_own = list.is_own(at);
    let marker = kept.join(COMING);
    let earlier = if marker.exists() { FileList::read(&marker)? } else { FileList::default() };
    let mut brought: HashMap<String, (String, String, Checked)> =
        earlier.files.into_iter().map(|file| (name_key(&file.0), file)).collect();
    let olds: HashMap<String, &String> = list.files.iter().map(|(old, new, _)| (name_key(&shown(new)), old)).collect();
    let (start, mut wanted, mut all, mut any) =
        (list.start(), Vec::new(), BTreeSet::new(), list.taken.first().cloned());
    for (new, stamp) in here.iter().filter(|(path, _)| !is_own(path)) {
        let bare = shown(new);
        let old = match (olds.get(&name_key(&bare)), &start) {
            (Some(old), _) => shown(old),
            // (added since, or moved in it: where it would have been, when all of the mod was only put into a folder)
            (None, Some(start)) if starts(&bare, start) => bare[start.len()..].to_owned(),
            _ => {
                let why = "came into it since, and nobody can tell where it belongs there";
                return Ok(Given::Refused(format!("it stays in Stroma: {new} {why}")));
            }
        };
        let old = hidden_as(&old, new);
        if !all.insert(name_key(&old)) {
            let why = "it stays in Stroma: two of its files would be";
            return Ok(Given::Refused(format!(
                "{why} {old} there. Delete or rename one of them ({new}), then try again"
            )));
        }
        let there = list.from.join(&old);
        any = Some(old.clone());
        let Some(found) = stamp_of(&there)? else {
            wanted.push((old, new, *stamp));
            continue;
        };
        let was = brought.get(&name_key(&old)).map(|(.., was)| was);
        let is_ours = was.is_some_and(|was| is_as(found, was));
        // (its size and date alone say nothing after a power cut: there may be zeros in it)
        if is_same(&there, &at.join(new), stop)? {
            continue;
        }
        if !is_ours {
            let folder = list.from.display();
            return Ok(Given::Refused(format!("it stays in Stroma: another {old} is in {folder} already")));
        }
        // (brought before, and changed here since, or not whole there)
        wanted.push((old, new, *stamp));
    }
    take_back(&list.from, &mut brought, &all)?;
    let can_link = can_link(at, &list.from);
    if !can_link {
        let top = list.from.parent().unwrap_or(&list.from);
        mover::has_room(top, wanted.iter().map(|(.., (size, _))| size).sum())?;
    }
    let mut folders: BTreeSet<String> = list.folders.iter().cloned().chain([String::new()]).collect();
    for (old, ..) in &wanted {
        folders.extend(old.match_indices('\\').map(|(end, _)| old[..end].to_owned()));
    }
    let folder = |dir: &String| if dir.is_empty() { list.from.clone() } else { list.from.join(dir) };
    let taken: Vec<String> = list.taken.iter().filter(|file| !list.from.join(file).exists()).cloned().collect();
    let made = folders.iter().filter(|dir| !literal(&folder(dir)).exists()).cloned();
    let mut coming = FileList {
        from: list.from.clone(),
        folders: made.chain(earlier.folders).collect(),
        taken: taken.iter().cloned().chain(earlier.taken).collect(),
        ..FileList::default()
    };
    for (old, new, stamp) in &wanted {
        brought.insert(name_key(old), (old.clone(), (*new).clone(), linked(*stamp)));
    }
    coming.files = brought.into_values().collect();
    coming.write(&marker)?;
    // (what is there from here on is only known as Stroma's by it)
    mover::flush(&marker).map_err(io("write", &marker))?;
    mover::cut();
    files::create_dirs(folders.iter().map(|dir| literal(&folder(dir))))?;
    let (mut small, mut large) = (Vec::new(), Vec::new());
    for (old, new, (size, _)) in &wanted {
        mover::cut();
        let (there, here) = (list.from.join(old), at.join(new));
        mover::remove(&there)?;
        if !can_link || !link(&literal(&here), &literal(&there)) {
            if *size < 8 << 20 { &mut small } else { &mut large }.push((there, here, *size));
        }
    }
    copy_back(&small, &large, stop, told)?;
    for file in &taken {
        mover::copy_whole(&kept.join(file), &list.from.join(file), stop, &mut |_| {})?;
    }
    // (also when an earlier try brought all of it: the one here is deleted next)
    if let Some(written) = any.map(|any| list.from.join(any)).filter(|written| written.exists()) {
        mover::flush(&written).map_err(io("write", &written))?;
    }
    Ok(Given::All(here))
}

/// Copies files (where to, from where, how large): the small ones several at once, each large one alone. `told`: the bytes done.
fn copy_back(
    small: &[(PathBuf, PathBuf, u64)],
    large: &[(PathBuf, PathBuf, u64)],
    stop: &AtomicBool,
    told: &mut dyn FnMut(u64),
) -> Result<()> {
    let mut copied = 0;
    for some in small.chunks(64) {
        mover::cut();
        files::at_once(some, |(there, here, _)| mover::copy_whole(here, there, stop, &mut |_| {}))
            .into_iter()
            .collect::<Result<()>>()?;
        copied += some.iter().map(|(.., size)| size).sum::<u64>();
        told(copied);
    }
    for (there, here, size) in large {
        mover::cut();
        // (each byte is told twice: copied, then checked)
        let mut twice = 0;
        mover::copy_whole(here, there, stop, &mut |bytes| {
            twice += bytes;
            told(copied + twice / 2);
        })?;
        copied += *size;
    }
    Ok(())
}

/// Takes out of `from` again what an earlier try brought there and what isn't among `all` any more: gone in Stroma since, or
/// under another name. A file that was changed there stays.
fn take_back(
    from: &Path,
    brought: &mut HashMap<String, (String, String, Checked)>,
    all: &BTreeSet<String>,
) -> Result<()> {
    for (key, (old, _, was)) in brought.iter() {
        let there = from.join(old);
        if !all.contains(key) && stamp_of(&there)?.is_some_and(|found| is_as(found, was)) {
            mover::remove(&there)?;
        }
    }
    brought.retain(|key, _| all.contains(key));
    Ok(())
}

/// Whether a file at `here` can get a second name in the folder that `there` is in, or will be.
fn can_link(here: &Path, there: &Path) -> bool {
    let volume = |path: &Path| crate::desktop::volume_of(path).map(|(volume, _)| volume);
    #[cfg(test)]
    if tests::NO_LINKS.with(std::cell::Cell::get) {
        return false;
    }
    there.parent().and_then(volume).is_some_and(|theirs| volume(here) == Some(theirs))
}

/// `path` without the endings that hide a file or folder in it.
fn shown(path: &str) -> String {
    path.split('\\').map(stroma_vfs::shown_name).collect::<Vec<_>>().join("\\")
}

/// `old`, a path there, hidden as `new` is here, in the way Mod Organizer 2 does it.
fn hidden_as(old: &str, new: &str) -> String {
    let mut parts: Vec<String> = old.split('\\').map(str::to_owned).collect();
    let is_hidden = |part: &&str| stroma_vfs::shown_name(part) != *part;
    let count = parts.len();
    for (n, _) in new.rsplit('\\').enumerate().filter(|(_, part)| is_hidden(part)) {
        // (a folder that isn't there: then the file itself)
        parts[if n < count { count - 1 - n } else { count - 1 }].push_str(".mohidden");
    }
    parts.join("\\")
}

/// Whether the two files are one, or the same.
fn is_same(a: &Path, b: &Path, stop: &AtomicBool) -> Result<bool> {
    let id = |path: &Path| crate::desktop::file_id(&literal(path));
    if id(a).is_some() && id(a) == id(b) {
        return Ok(true);
    }
    let size = |path: &Path| fs::metadata(literal(path)).map(|meta| meta.len()).ok();
    let sum = |path: &Path| mover::sum_of(path, false, stop, &mut |_| {})?.ok_or(Error::Stopped);
    Ok(size(a) == size(b) && sum(a)? == sum(b)?)
}

/// Whether `path` starts with the folder `start` (with its `\\`), whatever the case.
fn starts(path: &str, start: &str) -> bool {
    path.get(..start.len()).is_some_and(|begin| same_name(begin, start))
}

impl FileList {
    /// Whether a file of the mod at `at` is Stroma's own there, and never was the other manager's.
    fn is_own(&self, at: &Path) -> impl Fn(&str) -> bool + '_ {
        let picture = ModInfo::read_or_default(&at.join(mod_info::FILE)).picture;
        move |path| {
            same_name(path, mod_info::FILE)
                || picture.as_ref().is_some_and(|own| same_name(own, path))
                || self.made.iter().any(|made| same_name(made, path))
        }
    }

    /// The folder that all of the mod was put into (`Data\`, or none: empty); None: its files were sorted in more ways.
    fn start(&self) -> Option<String> {
        let Some((old, new, _)) = self.files.first() else { return self.into.clone() };
        let start = new.strip_suffix(old.as_str())?;
        let is_so = self.files.iter().all(|(old, new, _)| new.strip_suffix(old.as_str()) == Some(start));
        (is_so && (start.is_empty() || start.ends_with('\\'))).then(|| start.to_owned())
    }

    /// Makes two files of those that are one under two names, there and in the mod at `at`: both managers have them for now, and
    /// what one writes into a file must not change the other's. One that is still the same file (a program has it open).
    fn part(&self, at: &Path) -> Option<String> {
        let mut shared = None;
        let id = |path: &Path| crate::desktop::file_id(&literal(path));
        for (old, new, _) in &self.files {
            let (there, here) = (self.from.join(old), at.join(new));
            if id(&there).is_none() || id(&there) != id(&here) {
                continue;
            }
            if let Err(e) = mover::split(&[&there], &AtomicBool::new(false)) {
                log::warn!("{} is the same file as {} for now: {e}", there.display(), here.display());
                shared = Some(old.clone());
            }
        }
        shared
    }

    /// Writes it to `at`, whole or not at all: a line each, its parts apart by a tab, which no name of a file can have.
    fn write(&self, at: &Path) -> Result<()> {
        let mut text = format!("from\t{}\n", self.from.display());
        let mut lines = |what: &str, all: &mut dyn Iterator<Item = &String>| {
            all.for_each(|path| text.extend([what, "\t", path, "\n"]));
        };
        lines("folder", &mut self.folders.iter());
        lines("taken", &mut self.taken.iter());
        lines("made", &mut self.made.iter());
        lines("into", &mut self.into.iter());
        for (old, new, Checked { size, time, sum }) in &self.files {
            text.extend(["file\t", sum, "\t", &size.to_string(), "\t", &time.to_string(), "\t", old, "\t", new, "\n"]);
        }
        let partial = mover::partial(at);
        mover::write_new(&partial, text.as_bytes())?;
        files::rename(&literal(&partial), &literal(at)).map_err(io("replace", at))
    }

    fn read(at: &Path) -> Result<Self> {
        let text = fs::read_to_string(literal(at)).map_err(io("read", at))?;
        let mut list = Self::default();
        for line in text.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            match parts[..] {
                ["from", path] => list.from = path.into(),
                ["folder", path] => drop(list.folders.insert(path.into())),
                ["taken", path] => list.taken.push(path.into()),
                ["made", path] => list.made.push(path.into()),
                ["into", path] => list.into = Some(path.into()),
                ["file", sum, size, time, old, new] => {
                    let broken = || Error::Parse { path: at.to_owned(), message: format!("what is meant by {line}?") };
                    let (size, time) = (size.parse().map_err(|_| broken())?, time.parse().map_err(|_| broken())?);
                    list.files.push((old.into(), new.into(), Checked { size, time, sum: sum.into() }));
                }
                _ => return Err(Error::Parse { path: at.to_owned(), message: format!("what is meant by {line}?") }),
            }
        }
        Ok(list)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::cell::Cell;
    use std::sync::{Mutex, MutexGuard};

    use super::super::{bring_in, compare, Came, Imported};
    use super::*;
    use crate::library::check::Judge;
    use crate::testing::files as make;

    thread_local! {
        pub static NO_LINKS: Cell<bool> = const { Cell::new(false) };
        pub static BUSY: Cell<Option<&'static str>> = const { Cell::new(None) };
    }

    pub(super) type Tree = BTreeMap<String, Vec<u8>>;

    pub(super) fn tree(top: &Path) -> Tree {
        let (dirs, found) = mover::walk(top).expect("read");
        let files = found.into_keys().map(|path| (path.clone(), fs::read(top.join(path)).expect("read")));
        dirs.into_iter().map(|dir| (dir + "\\", Vec::new())).chain(files).collect()
    }

    pub(super) struct Made {
        tmp: tempfile::TempDir,
        pub game: GameSetup,
        pub at: SetupRef,
    }

    impl Made {
        pub fn new() -> Self {
            let tmp = tempfile::tempdir().expect("made");
            let game = GameSetup::at(tmp.path().join("Library").join("Game"));
            game.create_folders().expect("made");
            let dir = tmp.path().join("MO2");
            make(
                &dir,
                &[
                    (
                        "ModOrganizer.ini",
                        "[General]\r\ngameName=Cyberpunk 2077\r\nselected_profile=@ByteArray(Main)\r\n",
                    ),
                    ("mods/Roads/archive/pc/mod/roads.archive", "roads"),
                    ("mods/Roads/archive/pc/mod/same.archive", "roads"),
                    ("mods/Roads/meta.ini", "[General]\nmodid=107\n"),
                    ("mods/Rain/loose.archive", "rain"),
                    ("mods/Rain/r6/tweaks/rain.yaml", "yaml"),
                    ("mods/Papers/readme.txt", "nothing for the game"),
                    ("mods/Looks_separator/meta.ini", ""),
                    ("overwrite/r6/cache/made.txt", "by a tool"),
                    ("profiles/Main/modlist.txt", "+Rain\r\n-Papers\r\n-Looks_separator\r\n+Roads\r\n"),
                ],
            );
            fs::create_dir_all(dir.join("mods\\Rain\\r6\\empty")).expect("made");
            let readme = dir.join("mods\\Papers\\readme.txt");
            let mut permissions = fs::metadata(&readme).expect("made").permissions();
            permissions.set_readonly(true);
            fs::set_permissions(readme, permissions).expect("made");
            let at = mo2::read(&dir).expect("made").at;
            Self { tmp, game, at }
        }

        pub fn mo2(&self) -> PathBuf {
            self.tmp.path().join("MO2")
        }

        fn target<'a>(&'a self, stop: &'a AtomicBool, moving: Option<&'a Moved>) -> Target<'a> {
            static TURN: Mutex<()> = Mutex::new(());
            let turn: &dyn Fn() -> MutexGuard<'static, ()> = &|| TURN.lock().expect("made");
            let judge = Judge { plugin: crate::games::plugin_for(1_091_500), game: None };
            Target { game: &self.game, judge, plugin_list: Vec::new(), stop, turn, moving }
        }

        /// Moves them, or goes on with it.
        pub fn import(&self) -> Imported {
            self.bring(false)
        }

        pub fn bring(&self, tries: bool) -> Imported {
            let setup =
                Moved::of(&self.game, &self.at).map_or_else(|| mo2::read(&self.at.dir), |it| it.setup(&self.game));
            let setup = setup.expect("made");
            let mut moving = Moved::begin(&self.game, &setup, &["Main".to_owned()], tries).expect("made");
            let stop = AtomicBool::new(false);
            let done =
                bring_in(&setup, &self.target(&stop, Some(&moving)), &["Main".to_owned()], &mut |done, total| {
                    assert!(done <= total);
                });
            let done = done.expect("made");
            if !done.stopped && tries {
                moving.is_in().expect("made");
            } else if !done.stopped {
                moving.close(&self.game).expect("made");
            }
            done
        }

        /// What Mod Organizer 2 does when it is opened: it drops the mods that are gone from its list, and puts those it
        /// doesn't know on top, off.
        pub fn open_the_other(&self) {
            let (file, mods) = (self.mo2().join("profiles\\Main\\modlist.txt"), self.mo2().join("mods"));
            let list = fs::read_to_string(&file).expect("made");
            let is_listed = |name: &String| list.lines().any(|line| line[1..] == **name);
            let new = files::subfolders(&mods).expect("made").into_iter().filter(|name| !is_listed(name));
            let new: String = new.flat_map(|name| ["-".to_owned(), name, "\r\n".to_owned()]).collect();
            let is_there = |line: &&str| mods.join(line[1..].trim_end()).is_dir();
            let old: String = list.split_inclusive('\n').filter(is_there).collect();
            fs::write(file, new + &old).expect("made");
        }

        fn their_list(&self) -> String {
            fs::read_to_string(self.mo2().join("profiles\\Main\\modlist.txt")).expect("made")
        }

        pub fn list(&self) -> Vec<String> {
            let order = self.game.saved_load_order(&FolderName::new("Main").expect("made")).expect("made");
            order
                .entries
                .iter()
                .map(|entry| {
                    format!(
                        "{} {}",
                        entry.name(),
                        matches!(entry, crate::library::load_order::Entry::Mod { enabled: true, .. })
                    )
                })
                .collect()
        }

        pub fn back(&self) -> Back {
            let mut moved = Moved::of(&self.game, &self.at).expect("made");
            moved.back(&self.game, &AtomicBool::new(false), &mut |_, _| {}).expect("made")
        }
    }

    /// On one drive, and as between two: each file copied.
    fn in_both_ways(test: fn()) {
        test();
        NO_LINKS.with(|no| no.set(true));
        test();
        NO_LINKS.with(|no| no.set(false));
    }

    #[test]
    fn mods_move_in_and_back_again() {
        in_both_ways(moves_in_and_back);
    }

    fn moves_in_and_back() {
        let made = Made::new();
        let before = tree(&made.mo2());
        let done = made.import();
        assert_eq!((done.mods.len(), done.came, &done.stay[..], &done.failed[..]), (4, Came::Moved, &[][..], &[][..]));
        let left: Vec<String> = files::subfolders(&made.mo2().join("mods")).expect("made");
        assert_eq!(left, ["Looks_separator"]);
        assert!(made.mo2().join("overwrite\\r6\\cache\\made.txt").is_file(), "copied only");
        let roads = made.game.mods_dir().join("Roads");
        assert_eq!(fs::read(roads.join("archive\\pc\\mod\\roads.archive")).expect("made"), b"roads");
        assert!(!roads.join("meta.ini").exists());
        let papers = made.game.mods_dir().join("Papers\\readme.txt");
        assert!(fs::metadata(papers).expect("made").permissions().readonly(), "as it was");
        assert_eq!(made.list().len(), 5);

        made.open_the_other();
        let list = fs::read_to_string(made.mo2().join("profiles\\Main\\modlist.txt")).expect("made");
        assert_eq!(list, "-Looks_separator\r\n");
        let back = made.back();
        assert_eq!((back.mods.len(), &back.left[..]), (3, &[][..]));
        let after = tree(&made.mo2());
        assert_eq!(after, before);
        assert!(!made.game.dir.join(DIR).exists());
        let names = made.game.mod_names().expect("made");
        assert_eq!(names.len(), 1, "what tools wrote was a copy: {names:?}");
    }

    #[test]
    fn a_move_that_is_cut_off_anywhere_goes_on_and_loses_nothing() {
        in_both_ways(cut_off_anywhere);
    }

    fn cut_off_anywhere() {
        let whole = Made::new();
        let before = tree(&whole.mo2().join("mods"));
        let known: BTreeSet<Vec<u8>> = before.values().cloned().collect();
        whole.import();
        let (end, list) = (tree(&whole.game.mods_dir()), whole.list());
        let without_dates =
            |tree: Tree| -> Tree { tree.into_iter().filter(|(path, _)| !path.ends_with("Mod.toml")).collect() };
        for at in 0.. {
            let made = Made::new();
            mover::cut_after(Some(at));
            let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| made.import())).is_err();
            mover::cut_after(None);
            let mut there: BTreeSet<Vec<u8>> = BTreeSet::new();
            for top in [made.mo2().join("mods"), made.game.mods_dir(), made.game.dir.join(DIR)] {
                there.extend(tree(&top).into_values());
            }
            assert!(known.is_subset(&there), "cut {at}: something is gone");
            if cut {
                made.open_the_other();
                made.import();
            }
            assert_eq!(without_dates(tree(&made.game.mods_dir())), without_dates(end.clone()), "cut {at}");
            assert_eq!(made.list(), list, "cut {at}");
            assert!(!made.mo2().join("mods\\Roads").exists() && !made.mo2().join("mods\\Rain").exists(), "cut {at}");
            made.back();
            assert_eq!(tree(&made.mo2().join("mods")), before, "cut {at}, and back");
            if !cut {
                assert!(at > 8, "it was cut off at {at} places only");
                break;
            }
        }
    }

    #[test]
    fn a_way_back_that_is_cut_off_goes_on() {
        in_both_ways(back_cut_off_anywhere);
    }

    fn back_cut_off_anywhere() {
        for at in 0.. {
            let made = Made::new();
            let before = tree(&made.mo2().join("mods"));
            made.import();
            mover::cut_after(Some(at));
            let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| made.back())).is_err();
            mover::cut_after(None);
            if cut {
                made.open_the_other();
                made.back();
            }
            assert_eq!(tree(&made.mo2().join("mods")), before, "cut {at}");
            assert_eq!(made.their_list(), "+Rain\r\n-Papers\r\n-Looks_separator\r\n+Roads\r\n", "cut {at}");
            assert!(!made.game.dir.join(DIR).exists(), "cut {at}");
            if !cut {
                assert!(at > 3, "it was cut off at {at} places only");
                break;
            }
        }
    }

    #[test]
    fn a_mod_goes_back_as_it_is_now_or_stays() {
        let made = Made::new();
        made.import();
        let mods = made.game.mods_dir();
        fs::write(mods.join("Roads\\archive\\pc\\mod\\roads.archive"), "changed here").unwrap();
        fs::write(mods.join("Roads\\new.txt"), "added here").unwrap();
        fs::remove_file(mods.join("Roads\\archive\\pc\\mod\\same.archive")).unwrap();
        // (its files were sorted into more than one folder: nobody can tell where another belongs)
        fs::write(mods.join("Rain\\r6\\new.txt"), "added here").unwrap();
        make(&made.mo2(), &[("mods/Papers/readme.txt", "installed again")]);
        let back = made.back();
        assert_eq!((back.left.len(), &back.mods[..]), (2, &["Roads".to_owned()][..]), "{back:?}");
        let theirs = made.mo2().join("mods");
        assert_eq!(fs::read(theirs.join("Papers\\readme.txt")).unwrap(), b"installed again");
        assert!(mods.join("Papers\\readme.txt").is_file(), "it stays here");
        assert!(!theirs.join("Rain").exists() && mods.join("Rain\\r6\\new.txt").is_file(), "all of it stays here");
        let roads = tree(&theirs.join("Roads"));
        assert_eq!(roads["archive\\pc\\mod\\roads.archive"], b"changed here");
        assert_eq!(roads["new.txt"], b"added here");
        assert!(!roads.contains_key("archive\\pc\\mod\\same.archive"));
        // (the one that is left can go back once the other is away)
        fs::remove_dir_all(theirs.join("Papers")).unwrap();
        fs::remove_file(mods.join("Rain\\r6\\new.txt")).unwrap();
        assert_eq!(made.back().mods, ["Papers", "Rain"]);
        assert!(!made.game.dir.join(DIR).exists());
    }

    #[test]
    fn a_program_in_a_mod_that_was_moved_becomes_a_tool() {
        let made = Made::new();
        let mods = made.mo2().join("mods").display().to_string().replace('\\', "/");
        let ini = made.mo2().join("ModOrganizer.ini");
        let game = made.tmp.path().join("Night City").display().to_string().replace('\\', "/");
        let named = format!("[General]\r\ngamePath=@ByteArray({game})");
        let text = fs::read_to_string(&ini).unwrap().replace("[General]", &named);
        let program = format!(
            "[customExecutables]\r\nsize=1\r\n1\\title=Paint\r\n1\\binary={mods}/Roads/tools/paint.exe\r\n1\\workingDirectory={mods}/Roads/tools\r\n1\\arguments=\r\n"
        );
        fs::write(ini, text + &program).unwrap();
        make(&made.mo2(), &[("mods/Roads/tools/paint.exe", "")]);
        let done = made.import();
        assert_eq!((&done.tools[..], &done.tools_left[..]), (&["Paint".to_owned()][..], &[][..]));
    }

    #[test]
    fn the_lists_keep_what_was_done_there_since() {
        let made = Made::new();
        made.import();
        let list = made.mo2().join("profiles\\Main\\modlist.txt");
        fs::write(&list, "+New\r\n-Looks_separator\r\n+Newer\r\n").unwrap();
        make(&made.mo2(), &[("mods/New/a.archive", "a"), ("mods/Newer/b.archive", "b")]);
        assert_eq!(made.import().mods, ["Newer", "New"], "and the others are in the new profile too:");
        let order = made.game.saved_load_order(&FolderName::new("Main (Mod Organizer 2)").unwrap()).unwrap();
        assert_eq!(order.entries.iter().filter(|entry| entry.mod_name().is_some()).count(), 6);
        made.back();
        let now = fs::read_to_string(&list).unwrap();
        assert_eq!(now, "+New\r\n+Rain\r\n-Papers\r\n-Looks_separator\r\n+Roads\r\n+Newer\r\n");
    }

    #[test]
    fn what_was_hidden_here_is_hidden_there() {
        let made = Made::new();
        made.import();
        let rain = made.game.mods_dir().join("Rain\\r6\\tweaks");
        fs::rename(rain.join("rain.yaml"), rain.join("rain.yaml.stromahidden")).unwrap();
        assert_eq!(made.back().left, []);
        let theirs = made.mo2().join("mods\\Rain");
        assert!(theirs.join("r6\\tweaks\\rain.yaml.mohidden").is_file() && theirs.join("loose.archive").is_file());
        assert_eq!(hidden_as("a\\b.esp", "Data\\a.stromahidden\\b.esp"), "a.mohidden\\b.esp");
        assert_eq!(hidden_as("b.esp", "Data.stromahidden\\b.esp"), "b.esp.mohidden");
    }

    #[test]
    fn one_whose_list_cannot_be_read_or_that_was_deleted_here_is_named() {
        let made = Made::new();
        made.import();
        let list = Moved::of(&made.game, &made.at).unwrap().dir.join("Mods\\Rain\\Files.txt");
        let good = fs::read(&list).unwrap();
        fs::write(&list, "broken").unwrap();
        made.game.take_away(&FolderName::new("Papers").unwrap(), &made.tmp.path().join("held"), &|_| Ok(true)).unwrap();
        let back = made.back();
        assert_eq!((&back.mods[..], &back.gone[..]), (&["Roads".to_owned()][..], &["Papers".to_owned()][..]));
        assert_eq!((back.left.len(), &*back.left[0].0), (1, "Rain"));
        fs::write(&list, good).unwrap();
        assert_eq!(made.back().mods, ["Rain"]);
        assert!(!made.game.dir.join(DIR).exists());
        let list = fs::read_to_string(made.mo2().join("profiles\\Main\\modlist.txt")).unwrap();
        assert_eq!(list, "+Rain\r\n-Papers\r\n-Looks_separator\r\n+Roads\r\n");
    }

    #[test]
    fn a_mod_that_cannot_be_read_stops_the_way_back() {
        let made = Made::new();
        made.import();
        let info = made.game.mods_dir().join("Rain\\Mod.toml");
        let good = fs::read(&info).unwrap();
        fs::write(&info, "= broken").unwrap();
        let mut moved = Moved::of(&made.game, &made.at).unwrap();
        assert!(moved.setup(&made.game).is_err());
        assert!(moved.back(&made.game, &AtomicBool::new(false), &mut |_, _| {}).is_err());
        assert!(made.game.mods_dir().join("Roads").is_dir(), "none went");
        fs::write(&info, good).unwrap();
        assert_eq!(made.back().mods.len(), 3);
    }

    #[test]
    fn one_large_mod_moves_the_bar_on_the_way_back() {
        let made = Made::new();
        fs::write(made.mo2().join("mods\\Roads\\large.archive"), vec![7; 40 << 20]).unwrap();
        NO_LINKS.set(true);
        made.import();
        let (mut moved, mut seen) = (Moved::of(&made.game, &made.at).unwrap(), Vec::new());
        let done = moved.back(&made.game, &AtomicBool::new(false), &mut |n, total| seen.push((n, total)));
        NO_LINKS.set(false);
        assert_eq!(done.unwrap().left, []);
        let total = seen[0].1;
        assert!(total > 40 << 20 && seen.iter().all(|(n, all)| n <= all && *all == total));
        assert!(seen.is_sorted());
        assert!(seen.iter().any(|(n, _)| (10 << 20..30 << 20).contains(n)), "{seen:?}");
    }

    #[test]
    fn a_way_back_that_is_ended_halfway_leaves_the_lists_right() {
        let made = Made::new();
        made.import();
        made.open_the_other();
        let (mut moved, stop) = (Moved::of(&made.game, &made.at).unwrap(), AtomicBool::new(false));
        let done = moved.back(&made.game, &stop, &mut |n, _| stop.store(n > 0, Ordering::Relaxed)).unwrap();
        assert_eq!((done.stopped, done.mods.len()), (true, 1));
        moved.setup(&made.game).unwrap(); // (the import's list of setups was opened)
        let mut moved = Moved::of(&made.game, &made.at).unwrap();
        assert_eq!(moved.stop(&made.game).unwrap(), []);
        made.open_the_other();
        let list = || fs::read_to_string(made.mo2().join("profiles\\Main\\modlist.txt")).unwrap();
        assert_eq!(list(), "-Papers\r\n-Looks_separator\r\n");
        assert_eq!(moved.over(&made.game), 2);
        assert_eq!(made.back().mods.len(), 2);
        assert_eq!(list(), "+Rain\r\n-Papers\r\n-Looks_separator\r\n+Roads\r\n");
    }

    #[test]
    fn another_version_installed_there_since_is_never_touched() {
        for no_links in [false, true] {
            NO_LINKS.with(|no| no.set(no_links));
            let made = Made::new();
            made.import();
            let (here, there) = (made.game.mods_dir().join("Roads"), made.mo2().join("mods\\Roads"));
            // (most of it unchanged, with the archive's dates)
            make(&there, &[("archive/pc/mod/roads.archive", "version 2")]);
            fs::copy(here.join("archive\\pc\\mod\\same.archive"), there.join("archive\\pc\\mod\\same.archive"))
                .unwrap();
            let before = tree(&there);
            made.import();
            assert_eq!(tree(&there), before);
            let back = made.back();
            assert_eq!((back.mods.len(), back.left.len()), (2, 1), "{back:?}");
            assert_eq!(tree(&there), before);
            assert_eq!(fs::read(here.join("archive\\pc\\mod\\roads.archive")).unwrap(), b"roads");
        }
        NO_LINKS.with(|no| no.set(false));
    }

    #[test]
    fn what_is_changed_while_it_goes_back_goes_too() {
        for no_links in [false, true] {
            NO_LINKS.with(|no| no.set(no_links));
            let made = Made::new();
            made.import();
            let moved = Moved::of(&made.game, &made.at).unwrap();
            let (name, at) = (FolderName::new("Roads").unwrap(), made.game.mods_dir().join("Roads"));
            let dir = moved.dir.join("Mods\\Roads");
            let list = FileList::read(&dir.join(LIST)).unwrap();
            let stop = AtomicBool::new(false);
            // (cut off after the copy, then an editor saves by replacing, one file goes and one is new)
            assert!(matches!(give_back(&list, &dir, &at, &stop, &mut |_| {}).unwrap(), Given::All(_)));
            let file = at.join("archive\\pc\\mod\\roads.archive");
            fs::write(at.join("new"), "changed since").unwrap();
            fs::rename(at.join("new"), &file).unwrap();
            fs::remove_file(at.join("archive\\pc\\mod\\same.archive")).unwrap();
            fs::write(at.join("more.txt"), "more").unwrap();
            assert_eq!(give_away(&made.game, &name, &dir, &stop, &mut |_| {}).unwrap(), None);
            let roads = tree(&made.mo2().join("mods\\Roads"));
            assert_eq!(roads["archive\\pc\\mod\\roads.archive"], b"changed since");
            assert_eq!(roads["more.txt"], b"more");
            assert!(!roads.contains_key("archive\\pc\\mod\\same.archive") && !at.exists());
        }
        NO_LINKS.with(|no| no.set(false));
    }

    #[test]
    fn a_copy_there_that_a_power_cut_emptied_is_brought_again() {
        NO_LINKS.set(true);
        let made = Made::new();
        let before = tree(&made.mo2().join("mods"));
        made.import();
        let moved = Moved::of(&made.game, &made.at).unwrap();
        let (dir, at) = (moved.dir.join("Mods\\Roads"), made.game.mods_dir().join("Roads"));
        let list = FileList::read(&dir.join(LIST)).unwrap();
        give_back(&list, &dir, &at, &AtomicBool::new(false), &mut |_| {}).unwrap();
        // (its size and date are right, and there are zeros in it)
        let there = made.mo2().join("mods\\Roads\\archive\\pc\\mod\\roads.archive");
        let when = fs::metadata(&there).unwrap().modified().unwrap();
        fs::write(&there, [0; 5]).unwrap();
        fs::File::options().write(true).open(&there).unwrap().set_modified(when).unwrap();
        assert_eq!(made.back().left, []);
        NO_LINKS.set(false);
        assert_eq!(tree(&made.mo2().join("mods")), before);
    }

    #[test]
    fn nothing_there_is_deleted_once_the_other_manager_is_open() {
        for no_links in [false, true] {
            NO_LINKS.set(no_links);
            let made = Made::new();
            let before = tree(&made.mo2().join("mods"));
            let setup = mo2::read(&made.at.dir).unwrap();
            let moving = Moved::begin(&made.game, &setup, &[], false).unwrap();
            let stop = AtomicBool::new(false);
            // (opened while the first is copied)
            let open = &mut |_, _| BUSY.set(Some("it is open"));
            let done = bring_in(&setup, &made.target(&stop, Some(&moving)), &[], open).unwrap();
            assert_eq!((done.stopped, done.because.as_deref(), done.mods.len()), (true, Some("it is open"), 1));
            assert_eq!(tree(&made.mo2().join("mods")), before);
            assert!(moving.settle(&made.game).is_err());
            assert_eq!(tree(&made.mo2().join("mods")), before);
            BUSY.set(None);
            let done = made.import();
            assert_eq!((done.stopped, &done.stay[..]), (false, &[][..]));
            assert_eq!(files::subfolders(&made.mo2().join("mods")).unwrap(), ["Looks_separator"]);
            made.back();
            assert_eq!(tree(&made.mo2().join("mods")), before);
        }
        NO_LINKS.set(false);
    }

    #[test]
    fn a_mod_that_was_on_its_way_is_there_for_the_next_import() {
        for tries in [false, true] {
            let made = Made::new();
            made.bring(tries);
            let mut moved = Moved::of(&made.game, &made.at).unwrap();
            let here = made.game.mods_dir().join("Rain");
            fs::write(here.join("mine.txt"), "added here").unwrap();
            let held = moved.dir.join("Mods\\Rain").join(HELD).join("Rain");
            fs::create_dir_all(held.parent().unwrap()).unwrap();
            fs::rename(&here, &held).unwrap();
            if !tries {
                // (on the way back already, and there again: then only copying is offered)
                moved.note.state = State::Back;
                moved.save().unwrap();
                make(&made.mo2(), &[("mods/Rain/loose.archive", "rain")]);
            }
            let setup = mo2::read(&made.at.dir).unwrap();
            let stop = AtomicBool::new(false);
            let target = made.target(&stop, tries.then_some(&moved));
            let done = bring_in(&setup, &target, &[], &mut |_, _| {}).unwrap();
            assert_eq!(done.mods.len(), 0, "{:?}", done.mods);
            assert_eq!(fs::read(here.join("mine.txt")).unwrap(), b"added here");
            assert!(!held.exists());
        }
    }

    #[test]
    fn what_was_brought_back_in_vain_goes_again() {
        for no_links in [false, true] {
            NO_LINKS.with(|no| no.set(no_links));
            let made = Made::new();
            made.import();
            let dir = Moved::of(&made.game, &made.at).unwrap().dir.join("Mods\\Rain");
            let (list, at) = (FileList::read(&dir.join(LIST)).unwrap(), made.game.mods_dir().join("Rain"));
            let before = tree(&at);
            give_back(&list, &dir, &at, &AtomicBool::new(false), &mut |_| {}).unwrap();
            assert!(made.mo2().join("mods\\Rain\\loose.archive").is_file());
            assert_eq!(undo(&dir, &at).unwrap(), None);
            assert!(!made.mo2().join("mods\\Rain").exists() && !dir.join(COMING).exists());
            assert_eq!(tree(&at), before);
        }
        NO_LINKS.with(|no| no.set(false));
    }

    #[test]
    fn a_folder_of_mods_that_is_elsewhere_now_gets_nothing() {
        let made = Made::new();
        made.import();
        let ini = made.mo2().join("ModOrganizer.ini");
        let text = fs::read_to_string(&ini).unwrap();
        fs::create_dir_all(made.mo2().join("others")).unwrap();
        fs::write(&ini, format!("{text}[Settings]\r\nmod_directory=%BASE_DIR%/others\r\n")).unwrap();
        let back = made.back();
        assert_eq!((back.mods.len(), back.left.len()), (0, 3));
        assert!(back.left[0].1.contains("others"), "{back:?}");
        fs::write(&ini, text).unwrap();
        assert_eq!(made.back().mods.len(), 3);
    }

    #[test]
    fn a_profile_that_is_made_is_not_made_again() {
        let made = Made::new();
        let moving = Moved::begin(&made.game, &mo2::read(&made.at.dir).unwrap(), &["Main".to_owned()], false).unwrap();
        moving.made("Main", "Main (2)").unwrap();
        made.game.create_folders().unwrap();
        fs::create_dir_all(made.game.profile_dir(&FolderName::new("Main (2)").unwrap())).unwrap();
        let done = made.import();
        let brought = "Main (2)".to_owned();
        assert_eq!((done.mods.len(), &done.profiles[..], &done.main), (4, &[brought.clone()][..], &Some(brought)));
        assert_eq!(made.import().profiles.len(), 1, "a new import brings it again");
    }

    #[test]
    fn lines_go_back_to_their_places() {
        let key = |line: &str| Some(line.trim_start_matches('*').to_lowercase());
        let wanted = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<BTreeSet<_>>();
        let of = |now: &[u8], was: &[u8], names: &[&str]| merged(now, was, &key, Some(&wanted(names)), &wanted(&[]));
        assert_eq!(of(b"a\nc", b"*a\n*b\nc\nd\n", &["b", "d"]), b"a\n*b\nc\nd\n");
        assert_eq!(of(b"", b"a\r\nb\r\n", &["a", "b"]), b"a\r\nb\r\n");
        assert_eq!(of(b"c\r\na", b"a\r\nb\r\nc", &["b"]), b"c\r\na\r\nb\r\n", "its order there counts");
        assert_eq!(of(b"\xfcber\n", b"\xfcber\nb\n", &["b"]), b"\xfcber\nb\n");
        assert_eq!(of(b"a\n", b"a\nb\n", &[]), b"a\n", "what was deleted there stays so");
        let now = merged(b"*b\nnew\na\nc\n", b"a\nb\nc\n", &key, None, &wanted(&["b", "new"]));
        assert_eq!(now, b"new\na\nb\nc\n", "one that was only half there");
    }

    #[test]
    fn a_mod_on_its_way_is_in_its_place_again() {
        let made = Made::new();
        made.import();
        let dir = Moved::of(&made.game, &made.at).unwrap().dir.join("Mods\\Roads");
        let (at, held) = (made.game.mods_dir().join("Roads"), dir.join(HELD).join("Roads"));
        fs::create_dir_all(held.parent().unwrap()).unwrap();
        fs::rename(&at, &held).unwrap();
        fs::write(held.join("new.txt"), "changed since").unwrap();
        assert_eq!(made.back().mods.len(), 3);
        assert_eq!(fs::read(made.mo2().join("mods\\Roads\\new.txt")).unwrap(), b"changed since");
    }

    #[test]
    fn two_files_that_would_be_one_there_keep_the_mod_here() {
        let made = Made::new();
        make(&made.mo2(), &[("mods/Rain/loose.archive.mohidden", "older")]);
        made.import();
        let rain = made.game.mods_dir().join("Rain");
        let shown = files::files_in(&rain).unwrap().into_iter().map(|(file, _)| file);
        let shown: Vec<_> = shown.filter(|file| file.ends_with("loose.archive")).collect();
        let [shown] = &shown[..] else { panic!("{shown:?}") };
        fs::rename(shown, shown.with_extension("archive.stromahidden")).unwrap();
        let back = made.back();
        assert_eq!((back.mods.len(), &*back.left[0].0), (2, "Rain"), "{back:?}");
        assert!(rain.is_dir() && !made.mo2().join("mods\\Rain").exists());
    }

    #[test]
    fn the_list_of_a_profile_that_was_renamed_there_is_kept() {
        let made = Made::new();
        made.import();
        made.open_the_other();
        let profiles = made.mo2().join("profiles");
        fs::rename(profiles.join("Main"), profiles.join("Main 2")).unwrap();
        let back = made.back();
        assert_eq!((back.mods.len(), back.lists.len()), (3, 1), "{back:?}");
        let kept = fs::read_to_string(Path::new(&back.lists[0]).join(MOD_LIST)).unwrap();
        assert_eq!(kept, "+Rain\r\n-Papers\r\n-Looks_separator\r\n+Roads\r\n");
    }

    #[test]
    fn what_a_tool_wrote_into_an_empty_mod_goes_back_too() {
        let made = Made::new();
        make(&made.mo2(), &[("mods/Output/meta.ini", "[General]\n")]);
        let list = made.mo2().join("profiles\\Main\\modlist.txt");
        fs::write(&list, "+Output\r\n".to_owned() + &made.their_list()).unwrap();
        assert_eq!(made.import().stay, []);
        make(&made.game.mods_dir(), &[("Output/r6/cache/made.txt", "by a tool")]);
        assert_eq!(made.back().left, []);
        assert_eq!(fs::read(made.mo2().join("mods\\Output\\r6\\cache\\made.txt")).unwrap(), b"by a tool");
    }

    #[test]
    fn nothing_ends_while_a_drive_is_away() {
        let made = Made::new();
        made.import();
        made.open_the_other();
        let mut moved = Moved::of(&made.game, &made.at).unwrap();
        let list = moved.dir.join("Mods\\Rain\\Files.txt");
        let text = fs::read_to_string(&list).unwrap();
        let (_, rest) = text.split_once('\n').unwrap();
        let is_free = |letter: &char| !Path::new(&format!("{letter}:\\")).exists();
        let letter = ('D'..='Z').rev().find(is_free).unwrap();
        fs::write(&list, format!("from\t{letter}:\\Mods\\Rain\n{rest}")).unwrap();
        for state in [State::Moving, State::Back] {
            moved.note.state = state;
            assert!(moved.stop(&made.game).unwrap_err().to_string().contains("connect it"));
        }
        assert!(moved.dir.join("Mods\\Roads\\Files.txt").is_file());
    }

    #[test]
    fn a_folder_of_mods_is_the_same_however_it_is_written() {
        let made = Made::new();
        let ini = made.mo2().join("ModOrganizer.ini");
        let mods = made.mo2().join("mods").display().to_string();
        made.import();
        let text = fs::read_to_string(&ini).unwrap();
        fs::write(&ini, format!("{text}[Settings]\r\nmod_directory={}/\r\n", mods.replace('\\', "/"))).unwrap();
        assert_eq!(made.back().mods.len(), 3);
    }

    #[test]
    fn a_date_that_another_drive_keeps_less_exactly_is_the_same() {
        let was = linked((5, 1_234_567_890_100));
        assert!(is_as((5, 1_234_567_890_100), &was) && is_as((5, 1_234_570_000_000), &was));
        assert!(is_as((5, 1_236_000_000_000), &was), "2 seconds");
        assert!(!is_as((5, 1_234_567_890_200), &was) && !is_as((6, 1_234_567_890_100), &was));
        assert!(!is_as((5, 1_238_000_000_000), &was));
    }

    #[test]
    fn an_original_that_is_open_is_told_and_leaves_nothing_beside_it() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let made = Made::new();
        let there = made.mo2().join("mods\\Rain\\loose.archive");
        // (read by a program that lets nobody delete it)
        let open = fs::OpenOptions::new().read(true).share_mode(1).open(&there).unwrap();
        let done = made.import();
        assert_eq!(done.stay.len(), 1, "{done:?}");
        assert!(done.stay[0].1.contains("one file in both"), "{done:?}");
        assert!(!mover::partial(&there).exists());
        drop(open);
        let mut moved = Moved::of(&made.game, &made.at).unwrap();
        moved.close(&made.game).unwrap();
        assert!(moved.dir.join("Mods\\Rain").join(OVER).exists(), "two files now");
    }

    #[test]
    fn it_can_be_ended_at_any_point_with_each_mod_whole_in_one_place() {
        for back in [false, true] {
            for at in 0.. {
                let made = Made::new();
                let before = tree(&made.mo2().join("mods"));
                if back {
                    made.import();
                }
                mover::cut_after(Some(at));
                let work = std::panic::AssertUnwindSafe(|| if back { drop(made.back()) } else { drop(made.import()) });
                let cut = std::panic::catch_unwind(work).is_err();
                mover::cut_after(None);
                if !cut {
                    break;
                }
                if let Some(mut moved) = Moved::of(&made.game, &made.at) {
                    assert_eq!(moved.stop(&made.game).unwrap(), [], "back {back}, cut {at}");
                }
                let theirs = made.mo2().join("mods");
                for (name, files) in [("Rain", 2), ("Roads", 3), ("Papers", 1)] {
                    let whole = |dir: PathBuf| dir.is_dir() && files::files_in(&dir).unwrap().len() >= files;
                    let there = theirs.join(name);
                    assert!(
                        !there.exists()
                            || tree(&there).iter().all(|(path, text)| before[&format!("{name}\\{path}")] == *text)
                    );
                    let (there, here) = (whole(there), whole(made.game.mods_dir().join(name)));
                    assert!(there != here, "back {back}, cut {at}: {name} is there: {there}, here: {here}");
                }
            }
        }
    }

    #[test]
    fn it_ends_nothing_where_the_other_manager_is_gone_or_open() {
        let made = Made::new();
        made.import();
        let ini = made.mo2().join("ModOrganizer.ini");
        fs::rename(&ini, made.mo2().join("away.ini")).unwrap();
        let mut moved = Moved::of(&made.game, &made.at).unwrap();
        assert!(moved.back(&made.game, &AtomicBool::new(false), &mut |_, _| {}).is_err());
        assert_eq!(Moved::of(&made.game, &made.at).unwrap().note.state, State::Done);
        assert!(made.game.mods_dir().join("Rain").is_dir());
        BUSY.with(|busy| busy.set(Some("open")));
        assert!(moved.stop(&made.game).is_err());
        BUSY.with(|busy| busy.set(None));
    }

    #[test]
    fn a_mod_with_a_file_that_stroma_needs_the_name_of_is_copied() {
        for no_links in [false, true] {
            NO_LINKS.with(|no| no.set(no_links));
            let made = Made::new();
            make(&made.mo2(), &[("mods/Rain/Mod.toml", "its own")]);
            let done = made.import();
            assert_eq!(done.stay.len(), 1, "{done:?}");
            assert_eq!(fs::read(made.mo2().join("mods\\Rain\\Mod.toml")).unwrap(), b"its own");
        }
        NO_LINKS.with(|no| no.set(false));
    }

    #[test]
    fn it_stops_between_two_mods_when_told() {
        let made = Made::new();
        let setup = mo2::read(&made.at.dir).unwrap();
        let moving = Moved::begin(&made.game, &setup, &[], false).unwrap();
        let stop = AtomicBool::new(false);
        let done =
            bring_in(&setup, &made.target(&stop, Some(&moving)), &[], &mut |_, _| stop.store(true, Ordering::Relaxed));
        let done = done.unwrap();
        assert_eq!((done.stopped, done.mods.len(), moving.over(&made.game)), (true, 1, 1));
    }

    #[test]
    fn it_stops_when_the_other_manager_is_opened_and_what_was_copied_before_stays() {
        let made = Made::new();
        BUSY.with(|busy| busy.set(Some("open")));
        let done = made.import();
        BUSY.with(|busy| busy.set(None));
        assert_eq!((done.stopped, done.because.as_deref(), done.mods.len()), (true, Some("open"), 0));
        let moved = Moved::of(&made.game, &made.at).unwrap();
        assert_eq!((moved.note.state, moved.over(&made.game), moved.note.mods), (State::Moving, 0, 3));

        let setup = mo2::read(&made.at.dir).unwrap();
        let stop = AtomicBool::new(false);
        bring_in(&setup, &made.target(&stop, None), &[], &mut |_, _| {}).unwrap();
        assert_eq!(compare(&setup, &made.game).unwrap().copy, []);
        let done = made.import();
        assert_eq!((done.mods.len(), done.already, done.stay.len()), (0, 4, 3), "{done:?}");
        assert!(made.mo2().join("mods\\Rain").is_dir());
    }
}
