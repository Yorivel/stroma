//! Try Out (#132): the import's Move without its end. The mods are in Stroma and in Mod Organizer 2, and each file is one under
//! two names, so the second setup takes almost no room. It is meant for a while only: what writes into a file in place changes
//! it in both.
//!
//! It ends in one of three ways: the originals are deleted ([`Moved::keep_only`]), Stroma gets files of its own
//! ([`Moved::part`]), or the mods leave Stroma again ([`Moved::take_out`]). Each goes from mod to mod and can be stopped between
//! two: what isn't dealt with is still being tried out then, and any of the three goes on from there. Only mods that came in by
//! the trial are touched. Whether a file is still shared is asked of Windows, not of the lists: the other manager's mods may
//! have been renamed since.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use super::{
    busy, by_origin, is_as, is_over, is_same, linked, mod_from, stamp_of, title, FileList, Moved, State, DIR, HELD,
    LIST, OVER,
};
use crate::error::{io, Error, Result};
use crate::files::{self, literal, missing_ok, name_key, same_name, FolderName};
use crate::library::meta_ini::OF_MANAGERS;
use crate::library::GameSetup;
use crate::mover::{self, Checked};
use crate::other_managers::{mo2, Setup};

/// A mod that could only be copied: its files as they were then ([`FileList`]).
pub(super) const COPIED: &str = "Copied.txt";
/// Beside it: the files it was copied from. None: they couldn't be read, so nobody can tell later whether they are all there.
pub(super) const ORIGINALS: &str = "Originals.txt";

/// What came of ending a trial.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ended {
    /// The mods that left Stroma.
    pub mods: Vec<String>,
    /// Those that stay, or that couldn't be dealt with, and why.
    pub left: Vec<(String, String)>,
    /// It isn't over: the user stopped it, or something couldn't be done yet.
    pub open: bool,
    /// Why it was stopped, when it wasn't the user.
    pub because: Option<String>,
}

/// Why the mods of `setup` can't be tried out in `game`, whose move is refused for the reason `refused`; None: they can.
pub fn not_tried(setup: &Setup, game: &GameSetup, refused: Option<&str>) -> Option<String> {
    if let Some(why) = refused {
        return Some(why.to_owned());
    }
    if Moved::of(game, &setup.at).is_some_and(|moved| !moved.is_trial()) {
        return Some("its mods were moved into Stroma before".into());
    }
    let volume = |path: &Path| crate::desktop::volume_of(path).map(|(volume, _)| volume);
    let is_one_drive = volume(&setup.programs.mods_dir).is_some_and(|theirs| volume(&game.dir) == Some(theirs));
    (!is_one_drive).then(|| "it only works where its mods and the game's Stroma library are on the same drive".into())
}

/// The files of the mod at `at` that have another name elsewhere, and their sizes.
fn shared_in(at: &Path) -> Result<Vec<(PathBuf, u64)>> {
    let (_, found) = mover::walk(at)?;
    let found: Vec<_> = found.into_iter().map(|(path, (size, _))| (at.join(path), size)).collect();
    let names = files::at_once(&found, |(path, _)| crate::desktop::names_of_file(&literal(path)));
    let mut shared = Vec::new();
    for ((path, size), names) in found.into_iter().zip(names) {
        match names {
            // (nobody knows then whether it is shared)
            None => {
                let why = "it can't be looked at: does another program have it open?";
                return Err(Error::refused("File", path.display().to_string(), why));
            }
            Some(names) if names > 1 => shared.push((path, size)),
            Some(_) => {}
        }
    }
    Ok(shared)
}

/// Makes the files of the mod at `at` its own: how many weren't. None: `stop` was set.
fn part_mod(at: &Path, stop: &AtomicBool, told: &mut dyn FnMut(u64)) -> Result<Option<usize>> {
    let shared = shared_in(at)?;
    let count = shared.len();
    mover::has_room(at, shared.iter().map(|(_, size)| size).sum())?;
    for (path, size) in shared {
        mover::cut();
        match mover::copy_whole(&path, &path, stop) {
            Err(Error::Stopped) => return Ok(None),
            done => done?,
        }
        told(size);
    }
    Ok(Some(count))
}

