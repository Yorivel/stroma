//! Try Out (#132): the import's Move without its end. The mods are in Stroma and in Mod Organizer 2, and each file is one under
//! two names, so the second setup takes almost no room. It is meant for a while only: what writes into a file in place changes
//! it in both.
//!
//! It ends in one of three ways: the originals are deleted ([`Moved::settle`], a Move from then on), Stroma gets files of its
//! own ([`Moved::part`]), or the mods leave Stroma again ([`Moved::take_out`]). Whether a file is still shared is asked of
//! Windows, not of the lists: the other manager's mods may have been renamed since.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use super::{
    by_origin, is_as, is_over, is_same, linked, mod_from, stamp_of, title, FileList, Moved, State, DIR, HELD, LIST,
};
use crate::error::{io, Error, Result};
use crate::files::{self, literal, name_key, FolderName};
use crate::library::GameSetup;
use crate::mover::{self, Checked};
use crate::other_managers::Setup;

/// Beside a mod's list: the mod got its place here while its original stayed. One that isn't here any more was deleted here.
pub(super) const TRIED: &str = "Tried.txt";
/// A mod that could only be copied: its files as they were then ([`FileList`]).
pub(super) const COPIED: &str = "Copied.txt";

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
    let is_shared = files::at_once(&found, |(path, _)| crate::desktop::names_of_file(&literal(path)) > Some(1));
    Ok(found.into_iter().zip(is_shared).filter_map(|(file, is_shared)| is_shared.then_some(file)).collect())
}

/// Makes the files of the mod at `at` its own. False: `stop` was set.
fn part_mod(at: &Path, stop: &AtomicBool, told: &mut dyn FnMut(u64)) -> Result<bool> {
    let shared = shared_in(at)?;
    mover::has_room(at, shared.iter().map(|(_, size)| size).sum())?;
    for (path, size) in shared {
        mover::cut();
        match mover::copy_whole(&path, &path, stop) {
            Err(Error::Stopped) => return Ok(false),
            done => done?,
        }
        told(size);
    }
    Ok(true)
}