/// [`part_mod`] that nobody stops.
fn part_whole(at: &Path) -> Result<usize> {
    part_mod(at, &AtomicBool::new(false), &mut |_| {}).map(Option::unwrap_or_default)
}

impl FileList {
    /// Why the mod at `at` isn't all in the other manager's folder any more; None: it is, so nothing is lost with it here.
    fn is_only_here(&self, at: &Path, originals: Option<&Self>) -> Result<Option<String>> {
        let (_, found) = mover::walk(at)?;
        let is_own = self.is_own(at);
        let known: HashMap<String, &(String, String, Checked)> =
            self.files.iter().map(|file| (name_key(&file.1), file)).collect();
        let here: Vec<_> = found.iter().filter(|(path, _)| !is_own(path)).collect();
        if !self.from.is_dir() {
            return Ok(Some("Mod Organizer 2 doesn't have it any more".into()));
        }
        if let Some(why) = originals.map(FileList::is_still_there).transpose()?.flatten() {
            return Ok(Some(why));
        }
        for (path, stamp) in &here {
            let Some((old, _, was)) = known.get(&name_key(path)) else {
                return Ok(Some(format!("you added {path} to it")));
            };
            if originals.is_some() {
                if !is_as(**stamp, was) {
                    return Ok(Some(format!("its {path} was changed")));
                }
                continue;
            }
            let there = self.from.join(old);
            if stamp_of(&there)?.is_none() {
                return Ok(Some(format!("Mod Organizer 2 doesn't have its {old} any more")));
            }
            if !is_same(&there, &at.join(path), &AtomicBool::new(false))? {
                return Ok(Some(format!("its {path} was changed")));
            }
        }
        let is_whole = here.len() == self.files.len();
        Ok((!is_whole).then(|| "you deleted or renamed files in it".into()))
    }

    /// The files that a mod was copied from, as they were: why they aren't all there as they are listed; None: they are.
    fn is_still_there(&self) -> Result<Option<String>> {
        for (old, _, was) in &self.files {
            if !stamp_of(&self.from.join(old))?.is_some_and(|found| is_as(found, was)) {
                return Ok(Some(format!("Mod Organizer 2 has no {old} any more, or another one")));
            }
        }
        Ok(None)
    }

    /// The list by which the originals of the mod at `at` may be deleted: every one that is there is the same as here. None: one
    /// isn't, so the mod was changed in one of the two.
    fn to_delete(&self, at: &Path) -> Result<Option<Self>> {
        let id = |path: &Path| crate::desktop::file_id(&literal(path));
        let mut files = Vec::new();
        for (old, new, _) in &self.files {
            let (there, here) = (self.from.join(old), at.join(new));
            let Some((size, time)) = stamp_of(&there)? else { continue };
            if id(&there).is_some() && id(&there) == id(&here) {
                files.push((old.clone(), new.clone(), linked((size, time))));
                continue;
            }
            // (two files by now: the mods are on another drive, say)
            let stop = AtomicBool::new(false);
            if stamp_of(&here)?.is_none() || !is_same(&there, &here, &stop)? {
                return Ok(None);
            }
            let Some(sum) = mover::sum_of(&here, false, &stop, &mut |_| {})? else { return Err(Error::Stopped) };
            files.push((old.clone(), new.clone(), Checked { size, time, sum }));
        }
        Ok(Some(Self { from: self.from.clone(), files, taken: self.taken.clone(), ..Self::default() }))
    }
}

impl Moved {
    /// The mods are in both, and share their files.
    pub fn is_trial(&self) -> bool {
        self.note.state == State::Trying
    }

    /// Refuses what only a move has: its end, and its way back.
    pub(super) fn is_no_trial(&self) -> Result<()> {
        if self.is_trial() {
            let why = "its mods are only being tried out: end that in the import's report";
            return Err(Error::refused("Setup", self.note.setup.clone(), why));
        }
        Ok(())
    }

    /// The files of a mod that is only copied, before that. None: they can't be read.
    pub fn originals(from: &Path) -> Option<Vec<(String, mover::Stamp)>> {
        let found = mover::walk(from).inspect_err(|e| log::warn!("import: {}: {e}", from.display())).ok()?.1;
        let is_managers = |path: &str| OF_MANAGERS.iter().any(|own| same_name(own, path));
        Some(found.into_iter().filter(|(path, _)| !is_managers(path)).collect())
    }

    /// The mod that was at `from`, with the files `originals`, is copied to `at`: how both are now, to know later whether
    /// anything was changed.
    pub fn copied(&self, from: &Path, originals: Option<Vec<(String, mover::Stamp)>>, at: &Path) -> Result<()> {
        let listed = |files: Vec<(String, mover::Stamp)>| {
            let files = files.into_iter().map(|(path, stamp)| (path.clone(), path, linked(stamp))).collect();
            FileList { from: from.to_owned(), files, ..FileList::default() }
        };
        let nothing = FileList::default();
        let is_own = nothing.is_own(at);
        let here = mover::walk(at)?.1.into_iter().filter(|(path, _)| !is_own(path)).collect();
        let dir = self.place(from);
        files::create_dirs([literal(&dir)])?;
        if let Some(originals) = originals {
            listed(originals).write(&dir.join(ORIGINALS))?;
        }
        listed(here).write(&dir.join(COPIED))
    }

    /// The trial's import is whole: importing again makes its profiles anew.
    pub fn is_in(&mut self) -> Result<()> {
        self.note.made.clear();
        self.save()
    }

    /// The mods here that came from another manager, but for those of another setup's trial: by where they were.
    fn mine(&self, game: &GameSetup) -> Result<HashMap<String, FolderName>> {
        let mut here = by_origin(game)?;
        for other in Self::all(game).iter().filter(|it| it.is_trial() && it.dir != self.dir) {
            for from in other.lists()?.mods.into_keys() {
                here.remove(&name_key(&from.display().to_string()));
            }
        }
        Ok(here)
    }

    /// What files of Stroma's own would take, in bytes: that much is shared still. (Every file is asked.)
    pub fn shared(&self, game: &GameSetup) -> Result<u64> {
        let mut all = 0;
        for name in self.mine(game)?.into_values() {
            all += shared_in(&game.mods_dir().join(&name))?.iter().map(|(_, size)| size).sum::<u64>();
        }
        Ok(all)
    }

    /// Ends the trial as a move: the originals of the mods that were tried out are deleted. One that isn't the same in both any
    /// more keeps its original, and its files here become its own. What isn't in Stroma stays where it is.
    pub fn keep_only(self, game: &GameSetup, stop: &AtomicBool, told: &mut dyn FnMut(u64, u64)) -> Result<Ended> {
        self.reachable()?;
        self.recover(game)?;
        let (here, lists) = (by_origin(game)?, self.lists()?);
        let (total, mut done) = (lists.mods.len() as u64, Ended::default());
        if busy().is_none() {
            self.keep_lists(&[])?;
        }
        for (n, (from, dir)) in (0..).zip(&lists.mods) {
            told(n, total);
            done.because = busy().map(str::to_owned);
            if done.because.is_some() || stop.load(Ordering::Relaxed) {
                done.open = true;
                return Ok(done);
            }
            // (deleted here: it stays there)
            let Some(name) = mod_from(&here, from) else { continue };
            match self.keep_one(dir, &game.mods_dir().join(name)) {
                Ok(why) => done.left.extend(why.map(|why| (name.to_string(), why))),
                Err(e) => {
                    done.open = true;
                    done.left.push((name.to_string(), format!("its files are still shared: {e}")));
                }
            }
        }
        done.left.extend(lists.broken);
        done.left.extend(self.only_copied(&here)?);
        self.end(game, done)
    }

    /// The mods that could only be copied, and are in both for good, so. (Overwrite always is: nobody expects it to go.)
    fn only_copied(&self, here: &HashMap<String, FolderName>) -> Result<Vec<(String, String)>> {
        let overwrite = mo2::overwrite_dir(&self.note.at.dir)?;
        let mut copies = Vec::new();
        for dir in self.mod_dirs()? {
            let at = dir.join(ORIGINALS);
            if dir.join(LIST).exists() || !at.exists() {
                continue;
            }
            let from = FileList::read(&at)?.from;
            let Some(name) = mod_from(here, &from).filter(|_| from.exists()) else { continue };
            if !crate::libraries::same_dir(&from, &overwrite) {
                copies.push((name.to_string(), "it was copied, so the one in Mod Organizer 2 wasn't deleted".into()));
            }
        }
        Ok(copies)
    }