impl FileList {
    /// Why the mod at `at` isn't all in the other manager's folder any more; None: it is, so nothing is lost with it here.
    fn is_only_here(&self, at: &Path, is_copied: bool) -> Result<Option<String>> {
        let (_, found) = mover::walk(at)?;
        let is_own = self.is_own(at);
        let known: HashMap<String, &(String, String, Checked)> =
            self.files.iter().map(|file| (name_key(&file.1), file)).collect();
        let here: Vec<_> = found.iter().filter(|(path, _)| !is_own(path)).collect();
        if !self.from.is_dir() {
            return Ok(Some("Mod Organizer 2 doesn't have it any more".into()));
        }
        for (path, stamp) in &here {
            let Some((old, _, was)) = known.get(&name_key(path)) else {
                return Ok(Some(format!("you added {path} to it")));
            };
            if is_copied {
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

    /// Whether what is there of the mod is still the same files as in the mod at `at`.
    fn is_shared(&self, at: &Path) -> bool {
        let id = |path: &Path| crate::desktop::file_id(&literal(path));
        files::at_once(&self.files, |(old, new, _)| {
            let there = self.from.join(old);
            matches!(stamp_of(&there), Ok(None)) || id(&there).is_some() && id(&there) == id(&at.join(new))
        })
        .into_iter()
        .all(|is_one| is_one)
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

    /// The mod whose list is at `from`'s place is in, and its original stays.
    pub(super) fn tried(&self, from: &Path) -> Result<()> {
        let at = self.place(from).join(TRIED);
        mover::write_new(&at, b"This mod is in Stroma and in Mod Organizer 2, and its files are the same ones.\r\n")
    }

    /// The mod that was at `from` is copied to `at`: how its files are now, to know later whether they were changed.
    pub fn copied(&self, from: &Path, at: &Path) -> Result<()> {
        let nothing = FileList::default();
        let is_own = nothing.is_own(at);
        let files = mover::walk(at)?.1.into_iter().filter(|(path, _)| !is_own(path));
        let files = files.map(|(path, stamp)| (path.clone(), path, linked(stamp))).collect();
        let list = FileList { from: from.to_owned(), files, ..FileList::default() };
        let dir = self.place(from);
        files::create_dirs([literal(&dir)])?;
        list.write(&dir.join(COPIED))
    }

    /// The trial's import is whole: importing again makes its profiles anew.
    pub fn is_in(&mut self, game: &GameSetup) -> Result<()> {
        let here = by_origin(game)?;
        // (one that was cut short right after it got its place)
        for (from, dir) in self.lists()?.mods {
            if mod_from(&here, &from).is_some() && !dir.join(TRIED).exists() {
                self.tried(&from)?;
            }
        }
        self.note.made.clear();
        self.save()
    }

    /// Whether the mod that was at `from` came in to be tried out, and was deleted here since.
    pub fn was_deleted(&self, from: &Path) -> bool {
        self.place(from).join(TRIED).exists()
    }

    /// Drops what says how a trial went, of the mods that aren't here (`here`) and of those that were copied.
    pub(super) fn forget_trial(&self, here: &HashMap<String, FolderName>) -> Result<()> {
        for (from, dir) in self.lists()?.mods {
            if dir.join(TRIED).exists() && mod_from(here, &from).is_none() {
                fs::remove_dir_all(literal(&dir)).map_err(io("delete", &dir))?;
            }
        }
        for dir in self.mod_dirs()?.into_iter().filter(|dir| dir.join(COPIED).exists() && !dir.join(LIST).exists()) {
            fs::remove_dir_all(literal(&dir)).map_err(io("delete", &dir))?;
        }
        Ok(())
    }

    /// What files of Stroma's own would take, in bytes: that much is shared, as far as the lists know.
    pub fn shared(&self, game: &GameSetup) -> u64 {
        let count = || -> Result<u64> {
            let (here, mut all) = (by_origin(game)?, 0);
            for (from, dir) in self.lists()?.mods {
                if mod_from(&here, &from).is_some() {
                    all += FileList::read(&dir.join(LIST))?.files.iter().map(|(.., file)| file.size).sum::<u64>();
                }
            }
            Ok(all)
        };
        count().unwrap_or_else(|e| {
            log::warn!("what is shared with {} isn't known: {e}", self.note.setup);
            0
        })
    }

    /// Ends the trial with the mods in both: Stroma gets files of its own. Going on with one that was stopped is fine.
    pub fn part(self, game: &GameSetup, stop: &AtomicBool, told: &mut dyn FnMut(u64, u64)) -> Result<Ended> {
        self.recover(game)?;
        let (mut done, mut bytes, total) = (Ended::default(), 0, self.shared(game));
        // (all that came from elsewhere, not only what the lists name: one that can't be read shares its files too)
        for name in by_origin(game)?.into_values() {
            let parted = part_mod(&game.mods_dir().join(&name), stop, &mut |size| {
                bytes += size;
                told(bytes.min(total), total);
            });
            match parted {
                Ok(true) => {}
                Ok(false) => return Ok(Ended { open: true, ..done }),
                Err(e) => done.left.push((name.to_string(), e.to_string())),
            }
        }
        done.open = !done.left.is_empty();
        if !done.open {
            self.end(game)?;
        }
        Ok(done)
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
        // (a list that can't be read names no mod: nothing may stay shared all the same)
        if !done.open {
            for name in by_origin(game)?.into_values() {
                part_mod(&game.mods_dir().join(&name), &AtomicBool::new(false), &mut |_| {})?;
            }
            self.end(game)?;
        }
        told(total, total);
        Ok(done)
    }

    fn end(self, game: &GameSetup) -> Result<()> {
        fs::remove_dir_all(literal(&self.dir)).map_err(io("delete", &self.dir))?;
        // (only when it was the last one)
        let _ = fs::remove_dir(game.dir.join(DIR));
        Ok(())
    }
}

/// The mod at `at` came in to be tried out, and was changed here since: its original isn't deleted then. Why.
pub(super) fn keeps_original(list: &FileList, dir: &Path, at: &Path) -> Result<Option<String>> {
    if !dir.join(TRIED).exists() || list.is_shared(at) {
        return Ok(None);
    }
    part_mod(at, &AtomicBool::new(false), &mut |_| {})?;
    is_over(dir)?;
    let from = list.from.display();
    Ok(Some(format!("it isn't the same in both any more, so the one in {from} wasn't deleted")))
}

/// Takes the mod `name`, whose list is in `dir`, out of the game. Why it stays, if it does.
fn leave(game: &GameSetup, name: &FolderName, dir: &Path, list: &FileList, is_copied: bool) -> Result<Option<String>> {
    if let Some(why) = list.is_only_here(&game.mods_dir().join(name), is_copied)? {
        return Ok(Some(why));
    }
    // (it is looked at once more where nobody else changes it)
    let is_whole = |held: &Path| Ok(list.is_only_here(held, is_copied)?.is_none());
    let is_out = game.take_away(name, &dir.join(HELD).join(name), &is_whole)?;
    Ok((!is_out).then(|| "something was just changed in it".into()))
}

#[cfg(all(test, windows))]
mod tests {
    use super::super::super::Came;
    use super::super::tests::{tree, Made, NO_LINKS};
    use super::*;
    use crate::other_managers::moving::Back;

    fn trial(made: &Made) -> Moved {
        Moved::of(&made.game, &made.at).expect("made")
    }

    fn end(made: &Made, keeps: bool) -> Ended {
        let (moved, stop) = (trial(made), AtomicBool::new(false));
        let told = &mut |done, total| assert!(done <= total);
        if keeps { moved.part(&made.game, &stop, told) } else { moved.take_out(&made.game, &stop, told) }.expect("made")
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
        assert_eq!(trial(&made).shared(&made.game), 38);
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
        let ended = end(&made, false);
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
        let ended = end(&made, true);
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
        let profiles = made.game.profile_names().expect("made").len();
        // (changed here: its original stays whole; deleted here: it doesn't come back)
        let rain = made.game.mods_dir().join("Rain\\r6\\tweaks\\rain.yaml");
        fs::remove_file(&rain).expect("made");
        fs::write(&rain, "changed").expect("made");
        mover::remove_all(&made.game.mods_dir().join("Papers")).expect("made");
        let done = made.import();
        assert_eq!((done.came, done.mods.len()), (Came::Moved, 0));
        assert_eq!(done.stay.len(), 1, "{:?}", done.stay);
        assert_eq!(mods(&made), ["Overwrite (Mod Organizer 2)", "Rain", "Roads"]);
        assert_eq!(files::subfolders(&made.mo2().join("mods")).expect("made"), ["Looks_separator", "Papers", "Rain"]);
        let there = tree(&made.mo2().join("mods"));
        assert!(there.iter().all(|(path, content)| before.get(path) == Some(content)));
        assert!(!is_shared(&made, "Rain") && !is_shared(&made, "Roads"));
        assert_eq!(fs::read(rain).expect("made"), b"changed");
        assert_eq!(made.game.profile_names().expect("made").len(), profiles + 1, "asked for again");
        assert_eq!(made.back().mods, ["Roads"]);
        assert_eq!(tree(&made.mo2().join("mods")), before);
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
        let ended = end(&made, false);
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
        let ended = end(&made, false);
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
        assert_eq!((end(&made, false).mods.len(), mods(&made).len()), (4, 0));
        assert_eq!(tree(&made.mo2()), before);
    }

    #[test]
    fn cut_off_anywhere_it_goes_on_and_loses_nothing() {
        let cut_off = |at: usize, what: &dyn Fn()| {
            mover::cut_after(Some(at));
            let is_cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(what)).is_err();
            mover::cut_after(None);
            is_cut
        };
        let mut open = [true; 3];
        for at in 0.. {
            for (n, is_open) in open.iter_mut().enumerate().filter(|(_, is_open)| **is_open) {
                let made = Made::new();
                let before = tree(&made.mo2());
                let bring = || drop(made.bring(true));
                let ends = || drop(end(&made, n == 2));
                let is_cut = if n == 0 {
                    cut_off(at, &bring)
                } else {
                    bring();
                    cut_off(at, &ends)
                };
                assert_eq!(tree(&made.mo2()), before, "{n}, cut {at}");
                if n == 0 && is_cut {
                    bring();
                }
                if Moved::of(&made.game, &made.at).is_some() {
                    ends();
                }
                assert_eq!(tree(&made.mo2()), before, "{n}, cut {at}, and ended");
                assert_eq!(mods(&made).len(), if n == 2 { 4 } else { 0 }, "{n}, cut {at}");
                assert!(!made.game.dir.join(DIR).exists(), "{n}, cut {at}");
                assert!(is_cut || at > 2, "{n}: it was cut off at {at} places only");
                *is_open = is_cut;
            }
            if open == [false; 3] {
                break;
            }
        }
    }
}