    /// Deletes the original of the mod at `at`, whose list is in `dir`. Why it isn't gone, or not all of it.
    fn keep_one(&self, dir: &Path, at: &Path) -> Result<Option<String>> {
        let mut why = None;
        if !dir.join(OVER).exists() {
            let list = FileList::read(&dir.join(LIST))?;
            if !list.from.exists() {
                // (renamed there, when somebody has its files still)
                let renamed = "it has another name in Mod Organizer 2 now, so it is still there";
                why = (part_whole(at)? > 0).then(|| renamed.into());
                if why.is_none() {
                    is_over(dir)?;
                }
                return Ok(why);
            }
            let Some(list) = list.to_delete(at)? else {
                part_whole(at)?;
                let from = list.from.display();
                return Ok(Some(format!("it isn't the same in both any more, so the one in {from} wasn't deleted")));
            };
            why = self.free(&list, at, true)?;
        }
        // (one that was renamed or copied there within the mods)
        if part_whole(at)? > 0 && why.is_none() {
            why = Some("some of its files are still in Mod Organizer 2, under other names".into());
        }
        if why.is_some() {
            is_over(dir)?;
        }
        Ok(why)
    }

    /// Ends the trial with the mods in both: Stroma gets files of its own.
    pub fn part(self, game: &GameSetup, stop: &AtomicBool, told: &mut dyn FnMut(u64, u64)) -> Result<Ended> {
        self.recover(game)?;
        let (mut done, mut bytes, total) = (Ended::default(), 0, self.shared(game)?);
        // (all that came from elsewhere, not only what the lists name: one that can't be read shares its files too)
        for name in self.mine(game)?.into_values() {
            let parted = part_mod(&game.mods_dir().join(&name), stop, &mut |size| {
                bytes += size;
                told(bytes.min(total), total);
            });
            match parted {
                Ok(Some(_)) => {}
                Ok(None) => return Ok(Ended { open: true, ..done }),
                Err(e) => done.left.push((name.to_string(), e.to_string())),
            }
        }
        done.open = !done.left.is_empty();
        self.end(game, done)
    }

    /// Ends the trial without Stroma: every mod that is whole in the other manager's folder leaves the game. One that was
    /// changed stays, with files of its own.
    pub fn take_out(self, game: &GameSetup, stop: &AtomicBool, told: &mut dyn FnMut(u64, u64)) -> Result<Ended> {
        self.reachable()?;
        self.recover(game)?;
        let (here, dirs, mut done) = (by_origin(game)?, self.mod_dirs()?, Ended::default());
        let total = dirs.len() as u64;
        for (n, dir) in (0..).zip(&dirs) {
            told(n, total);
            if stop.load(Ordering::Relaxed) {
                return Ok(Ended { open: true, ..done });
            }
            let is_copied = !dir.join(LIST).exists();
            let at = dir.join(if is_copied { COPIED } else { LIST });
            // (one that didn't come in has none)
            if !at.exists() {
                continue;
            }
            let list = match FileList::read(&at) {
                Ok(list) => list,
                Err(e) => {
                    done.left.push((title(dir), e.to_string()));
                    continue;
                }
            };
            let Some(name) = mod_from(&here, &list.from) else { continue };
            match leave(game, name, dir, &list, is_copied) {
                Ok(None) => done.mods.push(name.to_string()),
                Ok(Some(why)) => done.left.push((name.to_string(), format!("it stays in Stroma: {why}"))),
                Err(e) => {
                    done.open = true;
                    done.left.push((name.to_string(), e.to_string()));
                }
            }
        }
        // (what stays gets files of its own; also one whose list can't be read, which names no mod)
        for name in self.mine(game)?.into_values() {
            if let Err(e) = part_whole(&game.mods_dir().join(&name)) {
                done.open = true;
                done.left.push((name.to_string(), format!("its files are still shared: {e}")));
            }
        }
        told(total, total);
        self.end(game, done)
    }

    /// The trial is over, unless something of it is `open`. Of the mods whose originals were deleted the lists stay, for Move
    /// Back.
    fn end(mut self, game: &GameSetup, done: Ended) -> Result<Ended> {
        if done.open {
            return Ok(done);
        }
        let (here, mut is_moved) = (by_origin(game)?, false);
        let lists = self.lists()?.mods;
        for dir in self.mod_dirs()? {
            let from = lists.iter().find_map(|(from, at)| (*at == dir).then_some(from));
            if from.is_some_and(|from| mod_from(&here, from).is_some()) && dir.join(OVER).exists() {
                is_moved = true;
            } else {
                fs::remove_dir_all(literal(&dir)).map_err(io("delete", &dir))?;
            }
        }
        if is_moved {
            self.note.state = State::Done;
            self.note.made.clear();
            self.save()?;
            return Ok(done);
        }
        fs::remove_dir_all(literal(&self.dir)).map_err(io("delete", &self.dir))?;
        // (only when it was the last one)
        let _ = fs::remove_dir(game.dir.join(DIR));
        Ok(done)
    }
}

/// Takes the mod `name`, whose list is in `dir`, out of the game. Why it stays, if it does.
fn leave(game: &GameSetup, name: &FolderName, dir: &Path, list: &FileList, is_copied: bool) -> Result<Option<String>> {
    let originals = missing_ok(fs::metadata(literal(&dir.join(ORIGINALS)))).map_err(io("read", dir))?;
    let originals = originals.map(|_| FileList::read(&dir.join(ORIGINALS))).transpose()?;
    if is_copied && originals.is_none() {
        return Ok(Some("Stroma can't tell whether Mod Organizer 2 still has all of it".into()));
    }
    let originals = originals.as_ref().filter(|_| is_copied);
    if let Some(why) = list.is_only_here(&game.mods_dir().join(name), originals)? {
        return Ok(Some(why));
    }
    // (it is looked at once more where nobody else changes it)
    let is_whole = |held: &Path| Ok(list.is_only_here(held, originals)?.is_none());
    let is_out = game.take_away(name, &dir.join(HELD).join(name), &is_whole)?;
    Ok((!is_out).then(|| "something was just changed in it".into()))
}

#[cfg(all(test, windows))]
mod tests {
    use super::super::super::Came;
    use super::super::tests::{tree, Made, Tree, BUSY, NO_LINKS};
    use super::*;
    use crate::other_managers::moving::Back;

    fn trial(made: &Made) -> Moved {
        Moved::of(&made.game, &made.at).expect("made")
    }

    #[derive(Clone, Copy)]
    enum How {
        Only,
        Both,
        Stop,
    }

    fn end(made: &Made, how: How) -> Ended {
        let (moved, stop) = (trial(made), AtomicBool::new(false));
        let told = &mut |done, total| assert!(done <= total);
        match how {
            How::Only => moved.keep_only(&made.game, &stop, told),
            How::Both => moved.part(&made.game, &stop, told),
            How::Stop => moved.take_out(&made.game, &stop, told),
        }
        .expect("made")
    }

    fn mods(made: &Made) -> Vec<String> {
        files::subfolders(&made.game.mods_dir()).expect("made")
    }

    /// Whether a file of the mod is one with another.
    fn is_shared(made: &Made, name: &str) -> bool {
        !shared_in(&made.game.mods_dir().join(name)).expect("made").is_empty()
    }

    fn is_read_only(path: &Path) -> bool {
        fs::metadata(path).expect("made").permissions().readonly()
    }

    #[test]
    fn a_trial_takes_no_room_and_leaves_everything_there_as_it_is() {
        let made = Made::new();
        let before = tree(&made.mo2());
        let done = made.bring(true);
        assert_eq!((done.mods.len(), done.came, &done.stay[..], &done.failed[..]), (4, Came::Trying, &[][..], &[][..]));
        assert_eq!(tree(&made.mo2()), before);
        assert_eq!(made.list().len(), 5);
        assert!(["Roads", "Rain", "Papers"].iter().all(|name| is_shared(&made, name)));
        assert_eq!(trial(&made).shared(&made.game).expect("made"), 38);
        let refused = |it: Result<Back>| it.expect_err("refused").to_string();
        let why = refused(trial(&made).back(&made.game, &AtomicBool::new(false), &mut |_, _| {}));
        assert!(why.contains("tried out"), "{why}");
        assert!(trial(&made).stop(&made.game).is_err());
        assert_eq!(tree(&made.mo2()), before);
        // (again: nothing comes twice)
        let again = made.bring(true);
        assert_eq!((again.mods.len(), again.already), (0, 4));
    }

    #[test]
    fn it_ends_without_stroma() {
        let made = Made::new();
        let before = tree(&made.mo2());
        made.bring(true);
        let ended = end(&made, How::Stop);
        assert_eq!((ended.mods.len(), &ended.left[..], ended.open), (4, &[][..], false));
        assert_eq!(tree(&made.mo2()), before);
        assert!(is_read_only(&made.mo2().join("mods\\Papers\\readme.txt")), "as it was");
        assert!(mods(&made).is_empty() && !made.game.dir.join(DIR).exists());
        assert!(made.list().iter().all(|line| !line.starts_with("Roads")));
    }

    #[test]
    fn it_ends_with_the_mods_in_both() {
        let made = Made::new();
        let before = tree(&made.mo2());
        made.bring(true);
        let here = tree(&made.game.mods_dir());
        let ended = end(&made, How::Both);
        assert_eq!((&ended.left[..], ended.open), (&[][..], false));
        assert_eq!((tree(&made.mo2()), tree(&made.game.mods_dir())), (before, here));
        assert!(!mods(&made).iter().any(|name| is_shared(&made, name)));
        assert!(is_read_only(&made.mo2().join("mods\\Papers\\readme.txt")));
        assert!(is_read_only(&made.game.mods_dir().join("Papers\\readme.txt")));
        assert!(Moved::of(&made.game, &made.at).is_none());
    }

    #[test]
    fn it_ends_as_a_move() {
        let made = Made::new();
        let before = tree(&made.mo2().join("mods"));
        made.bring(true);
        let here = tree(&made.game.mods_dir());
        assert!(Moved::begin(&made.game, &trial(&made).setup(&made.game).expect("made"), &[], false).is_err());
        // (changed here: its original stays whole; deleted here: it doesn't come back; new there: nobody asked about it)
        let rain = made.game.mods_dir().join("Rain\\r6\\tweaks\\rain.yaml");
        fs::remove_file(&rain).expect("made");
        fs::write(&rain, "changed").expect("made");
        mover::remove_all(&made.game.mods_dir().join("Papers")).expect("made");
        crate::testing::files(&made.mo2(), &[("mods/New/new.archive", "new")]);
        let ended = end(&made, How::Only);
        assert_eq!((ended.left.len(), ended.open), (1, false), "{:?}", ended.left);
        assert_eq!(mods(&made), ["Overwrite (Mod Organizer 2)", "Rain", "Roads"]);
        let there = files::subfolders(&made.mo2().join("mods")).expect("made");
        assert_eq!(there, ["Looks_separator", "New", "Papers", "Rain"]);
        assert!(!is_shared(&made, "Rain") && !is_shared(&made, "Roads"));
        assert_eq!(fs::read(rain).expect("made"), b"changed");
        let roads =
            |tree: &Tree| -> Tree { tree.clone().into_iter().filter(|(path, _)| path.contains("Roads")).collect() };
        assert_eq!(roads(&tree(&made.game.mods_dir())), roads(&here));
        // (a move later brings what was deleted here)
        assert_eq!(made.import().mods, ["Papers"]);
        let back = made.back();
        assert_eq!(back.mods, ["Papers", "Roads"]);
        fs::remove_dir_all(made.mo2().join("mods\\New")).expect("made");
        assert_eq!(tree(&made.mo2().join("mods")), before);
    }

    #[test]
    fn it_can_be_stopped_between_two_mods_and_ended_in_another_way() {
        for how in [How::Both, How::Stop, How::Only] {
            let made = Made::new();
            made.bring(true);
            let (stop, count) = (AtomicBool::new(false), std::cell::Cell::new(0));
            let told = &mut |done, _| {
                count.set(done);
                stop.store(done == 1, Ordering::Relaxed);
            };
            let ended = trial(&made).keep_only(&made.game, &stop, told).expect("made");
            assert!(ended.open && trial(&made).is_trial() && count.get() == 1);
            // (the first is moved, the others are as they were)
            let there = files::subfolders(&made.mo2().join("mods")).expect("made");
            assert_eq!(there, ["Looks_separator", "Rain", "Roads"]);
            BUSY.with(|busy| busy.set(Some("it is open")));
            let told = &mut |_, _| {};
            let ended = trial(&made).keep_only(&made.game, &AtomicBool::new(false), told).expect("made");
            BUSY.with(|busy| busy.set(None));
            assert_eq!((ended.open, ended.because.as_deref()), (true, Some("it is open")));
            assert_eq!(files::subfolders(&made.mo2().join("mods")).expect("made").len(), 3);

            let ended = end(&made, how);
            assert!(!ended.open, "{:?}", ended.left);
            assert!(!mods(&made).iter().any(|name| is_shared(&made, name)));
            assert_eq!(made.back().mods.len(), if matches!(how, How::Only) { 3 } else { 1 });
            assert!(made.mo2().join("mods\\Papers\\readme.txt").is_file());
        }
    }

    #[test]
    fn one_that_was_renamed_there_shares_nothing_afterwards() {
        let made = Made::new();
        made.bring(true);
        let there = made.mo2().join("mods");
        fs::rename(there.join("Rain"), there.join("Rain 2")).expect("made");
        let hidden = there.join("Roads\\archive\\pc\\mod\\same.archive");
        fs::rename(&hidden, hidden.with_extension("archive.mohidden")).expect("made");
        let ended = end(&made, How::Only);
        assert_eq!((ended.left.len(), ended.open), (2, false), "{:?}", ended.left);
        assert!(!mods(&made).iter().any(|name| is_shared(&made, name)));
        assert!(there.join("Rain 2\\loose.archive").is_file());
    }

    #[test]
    fn mods_on_another_drive_by_now_are_kept_there_all_the_same() {
        let made = Made::new();
        made.bring(true);
        // (what a move to another drive makes of the links)
        for name in mods(&made) {
            part_whole(&made.game.mods_dir().join(name)).expect("made");
        }
        assert_eq!(trial(&made).shared(&made.game).expect("made"), 0);
        let ended = end(&made, How::Only);
        assert_eq!((&ended.left[..], ended.open), (&[][..], false));
        assert_eq!(files::subfolders(&made.mo2().join("mods")).expect("made"), ["Looks_separator"]);
    }

    #[test]
    fn what_was_copied_stays_here_once_it_is_gone_there() {
        let made = Made::new();
        made.bring(true);
        let made_file = made.mo2().join("overwrite\\r6\\cache\\made.txt");
        fs::remove_file(made_file).expect("made");
        let ended = end(&made, How::Stop);
        assert_eq!((ended.mods.len(), ended.left.len()), (3, 1), "{:?}", ended.left);
        assert_eq!(mods(&made), ["Overwrite (Mod Organizer 2)"]);
    }

    #[test]
    fn a_file_nobody_can_look_at_keeps_the_trial_open() {
        use std::os::windows::fs::OpenOptionsExt;
        let made = Made::new();
        made.bring(true);
        let file = made.game.mods_dir().join("Roads\\archive\\pc\\mod\\roads.archive");
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(file).expect("made");
        let (stop, told) = (AtomicBool::new(false), &mut |_, _| {});
        assert!(trial(&made).part(&made.game, &stop, told).is_err());
        assert!(trial(&made).is_trial());
        drop(held);
        assert!(!end(&made, How::Both).open);
    }

    #[test]
    fn what_was_changed_stays_with_files_of_its_own() {
        let made = Made::new();
        let before = tree(&made.mo2());
        made.bring(true);
        let at = made.game.mods_dir();
        fs::write(at.join("Roads\\new.archive"), "added").expect("made");
        fs::remove_file(at.join("Rain\\r6\\tweaks\\rain.yaml")).expect("made");
        let overwrite = at.join("Overwrite (Mod Organizer 2)");
        let (_, found) = mover::walk(&overwrite).expect("made");
        let file = found.keys().find(|path| path.ends_with("made.txt")).expect("made");
        fs::write(overwrite.join(file), "changed since").expect("made");
        let ended = end(&made, How::Stop);
        assert_eq!((&ended.mods[..], ended.left.len(), ended.open), (&["Papers".to_owned()][..], 3, false));
        assert_eq!(mods(&made).len(), 3);
        assert!(!mods(&made).iter().any(|name| is_shared(&made, name)));
        assert_eq!(tree(&made.mo2()), before);
        assert!(!made.game.dir.join(DIR).exists());
    }

    #[test]
    fn one_that_is_gone_there_stays_here() {
        let made = Made::new();
        made.bring(true);
        fs::remove_dir_all(made.mo2().join("mods\\Roads")).expect("made");
        fs::remove_file(made.mo2().join("mods\\Rain\\loose.archive")).expect("made");
        let ended = end(&made, How::Stop);
        assert_eq!(ended.left.len(), 2, "{:?}", ended.left);
        assert_eq!(mods(&made), ["Rain", "Roads"]);
    }

    #[test]
    fn without_links_the_mods_are_copied_and_leave_all_the_same() {
        let made = Made::new();
        let before = tree(&made.mo2());
        NO_LINKS.with(|no| no.set(true));
        let done = made.bring(true);
        NO_LINKS.with(|no| no.set(false));
        assert_eq!((done.mods.len(), &done.stay[..]), (4, &[][..]));
        assert_eq!((end(&made, How::Stop).mods.len(), mods(&made).len()), (4, 0));
        assert_eq!(tree(&made.mo2()), before);

        // (Overwrite is one of the four, and isn't named)
        NO_LINKS.with(|no| no.set(true));
        made.bring(true);
        NO_LINKS.with(|no| no.set(false));
        let ended = end(&made, How::Only);
        assert_eq!((ended.left.len(), ended.open), (3, false), "{:?}", ended.left);
        assert_eq!((mods(&made).len(), tree(&made.mo2())), (4, before));
    }

    #[test]
    fn cut_off_anywhere_it_goes_on_and_loses_nothing() {
        let cut_off = |at: usize, what: &dyn Fn()| {
            mover::cut_after(Some(at));
            let is_cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(what)).is_err();
            mover::cut_after(None);
            is_cut
        };
        let mut open = [true; 4];
        for at in 0.. {
            for (n, is_open) in open.iter_mut().enumerate().filter(|(_, is_open)| **is_open) {
                let made = Made::new();
                let before = tree(&made.mo2());
                let bring = || drop(made.bring(true));
                let how = [How::Stop, How::Stop, How::Both, How::Only][n];
                let ends = || drop(end(&made, how));
                let is_cut = if n == 0 {
                    cut_off(at, &bring)
                } else {
                    bring();
                    cut_off(at, &ends)
                };
                assert!(n == 3 || tree(&made.mo2()) == before, "{n}, cut {at}");
                if n == 0 && is_cut {
                    bring();
                }
                if Moved::of(&made.game, &made.at).is_some_and(|it| it.is_trial()) {
                    ends();
                }
                if n == 3 {
                    assert_eq!(made.back().mods.len(), 3, "{n}, cut {at}");
                    made.game.mod_names().expect("made").iter().for_each(|name| assert!(name.starts_with("Overwrite")));
                }
                assert_eq!(tree(&made.mo2()), before, "{n}, cut {at}, and ended");
                assert_eq!(mods(&made).len(), [0, 0, 4, 1][n], "{n}, cut {at}");
                assert!(!made.game.dir.join(DIR).exists(), "{n}, cut {at}");
                assert!(is_cut || at > 2, "{n}: it was cut off at {at} places only");
                *is_open = is_cut;
            }
            if open == [false; 4] {
                break;
            }
        }
    }
}
