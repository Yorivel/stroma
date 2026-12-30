//! Moves a folder to another drive so that a power cut, an ended process or a drive pulled out loses nothing (#132).
//!
//! 1. The move is written down ([`Note`]).
//! 2. The files are copied into a folder beside the target ([`Move::partial`]), each written out to the drive, read again
//!    past Windows' cache and compared with its original by checksum.
//! 3. What was changed meanwhile is copied again. The drive empties its own cache, once for all of them (a hard disk takes
//!    some 30 ms for it). Then the list of the checked files is written.
//! 4. The copy gets its real name: it has arrived. The caller does what belongs to it (records, for a game).
//! 5. The originals on the list are deleted, one by one, the note's `first` before the others. What isn't on the list, or was
//!    changed since, stays, and what a link leads to is never touched.
//! 6. The note goes.
//!
//! Where a move that was cut short stands is seen from what is there ([`Move::settle`]), not from a state somebody wrote:
//! while `first` is in its old place, all of the original is. One that was used there since isn't deleted at all.
//! On the same drive none of this is needed: a rename is one step.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::error::{io, Error, Result};
use crate::files::{self, literal, missing_ok, Document};

/// What a folder's name ends with while its copy isn't whole.
pub const PARTIAL: &str = ".moving";

/// A move as it is written down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Note {
    from: PathBuf,
    to: PathBuf,
    first: String,
    was: String,
    now: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    over: bool,
}

impl Document for Note {
    const HEADER: &'static str =
        "A folder Stroma is moving to another drive. If that is cut short, Stroma finishes it or \
takes it back from this at its next start: please leave it.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("from", "The folder it is moved out of."),
        ("to", "The folder it becomes."),
        ("first", "The file that is deleted first in the old folder: while it is there, nothing of it is gone."),
        ("was", "What Stroma knows it by in the old place, and in the new one."),
        ("over", "true: what was moved went elsewhere since, or was removed, and only a half copy is left to delete."),
    ];
}

/// A move of a folder. Nobody else works on it while this is there.
#[derive(Debug)]
pub struct Move {
    path: PathBuf,
    note: Note,
    _held: fs::File,
}

/// Where a move that was cut short stands ([`Move::settle`]).
#[derive(Debug, PartialEq, Eq)]
pub enum Stands {
    /// Nothing is moved: the old folder is whole ([`Move::take_back`]).
    Before,
    /// All of it is in the new place; the old folder is still to be deleted ([`Move::free`]).
    Arrived,
    /// One of the two drives isn't there now.
    Away,
    /// It is in both places, and the old folder was used since: which one counts is the user's to say.
    Both,
    /// The move is given up, or what it moved is gone. What is left of the old folder, if something is, is nobody's.
    Over(Option<PathBuf>),
}

/// A file that was copied and checked, or given a second name (its `sum` is empty then: it is the same file).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Checked {
    pub size: u64,
    pub time: i128,
    pub sum: String,
}

impl Checked {
    pub const fn is_linked(&self) -> bool {
        self.sum.is_empty()
    }
}

/// A file as it was found: its size and when it was written, by which a change is noticed.
pub(crate) type Stamp = (u64, i128);

/// The moves written down in the folder `notes`; one that can't be read is only logged, and stays.
fn written(notes: &Path) -> Vec<(PathBuf, Note)> {
    let entries = fs::read_dir(notes).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut paths: Vec<PathBuf> = entries.filter(|path| path.extension().is_some_and(|ext| ext == "toml")).collect();
    paths.sort();
    let read = |path: PathBuf| match Note::read(&path) {
        Ok(note) => note.map(|note| (path, note)),
        Err(e) => {
            log::warn!("a move that was cut short can't be settled: {e}");
            None
        }
    };
    paths.into_iter().filter_map(read).collect()
}

/// The moves in the folder `notes` that were cut short: those nobody works on, in this Stroma or another.
pub fn cut_short(notes: &Path) -> Vec<Move> {
    let held = |(path, note): (PathBuf, Note)| Some(Move { _held: hold(&path).ok()??, path, note });
    written(notes).into_iter().filter_map(held).collect()
}

/// What the caller knows as `id` is moved on or removed: a move of it that was cut short, from there or to there, isn't
/// finished any more. Only what it left behind is looked after.
pub fn give_up(notes: &Path, id: &str) {
    for mut it in cut_short(notes) {
        if it.note.now != id && it.note.was != id {
            continue;
        }
        it.note.over = true;
        if let Err(e) = it.note.write(&it.path) {
            log::warn!("a move that was cut short doesn't know that its folder went elsewhere: {e}");
        }
    }
}

/// Deletes the half copies that moves left which were cut short, where the old folder is whole (Stroma goes: nobody will
/// settle them).
pub fn drop_half_copies(notes: &Path) {
    for it in cut_short(notes) {
        let has = |path: &Path| fs::symlink_metadata(literal(path)).is_ok();
        if has(&it.partial()) && has(&it.note.from.join(&it.note.first)) {
            it.take_back().unwrap_or_else(|e| log::warn!("a half copy stays: {e}"));
        }
    }
}

/// The lock of the move whose note is at `path`, let go with the file; none: somebody has it.
fn hold(path: &Path) -> Result<Option<fs::File>> {
    let lock = path.with_extension("lock");
    let file = fs::File::create(&lock).map_err(io("write", &lock))?;
    Ok(file.try_lock().is_ok().then_some(file))
}

impl Move {
    /// Writes down in the folder `notes` that `from` becomes `to`. `first`: the file in it that makes it what it is, deleted
    /// first. `ids`: what the caller knows it by, before and after.
    ///
    /// # Errors
    ///
    /// `to` or a copy on its way there is there, or is the same place under another name; `from` is a link; `first` isn't
    /// there; or the note can't be written.
    pub fn begin(notes: &Path, from: &Path, to: &Path, first: &str, ids: (&str, &str)) -> Result<Self> {
        if fs::symlink_metadata(literal(to)).is_ok() {
            return Err(Error::exists("Folder", to.display().to_string()));
        }
        let refused = |why: &str| Error::refused("Folder", from.display().to_string(), why);
        let library = real(from.parent().unwrap_or(from))?;
        if !same_path(&real(from)?, &library.join(from.file_name().unwrap_or_default())) {
            return Err(refused("it is a link to another folder, which can't be moved: move that one yourself"));
        }
        if same_path(&library, &real(to.parent().unwrap_or(to))?) {
            return Err(refused("the two libraries are the same folder under two names"));
        }
        // (as the drive spells it: the list names it that way)
        let entries = fs::read_dir(literal(from)).map_err(io("read", from))?;
        let names = entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned());
        let first = names.into_iter().find(|name| files::same_name(name, first));
        let first = first.ok_or_else(|| refused("it isn't whole"))?;
        files::create_dirs([notes])?;
        let (was, now) = (ids.0.to_owned(), ids.1.to_owned());
        let note = Note { from: from.to_owned(), to: to.to_owned(), first, was, now, over: false };
        for n in 1..1000 {
            let path = notes.join(format!("{}-{n}.toml", crate::clock::today()));
            let Some(held) = hold(&path)?.filter(|_| !path.exists()) else { continue };
            let it = Self { path, note, _held: held };
            let partial = it.partial();
            if fs::symlink_metadata(literal(&partial)).is_ok() {
                // (an earlier move's, and maybe the only whole one)
                let why = format!(
                    "{} is there from an earlier move. Start Stroma again with both drives connected, which settles that one. \
                     If it is still there then, look at what is in it, and delete it yourself",
                    partial.display()
                );
                return Err(refused(&why));
            }
            missing_ok(fs::remove_file(it.list())).map_err(io("delete", &it.list()))?; // (an earlier one's)
            it.note.write(&it.path)?;
            return Ok(it);
        }
        Err(refused("too many moves aren't settled yet"))
    }

    /// The folder it becomes.
    pub fn to(&self) -> &Path {
        &self.note.to
    }

    /// The folder it was.
    pub fn from(&self) -> &Path {
        &self.note.from
    }

    /// What the caller knows it by, before and after.
    pub fn ids(&self) -> (&str, &str) {
        (&self.note.was, &self.note.now)
    }

    /// Where the copy is until it is whole.
    fn partial(&self) -> PathBuf {
        let mut name = self.note.to.clone().into_os_string();
        name.push(PARTIAL);
        name.into()
    }

    /// Where its folders are now: a drive may have another letter.
    pub fn relocate(&mut self, from: PathBuf, to: PathBuf) {
        (self.note.from, self.note.to) = (from, to);
    }

    fn list(&self) -> PathBuf {
        self.path.with_extension("files.txt")
    }

    /// Copies all of it, checks it and gives it its place. False: `stop` was set. Stopped or failed, the copy is deleted
    /// again and the old folder is as it was. `progress`: the bytes copied and checked, and of how many.
    pub fn bring(&self, stop: &AtomicBool, progress: &mut dyn FnMut(u64, u64)) -> Result<bool> {
        let brought = self.copy_all(stop, progress);
        if !matches!(brought, Ok(true)) {
            if let Err(e) = self.take_back() {
                log::warn!("a move that didn't happen left something behind: {e}");
            }
        }
        brought
    }

    fn copy_all(&self, stop: &AtomicBool, progress: &mut dyn FnMut(u64, u64)) -> Result<bool> {
        const ROUNDS: usize = 4;
        let (from, partial) = (&self.note.from, self.partial());
        let mut listed = BTreeMap::new();
        for round in 0..ROUNDS {
            let (dirs, found) = walk(from)?;
            let changed = |(path, stamp): &(&String, &Stamp)| {
                listed.get(*path).is_none_or(|known: &Checked| (known.size, known.time) != **stamp)
            };
            let to_copy: Vec<(String, Stamp)> = found.iter().filter(changed).map(|(p, s)| (p.clone(), *s)).collect();
            let gone: Vec<String> = listed.keys().filter(|path| !found.contains_key(*path)).cloned().collect();
            if round > 0 && to_copy.is_empty() && gone.is_empty() {
                break;
            }
            if round == ROUNDS - 1 {
                let why = "its files keep changing: close the programs that write to them, then try again";
                return Err(Error::refused("Folder", from.display().to_string(), why));
            }
            for path in gone {
                remove(&partial.join(&path))?;
                listed.remove(&path);
            }
            has_room(&partial, to_copy.iter().map(|(_, (size, _))| size).sum())?;
            files::create_dirs(std::iter::once(String::new()).chain(dirs).map(|dir| literal(&partial.join(dir))))?;
            if !copy_checked(from, &partial, &to_copy, &mut listed, stop, progress)? {
                return Ok(false);
            }
        }
        cut();
        let last = partial.join(&self.note.first);
        flush(&last).map_err(io("write", &last))?;
        self.write_list(&listed)?;
        cut();
        self.arrive()?;
        Ok(true)
    }

    /// The copy, checked and listed, gets its place.
    fn arrive(&self) -> Result<()> {
        let (partial, to) = (self.partial(), &self.note.to);
        if fs::symlink_metadata(literal(to)).is_ok() {
            return Err(Error::exists("Folder", to.display().to_string()));
        }
        files::rename(&partial, to).map_err(io("rename", &partial))?;
        cut();
        // (the new name on the drive before the first original goes. If not, the next start gives it again)
        if let Err(e) = flush(&to.join(&self.note.first)) {
            log::warn!("{} has arrived, but the drive wasn't asked to write everything out: {e}", to.display());
        }
        Ok(())
    }

    /// Finds out where a move that was cut short stands, and puts a copy that is whole in its place when the old folder isn't
    /// any more (it is read whole for that).
    ///
    /// # Errors
    ///
    /// The old folder isn't whole, and neither is the copy: both stay as they are, with the note.
    pub fn settle(&self) -> Result<Stands> {
        let Note { from, to, first, over, .. } = &self.note;
        let is_there = |path: &Path| missing_ok(fs::symlink_metadata(literal(path))).map_err(io("read", path));
        let has_library = |path: &Path| path.parent().is_some_and(Path::is_dir);
        if !has_library(to) || !has_library(from) {
            return Ok(Stands::Away);
        }
        let (has_partial, has_target) = (is_there(&self.partial())?.is_some(), is_there(to)?.is_some());
        let has_list = is_there(&self.list())?.is_some();
        let left = |first: bool| (!first && literal(from).exists()).then(|| from.clone());
        let has_first = is_there(&from.join(first))?.is_some();
        if *over {
            // (whoever gave it up had a whole one, and this isn't it)
            if has_partial {
                remove_all(&self.partial())?;
            }
            return Ok(Stands::Over(left(has_first)));
        }
        if !has_partial && has_target && has_list {
            return if has_first && !self.is_untouched()? { Ok(Stands::Both) } else { Ok(Stands::Arrived) };
        }
        if has_first {
            return Ok(Stands::Before);
        }
        if !has_partial {
            return Ok(Stands::Over(left(false)));
        }
        let broken = |why: &str| Err(Error::refused("Folder", from.display().to_string(), why));
        if has_target || !has_list {
            return broken(
                "a move of it was cut short, and it isn't clear what belongs to it now: nothing was touched",
            );
        }
        // (its rename came after the list, and the drive forgot it at a power cut)
        for (path, checked) in self.read_list()? {
            let copy = self.partial().join(path);
            if sum_of(&copy, true, &AtomicBool::new(false), &mut |_| {})?.as_ref() != Some(&checked.sum) {
                return broken("a move of it was cut short, and the copy isn't whole: nothing was touched");
            }
        }
        self.arrive()?;
        Ok(Stands::Arrived)
    }

    /// Whether the old folder has the files on the list as they were copied, and no others.
    fn is_untouched(&self) -> Result<bool> {
        let list = self.read_list()?;
        let (_, found) = walk(&self.note.from)?;
        let is_same = |(path, checked): &(String, Checked)| found.get(path) == Some(&(checked.size, checked.time));
        Ok(found.len() == list.len() && list.iter().all(is_same))
    }

    /// Deletes the copy and the note: the old folder stays. Refused once something of that one is gone.
    pub fn take_back(&self) -> Result<()> {
        let (first, partial) = (self.note.from.join(&self.note.first), self.partial());
        fs::symlink_metadata(literal(&first)).map_err(io("read", &first))?;
        // (not to be seen isn't gone: with its drive away the note has to stay, or nothing would clear the copy up later)
        if let Some(library) = partial.parent() {
            fs::metadata(literal(library)).map_err(io("read", library))?;
        }
        if missing_ok(fs::symlink_metadata(literal(&partial))).map_err(io("read", &partial))?.is_some() {
            remove_all(&partial)?;
        }
        self.close()
    }

    /// Deletes the note's `first` in the old folder, once it is in the new one: it isn't what it was any more.
    pub fn leave(&self) -> Result<()> {
        let Note { from, to, first, .. } = &self.note;
        let list = self.read_list()?;
        let known = list.iter().find(|(path, _)| path == first);
        let (_, checked) = known.ok_or_else(|| Error::not_found("file", first))?;
        let refused = |why: String| Error::refused("File", from.join(first).display().to_string(), why);
        old_goes(&from.join(first), &to.join(first), checked, false).map_err(refused)
    }

    /// Deletes the old folder, as far as its files are on the list and haven't changed since. `again`: after an
    /// interruption, when the new ones may have changed too: only while they are still the same. What stays, and why.
    ///
    /// # Errors
    ///
    /// One of the drives went away, or a folder can't be read: the rest is for the next start, by the note.
    pub fn free(&self, again: bool, progress: &mut dyn FnMut(u64, u64)) -> Result<Vec<(String, String)>> {
        let Note { from, to, .. } = &self.note;
        let list: Vec<_> = self.read_list()?.into_iter().map(|(path, checked)| (path.clone(), path, checked)).collect();
        delete_moved(from, to, &list, again, progress)
    }

    /// The move is over: its note goes.
    pub fn close(&self) -> Result<()> {
        // (the list last: a note without one means that nothing has arrived)
        for path in [&self.path, &self.list(), &self.path.with_extension("lock")] {
            missing_ok(fs::remove_file(path)).map_err(io("delete", path))?;
        }
        Ok(())
    }

    fn write_list(&self, listed: &BTreeMap<String, Checked>) -> Result<()> {
        let line =
            |path: &String| listed.get(path).map(|Checked { size, time, sum }| format!("{sum} {size} {time} {path}\n"));
        let others = listed.keys().filter(|path| **path != self.note.first);
        let lines: String = std::iter::once(&self.note.first).chain(others).filter_map(line).collect();
        let list = self.list();
        files::write_atomic(&list, lines.as_bytes())?;
        // (the originals are deleted by it: it has to be on the drive under its own name before)
        flush(&list).map_err(io("write", &list))
    }

    /// The checked files, in the order they are deleted in.
    fn read_list(&self) -> Result<Vec<(String, Checked)>> {
        let list = self.list();
        let text = fs::read_to_string(&list).map_err(io("read", &list))?;
        let read = |line: &str| {
            let mut parts = line.splitn(4, ' ');
            let sum = parts.next()?.to_owned();
            let (size, time) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
            Some((parts.next()?.to_owned(), Checked { size, time, sum }))
        };
        let broken = |line: &str| Error::Parse { path: list.clone(), message: format!("what is meant by {line}?") };
        text.lines().map(|line| read(line).ok_or_else(|| broken(line))).collect()
    }
}

/// Copies `files` of the folder `from` into `to` (its folders are there) and compares each copy, read from the drive, with its
/// original; small ones several at a time. What is right goes into `listed`. False: `stop` was set. The caller has the drive
/// empty its cache ([`flush`]) before it counts on them. `progress`: the bytes copied and checked, and of how many.
pub(crate) fn copy_checked(
    from: &Path,
    to: &Path,
    files: &[(String, Stamp)],
    listed: &mut BTreeMap<String, Checked>,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<bool> {
    const SMALL: u64 = 8 << 20;
    const TOGETHER: usize = 64;
    let copy = |(path, found): &(String, Stamp), told: &mut dyn FnMut(u64)| {
        copy_file_to(&from.join(path), &to.join(path), *found, stop, told)
    };
    let total = files.iter().map(|(_, (size, _))| size * 2).sum();
    let mut done = 0;
    let (small, large): (Vec<_>, Vec<_>) = files.iter().partition(|(_, (size, _))| *size < SMALL);
    for some in small.chunks(TOGETHER) {
        cut();
        for ((path, (size, _)), copied) in some.iter().zip(files::at_once(some, |file| copy(file, &mut |_| {}))) {
            let Some(checked) = copied? else { return Ok(false) };
            listed.insert(path.clone(), checked);
            done += size * 2;
        }
        progress(done, total);
    }
    for file in large {
        cut();
        let copied = copy(file, &mut |bytes| {
            done += bytes;
            progress(done.min(total), total);
        })?;
        let Some(checked) = copied else { return Ok(false) };
        listed.insert(file.0.clone(), checked);
    }
    Ok(true)
}

/// Copies the file `from` to `to`, checked; what is cut short lies beside it and is replaced the next time. `told`: the bytes
/// copied, and again as they are checked.
///
/// # Errors
///
/// [`Error::Stopped`] when `stop` was set.
pub(crate) fn copy_whole(from: &Path, to: &Path, stop: &AtomicBool, told: &mut dyn FnMut(u64)) -> Result<()> {
    let partial = partial(to);
    let found = stamp(&fs::metadata(literal(from)).map_err(io("read", from))?);
    let copied = copy_file_to(from, &partial, found, stop, told);
    if !matches!(copied, Ok(Some(_))) {
        remove(&partial)?;
        return copied.and(Err(Error::Stopped));
    }
    replace_with(&partial, to)
}

/// Makes the files at `paths`, which have other names elsewhere, files of their own. Not read again as in [`copy_whole`]:
/// nothing is deleted, the other ones stay. But the drive has them for good before the first gets its place. Step by step for all of them: a hard disk reads and writes many small files in the
/// order they lie in then, instead of going back and forth for each. What is cut short lies beside its file and is replaced the
/// next time.
///
/// # Errors
///
/// [`Error::Stopped`] when `stop` was set. Those that have their places by then keep them.
pub(crate) fn split(paths: &[&Path], stop: &AtomicBool) -> Result<()> {
    let copy = |path: &&Path| {
        let partial = partial(path);
        remove(&partial)?;
        let is_whole = crate::desktop::copy_file(path, &partial, stop, &mut |_| {})?;
        if is_whole {
            Ok(())
        } else {
            Err(Error::Stopped)
        }
    };
    let write = |path: &&Path| {
        let partial = partial(path);
        write_out(&partial).map_err(io("write", &partial))
    };
    let replace = |path: &&Path| replace_with(&partial(path), path);
    let all =
        |step: &(dyn Fn(&&Path) -> Result<()> + Sync)| files::at_once(paths, step).into_iter().collect::<Result<()>>();
    // (else a power cut could leave the new names, with zeros behind them)
    let keep = || {
        paths.first().map_or(Ok(()), |path| {
            let partial = partial(path);
            flush(&partial).map_err(io("write", &partial))
        })
    };
    let done: Result<()> = all(&copy).and_then(|()| all(&write)).and_then(|()| keep()).and_then(|()| all(&replace));
    if done.is_err() {
        for path in paths {
            remove(&partial(path))?;
        }
    }
    done
}

/// Gives the whole file `partial` its place `to`, also instead of a read-only one.
fn replace_with(partial: &Path, to: &Path) -> Result<()> {
    let (whole, place) = (literal(partial), literal(to));
    let is_read_only = fs::symlink_metadata(&place).is_ok_and(|meta| meta.permissions().readonly());
    #[cfg(windows)]
    let replace = if is_read_only { crate::desktop::replace_read_only } else { files::rename };
    #[cfg(not(windows))]
    let replace = files::rename;
    replace(&whole, &place).map_err(|e| {
        // (the file there is in use, say: no second one of its size stays beside it)
        let _ = remove(partial);
        io("replace", to)(e)
    })
}

/// What the file `to` is called until it is whole.
pub(crate) fn partial(to: &Path) -> PathBuf {
    let mut partial = to.as_os_str().to_owned();
    partial.push(PARTIAL);
    partial.into()
}

/// Copies a file and checks the copy; none: `stop` was set. One that is written to meanwhile passes with the stamp it had
/// before, by which it is found changed later.
fn copy_file_to(
    from: &Path,
    to: &Path,
    (size, time): Stamp,
    stop: &AtomicBool,
    told: &mut dyn FnMut(u64),
) -> Result<Option<Checked>> {
    remove(to)?;
    if !crate::desktop::copy_file(from, to, stop, told)? {
        return Ok(None);
    }
    write_out(to).map_err(io("write", to))?;
    let Some(copy) = sum_of(to, true, stop, told)? else { return Ok(None) };
    let Some(original) = sum_of(from, false, stop, &mut |_| {})? else { return Ok(None) };
    let now = stamp(&fs::metadata(literal(from)).map_err(io("read", from))?);
    if copy != original && now == (size, time) {
        let why =
            "the copy isn't the same as the original, though Windows reported no error: the drive or its cable may \
                   be faulty. Nothing was moved";
        return Err(Error::refused("File", from.display().to_string(), why));
    }
    Ok(Some(Checked { size, time, sum: original }))
}

/// Deletes the folder `from`, as far as its files are in `list` (their paths there, and in `to`) and haven't changed since.
/// `again`: after an interruption ([`Move::free`]). What stays, and why.
///
/// # Errors
///
/// One of the drives went away, or a folder can't be read.
pub(crate) fn delete_moved(
    from: &Path,
    to: &Path,
    list: &[(String, String, Checked)],
    again: bool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Vec<(String, String)>> {
    let (mut stays, total) = (Vec::new(), list.len() as u64);
    let mut is_own = own_folders(from, to)?;
    for (done, (path, new, checked)) in (0..).zip(list) {
        cut();
        progress(done, total);
        let gone = if is_own(path) {
            old_goes(&from.join(path), &to.join(new), checked, again)
        } else {
            Err("its folder is a link to another place now".to_owned())
        };
        if let Err(why) = gone {
            stays.push((path.clone(), why));
        }
    }
    // (a drive that went away has no files either: that isn't the same as deleted)
    for library in [from.parent(), to.parent()].into_iter().flatten() {
        fs::read_dir(library).map_err(io("read", library))?;
    }
    let (dirs, rest) = left_in(from)?;
    for dir in dirs.iter().rev().map(String::as_str).chain([""]) {
        let dir = from.join(dir);
        // (one that has something left stays, which is told by that; of one that can't go, those it is in aren't told)
        if let Err(e) = remove_dir(&dir) {
            let is_told = stays.iter().any(|(told, _): &(String, String)| Path::new(told).starts_with(&dir));
            if e.kind() != std::io::ErrorKind::DirectoryNotEmpty && !is_told {
                stays.push((dir.display().to_string(), e.to_string()));
            }
        }
    }
    let listed: BTreeSet<&String> = list.iter().map(|(path, ..)| path).collect();
    let new = rest.into_iter().filter(|path| !listed.contains(path));
    stays.extend(new.map(|path| (path, "it wasn't there when the rest was copied".to_owned())));
    progress(total, total);
    Ok(stays)
}

/// Deletes the file `old`, copied to `copy`, unless it was changed since. One that was given a second name instead of being
/// copied ([`Checked::linked`]) goes while that one is the same file. `again`: only while the copy is still the same.
/// Otherwise why not.
fn old_goes(old: &Path, copy: &Path, checked: &Checked, again: bool) -> std::result::Result<(), String> {
    let said = |e: Error| e.to_string();
    let Some(meta) = missing_ok(fs::symlink_metadata(literal(old))).map_err(io("read", old)).map_err(said)? else {
        return Ok(());
    };
    let id = crate::desktop::file_id(&literal(old));
    if checked.is_linked() {
        let is_same = !meta.is_symlink() && id.is_some() && id == crate::desktop::file_id(&literal(copy));
        return if is_same {
            remove(old).map_err(said)
        } else {
            Err("the one in the new place was changed since".to_owned())
        };
    }
    // (whatever the paths say: never the file itself)
    if !meta.is_symlink() && id.is_some() && id == crate::desktop::file_id(&literal(copy)) {
        return Err("it is the same file as the one in the new place".to_owned());
    }
    // (of a link only the link goes: what it leads to was copied, and may be gone already)
    if !meta.is_symlink() && stamp(&meta) != (checked.size, checked.time) {
        return Err("it was changed after it was copied".to_owned());
    }
    let is_whole = || {
        let sum = sum_of(copy, false, &AtomicBool::new(false), &mut |_| {});
        sum.is_ok_and(|sum| sum.as_ref() == Some(&checked.sum))
    };
    if !literal(copy).is_file() || (again && !is_whole()) {
        return Err("the one in the new place was changed or deleted since".to_owned());
    }
    remove(old).map_err(said)
}

/// Whether the folder of a path in `from` is really in there, and not reached through a link: that may lead to the only copy.
///
/// # Errors
///
/// `from` is a link itself, or can't be read.
fn own_folders(from: &Path, to: &Path) -> Result<impl FnMut(&str) -> bool> {
    let library = from.parent().unwrap_or(from);
    let top = real(library)?.join(from.file_name().unwrap_or_default());
    let is_there = missing_ok(fs::symlink_metadata(literal(from))).map_err(io("read", from))?.is_some();
    if is_there && (!same_path(&real(from)?, &top) || same_path(&top, &real(to)?)) {
        let why = "it is a link to another place now, so nothing in it was deleted";
        return Err(Error::refused("Folder", from.display().to_string(), why));
    }
    let (from, mut known) = (from.to_owned(), BTreeMap::new());
    Ok(move |path: &str| {
        let dir = path.rsplit_once('\\').map_or("", |(dir, _)| dir);
        let is_own = || match real(&from.join(dir)) {
            Ok(at) => same_path(&at, &top.join(dir)),
            Err(_) => !literal(&from.join(dir)).exists(), // (gone, with all that was in it)
        };
        *known.entry(dir.to_owned()).or_insert_with(is_own)
    })
}

/// The path without any links on the way; as it is, on a drive that can't say (some that are only made up by a program).
pub(crate) fn real(path: &Path) -> Result<PathBuf> {
    let real = fs::canonicalize(literal(path));
    real.or_else(|e| if literal(path).exists() { Ok(literal(path)) } else { Err(e) }).map_err(io("read", path))
}

/// Whether the two paths are written alike, whatever the case and the `\\` at their ends.
pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    // (part by part: one may end with a `\\`)
    let plain = |path: &Path| path.components().collect::<PathBuf>().display().to_string();
    files::same_name(&plain(a), &plain(b))
}

/// The folders (each after the one it is in) and what else is in `top`, by their paths in it. Links are named, not followed.
pub(crate) fn left_in(top: &Path) -> Result<(BTreeSet<String>, Vec<String>)> {
    let (mut dirs, mut rest, mut stack) = (BTreeSet::new(), Vec::new(), vec![String::new()]);
    while let Some(dir) = stack.pop() {
        let at = top.join(&dir);
        let Some(entries) = missing_ok(fs::read_dir(literal(&at))).map_err(io("read", &at))? else { continue };
        for entry in entries {
            let entry = entry.map_err(io("read", &at))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if dir.is_empty() { name } else { format!("{dir}\\{name}") };
            if entry.file_type().map_err(io("read", &at))?.is_dir() {
                dirs.insert(path.clone());
                stack.push(path);
            } else {
                rest.push(path);
            }
        }
    }
    rest.sort();
    Ok((dirs, rest))
}

/// Deletes the folder `top` and all in it, read-only files too. (Windows' own way takes those only on NTFS.)
pub(crate) fn remove_all(top: &Path) -> Result<()> {
    let (dirs, files) = left_in(top)?;
    for path in files {
        let path = top.join(path);
        // (a link to a folder goes like one)
        fs::remove_dir(literal(&path)).ok().map_or_else(|| remove(&path), Ok)?;
    }
    for dir in dirs.iter().rev().map(String::as_str).chain([""]) {
        let dir = top.join(dir);
        remove_dir(&dir).map_err(io("delete", &dir))?;
    }
    Ok(())
}

/// The folders (each after the one it is in) and files in `top`, by their paths in it. The lock of who works on it isn't one.
///
/// # Errors
///
/// Something can't be read, a folder is a link (what it leads to belongs elsewhere), or a name can't be written down.
pub(crate) fn walk(top: &Path) -> Result<(BTreeSet<String>, BTreeMap<String, Stamp>)> {
    let (mut dirs, mut found, mut stack) = (BTreeSet::new(), BTreeMap::new(), vec![String::new()]);
    while let Some(dir) = stack.pop() {
        let at = top.join(&dir);
        for entry in fs::read_dir(literal(&at)).map_err(io("read", &at))? {
            let entry = entry.map_err(io("read", &at))?;
            let refused = |why| Error::refused("Folder", at.join(entry.file_name()).display().to_string(), why);
            let name =
                entry.file_name().into_string().map_err(|_| refused("its name has letters that aren't valid"))?;
            if dir.is_empty() && files::same_name(&name, crate::games::lock::FILE) {
                continue;
            }
            let path = if dir.is_empty() { name } else { format!("{dir}\\{name}") };
            if entry.file_type().map_err(io("read", &at))?.is_dir() {
                dirs.insert(path.clone());
                stack.push(path);
                continue;
            }
            // (a file that is a link counts as what it leads to: that is what is copied)
            let meta = fs::metadata(entry.path()).map_err(io("read", &top.join(&path)))?;
            if meta.is_dir() {
                return Err(refused(
                    "it is a link to another folder, which can't be moved along: remove the link first",
                ));
            }
            found.insert(path, stamp(&meta));
        }
    }
    Ok((dirs, found))
}

pub(crate) fn stamp(meta: &fs::Metadata) -> Stamp {
    use std::time::UNIX_EPOCH;
    let nanos = |time: std::time::Duration| i128::try_from(time.as_nanos()).unwrap_or(i128::MAX);
    let time = meta.modified().map_or(0, |time| match time.duration_since(UNIX_EPOCH) {
        Ok(since) => nanos(since),
        Err(before) => -nanos(before.duration()),
    });
    (meta.len(), time)
}

/// Refuses when the drive of `at` has no room for `needs` bytes.
pub(crate) fn has_room(at: &Path, needs: u64) -> Result<()> {
    match crate::desktop::disk_space(at) {
        Some(space) if space.free < needs => {
            let (needs, free) = (needs.div_ceil(1 << 20), space.free >> 20);
            let drive = crate::user_data::placement::drive_of(at);
            Err(Error::refused("Drive", drive, format!("it takes {needs} MB, and the drive has {free} MB free")))
        }
        _ => Ok(()),
    }
}

/// Deletes the file at `path`, a read-only one too; one that isn't there is fine.
pub(crate) fn remove(path: &Path) -> Result<()> {
    let at = literal(path);
    let removed = fs::remove_file(&at).or_else(|e| {
        let can_be_written = fs::symlink_metadata(&at).is_ok_and(|meta| !meta.permissions().readonly());
        if e.kind() != std::io::ErrorKind::PermissionDenied || can_be_written {
            return Err(e);
        }
        set_read_only(&at, false)?;
        fs::remove_file(&at)
    });
    missing_ok(removed).map(drop).map_err(io("delete", path))
}

/// Deletes the empty folder at `path`, a read-only one too; one that isn't there is fine.
pub(crate) fn remove_dir(path: &Path) -> std::io::Result<()> {
    let at = literal(path);
    if fs::symlink_metadata(&at).is_ok_and(|meta| meta.permissions().readonly()) {
        set_read_only(&at, false)?;
    }
    missing_ok(files::when_free(|| fs::remove_dir(&at))).map(drop)
}

fn set_read_only(path: &Path, on: bool) -> std::io::Result<()> {
    let mut permissions = fs::symlink_metadata(path)?.permissions();
    permissions.set_readonly(on);
    fs::set_permissions(path, permissions)
}

/// Has the drive itself take what Windows still holds of the file, and empty its own cache, with what other files have in
/// there: after a power cut they would have the right size, and zeros.
pub(crate) fn flush(path: &Path) -> std::io::Result<()> {
    with_file(path, fs::File::sync_all)
}

/// Writes the file at `path`, out to the drive: it is safe there after the next [`flush`].
pub(crate) fn write_new(path: &Path, content: &[u8]) -> Result<()> {
    fs::write(literal(path), content).and_then(|()| write_out(path)).map_err(io("write", path))
}

/// Writes out to the drive what Windows still holds of the file. The drive may keep it in its own cache, until [`flush`] of
/// any file there.
fn write_out(path: &Path) -> std::io::Result<()> {
    with_file(path, crate::desktop::write_out)
}

/// `what` with the file at `path` open for writing, a read-only one too.
fn with_file(path: &Path, what: impl Fn(&fs::File) -> std::io::Result<()>) -> std::io::Result<()> {
    let path = literal(path);
    let is_read_only = fs::metadata(&path)?.permissions().readonly();
    if is_read_only {
        set_read_only(&path, false)?;
    }
    // (a virus scanner may look at it first, as it is new)
    what(&files::when_free(|| fs::OpenOptions::new().write(true).open(&path))?)?;
    if is_read_only {
        set_read_only(&path, true)?;
    }
    Ok(())
}

/// The checksum of the file at `path`; none: `stop` was set. `from_drive`: read from the drive, not from what Windows
/// remembers of it.
pub(crate) fn sum_of(
    path: &Path,
    from_drive: bool,
    stop: &AtomicBool,
    told: &mut dyn FnMut(u64),
) -> Result<Option<String>> {
    /// What a drive reads at once at most, which such a read has to be a multiple of, in memory too.
    const SECTOR: usize = 4096;
    const CHUNK: usize = 256 * SECTOR;
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    if from_drive {
        use std::os::windows::fs::OpenOptionsExt as _;
        options.custom_flags(windows::Win32::Storage::FileSystem::FILE_FLAG_NO_BUFFERING.0);
    }
    let mut file = files::when_free(|| options.open(literal(path))).map_err(io("read", path))?;
    let len = file.metadata().map_err(io("read", path))?.len();
    let size = usize::try_from(len).unwrap_or(CHUNK).clamp(1, CHUNK).next_multiple_of(SECTOR);
    let mut buffer = vec![0_u8; size + SECTOR];
    let start = buffer.as_ptr().align_offset(SECTOR).min(SECTOR);
    let buffer = &mut buffer[start..start + size];
    let mut sum = Sha256::new();
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let read = file.read(buffer).map_err(io("read", path))?;
        sum.update(&buffer[..read]);
        told(read as u64);
        // (after a part of a sector comes the end, and no such read could go on from there)
        if read < buffer.len() {
            return Ok(Some(files::hex(&sum.finalize())));
        }
    }
}

/// Where the tests cut a move off, as a power cut would: nothing after it runs.
pub(crate) fn cut() {
    #[cfg(test)]
    tests::CUT.with(|left| match left.get() {
        Some(0) => std::panic::panic_any("cut off"),
        more => left.set(more.map(|n| n - 1)),
    });
}

/// Cuts the next move off after `left` more steps ([`cut`]), or no more.
#[cfg(all(test, windows))]
pub(crate) fn cut_after(left: Option<usize>) {
    tests::CUT.with(|cut| cut.set(left));
}

#[cfg(all(test, windows))]
mod tests {
    use std::cell::Cell;

    use super::*;

    thread_local! {
        pub static CUT: Cell<Option<usize>> = const { Cell::new(None) };
    }

    struct Made {
        tmp: tempfile::TempDir,
        from: PathBuf,
        to: PathBuf,
        notes: PathBuf,
    }

    type Tree = BTreeMap<String, Vec<u8>>;

    fn tree(top: &Path) -> Tree {
        let (dirs, found) = walk(top).unwrap_or_default();
        let dirs = dirs.into_iter().map(|dir| (dir + "\\", Vec::new()));
        found
            .into_keys()
            .map(|path| (path.clone(), fs::read(literal(&top.join(path))).expect("made")))
            .chain(dirs)
            .collect()
    }

    fn made() -> Made {
        let tmp = tempfile::tempdir().expect("made");
        let (from, to, notes) = (tmp.path().join("Old\\Game"), tmp.path().join("New\\Game"), tmp.path().join("Moves"));
        let long = format!("Mods\\{}\\{}\\long.txt", "a".repeat(120), "b".repeat(120));
        let big = vec![7_u8; 9 << 20];
        let odd: Vec<u8> = (0..=255).cycle().take(4097).collect();
        for (path, content) in [
            ("game.toml", &b"game"[..]),
            ("Mods\\A\\Größe 雨.txt", b"a"),
            ("Mods\\A\\empty.txt", b""),
            ("Mods\\A\\sector.bin", &odd[..4096]),
            ("Mods\\A\\more.bin", &odd),
            ("Mods\\B\\big.pak", &big),
            ("Mods\\B\\nul", b"a device's name"),
            (&long, b"long"),
        ] {
            let path = literal(&from.join(path));
            fs::create_dir_all(path.parent().expect("made")).expect("made");
            fs::write(path, content).expect("made");
        }
        fs::create_dir_all(from.join("Mods\\Empty")).expect("made");
        fs::create_dir_all(to.parent().expect("made")).expect("made");
        set_read_only(&from.join("Mods\\Empty"), true).expect("made");
        set_read_only(&from.join("Mods\\A"), true).expect("made");
        set_read_only(&from.join("Mods\\A\\more.bin"), true).expect("made");
        Made { tmp, from, to, notes }
    }

    impl Made {
        fn begin(&self) -> Move {
            Move::begin(&self.notes, &self.from, &self.to, "Game.toml", ("old", "new")).expect("made")
        }
        fn is_clean(&self) -> bool {
            let is_empty = |dir: &Path| fs::read_dir(dir).map_or(true, |mut entries| entries.next().is_none());
            is_empty(&self.notes) && is_empty(self.from.parent().expect("made"))
        }
    }

    fn bring(it: &Move) -> Result<bool> {
        it.bring(&AtomicBool::new(false), &mut |_, _| {})
    }

    #[test]
    fn a_folder_moves_with_all_it_has() {
        let made = made();
        let before = tree(&made.from);
        let time = fs::metadata(made.from.join("Mods\\A\\more.bin")).unwrap().modified().unwrap();
        let it = made.begin();
        let mut told = Vec::new();
        assert!(it.bring(&AtomicBool::new(false), &mut |done, of| told.push((done, of))).unwrap());
        assert!(told.is_sorted() && told.last().is_some_and(|(done, of)| done == of), "{told:?}");
        assert_eq!(it.free(false, &mut |_, _| {}).unwrap(), []);
        it.close().unwrap();
        assert!(made.is_clean());
        assert_eq!(tree(&made.to), before);
        let meta = fs::metadata(made.to.join("Mods\\A\\more.bin")).unwrap();
        assert!(meta.permissions().readonly() && meta.modified().unwrap() == time);
    }

    #[test]
    fn a_copy_on_a_drive_that_is_away_is_cleared_up_once_it_is_back() {
        let made = made();
        let before = tree(&made.from);
        let it = made.begin();
        let (library, away) = (made.to.parent().unwrap(), made.tmp.path().join("Away"));
        fs::create_dir_all(it.partial().join("Mods")).unwrap();
        fs::rename(library, &away).unwrap();
        assert!(it.take_back().is_err());
        assert_eq!(it.settle().unwrap(), Stands::Away);
        fs::rename(&away, library).unwrap();
        assert_eq!(it.settle().unwrap(), Stands::Before);
        it.take_back().unwrap();
        assert!(!it.partial().exists() && fs::read_dir(&made.notes).unwrap().next().is_none());
        assert_eq!(tree(&made.from), before);
    }

    #[test]
    fn cut_off_at_any_step_nothing_is_lost() {
        let mut cuts = 0;
        for at in 0.. {
            let made = made();
            let before = tree(&made.from);
            let it = made.begin();
            CUT.with(|left| left.set(Some(at)));
            let whole = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                bring(&it).unwrap();
                it.free(false, &mut |_, _| {}).unwrap();
            }));
            CUT.with(|left| left.set(None));
            if whole.is_ok() {
                break;
            }
            cuts += 1;
            assert!(cut_short(&made.notes).is_empty(), "somebody works on it");
            drop(it);
            // (as the next start does it)
            let [it] = &cut_short(&made.notes)[..] else { panic!("one move is written down") };
            match it.settle().unwrap() {
                Stands::Before => {
                    it.take_back().unwrap();
                    assert_eq!(tree(&made.from), before, "cut {at}");
                    assert!(tree(made.to.parent().unwrap()).is_empty(), "cut {at}");
                }
                Stands::Arrived => {
                    assert_eq!(it.free(true, &mut |_, _| {}).unwrap(), [], "cut {at}");
                    it.close().unwrap();
                    assert!(made.is_clean(), "cut {at}");
                    assert_eq!(tree(&made.to), before, "cut {at}");
                }
                other => panic!("{other:?} at cut {at}"),
            }
        }
        assert!(cuts > 10, "{cuts}");
    }

    #[test]
    fn a_rename_the_drive_forgot_is_made_again() {
        let made = made();
        let before = tree(&made.from);
        let it = made.begin();
        bring(&it).unwrap();
        remove(&made.from.join("Game.toml")).unwrap();
        fs::rename(&made.to, it.partial()).unwrap();
        assert!(it.take_back().is_err(), "the only whole one stays");
        assert_eq!(it.settle().unwrap(), Stands::Arrived);
        assert_eq!(tree(&made.to), before);
        // (and one whose files are zeros after all isn't taken for it)
        fs::rename(&made.to, it.partial()).unwrap();
        fs::write(it.partial().join("Mods\\A\\sector.bin"), [0; 4096]).unwrap();
        assert!(it.settle().is_err());
        assert!(it.partial().exists() && made.from.join("Mods\\A\\sector.bin").exists() && it.path.exists());
    }

    #[test]
    fn stopped_or_refused_the_old_one_is_as_it_was() {
        let made = made();
        let before = tree(&made.from);
        assert!(!made.begin().bring(&AtomicBool::new(true), &mut |_, _| {}).unwrap());
        let (at, elsewhere) = (made.from.join("Mods\\Link"), made.tmp.path().join("Elsewhere"));
        fs::create_dir_all(&elsewhere).unwrap();
        link(&at, &elsewhere);
        let refused = bring(&made.begin()).unwrap_err().to_string();
        assert!(refused.contains("link to another folder"), "{refused}");
        fs::remove_dir(&at).unwrap();
        assert_eq!(tree(&made.from), before);
        assert!(tree(made.to.parent().unwrap()).is_empty() && written(&made.notes).is_empty());
        fs::create_dir_all(&made.to).unwrap();
        assert!(Move::begin(&made.notes, &made.from, &made.to, "Game.toml", ("", "")).is_err(), "never into another's");
    }

    #[test]
    fn what_changes_meanwhile_is_copied_again_and_what_comes_later_stays() {
        let made = made();
        let it = made.begin();
        let (changed, mut was_changed) = (made.from.join("Mods\\A\\empty.txt"), false);
        let on_the_way = &mut |_, _| {
            if !std::mem::replace(&mut was_changed, true) {
                fs::write(&changed, "not empty any more").unwrap();
                fs::write(made.from.join("new.txt"), "new").unwrap();
                fs::remove_file(literal(&made.from.join("Mods\\B\\nul"))).unwrap();
            }
        };
        assert!(it.bring(&AtomicBool::new(false), on_the_way).unwrap());
        assert_eq!(tree(&made.to), tree(&made.from));
        fs::write(&changed, "changed too late").unwrap();
        fs::write(made.from.join("Mods\\late.txt"), "late").unwrap();
        fs::write(made.to.join("new.txt"), "edited in the new place").unwrap();
        let stays: Vec<String> = it.free(true, &mut |_, _| {}).unwrap().into_iter().map(|(path, _)| path).collect();
        assert_eq!(stays, ["Mods\\A\\empty.txt", "new.txt", "Mods\\late.txt"]);
        let left: Vec<String> = tree(&made.from).into_keys().filter(|path| !path.ends_with('\\')).collect();
        assert_eq!(left, ["Mods\\A\\empty.txt", "Mods\\late.txt", "new.txt"]);
    }

    #[test]
    fn a_drive_that_isnt_there_is_waited_for() {
        let made = made();
        let it = made.begin();
        bring(&it).unwrap();
        let (new, away) = (made.to.parent().unwrap(), made.tmp.path().join("Away"));
        fs::rename(new, &away).unwrap();
        assert_eq!(it.settle().unwrap(), Stands::Away);
        fs::rename(&away, new).unwrap();
        assert_eq!(it.settle().unwrap(), Stands::Arrived);
        // (pulled out while the old files go: the rest is for the next start)
        fs::rename(made.from.parent().unwrap(), &away).unwrap();
        assert!(it.free(true, &mut |_, _| {}).is_err() && it.path.exists());
    }

    #[test]
    fn an_old_folder_that_was_used_since_stays() {
        let made = made();
        let it = made.begin();
        bring(&it).unwrap();
        assert_eq!(it.settle().unwrap(), Stands::Arrived);
        fs::write(made.from.join("Game.toml"), "played on").unwrap();
        assert_eq!(it.settle().unwrap(), Stands::Both);
        assert!(it.leave().is_err());
        assert_eq!(fs::read_to_string(made.from.join("Game.toml")).unwrap(), "played on");
    }

    fn link(at: &Path, to: &Path) {
        let made =
            std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(at).arg(to).output().expect("cmd");
        assert!(made.status.success());
    }

    #[test]
    fn an_old_folder_that_is_a_link_to_the_new_one_loses_nothing() {
        let made = made();
        let it = made.begin();
        bring(&it).unwrap();
        let before = tree(&made.to);
        fs::rename(made.from.join("Mods"), made.tmp.path().join("Aside")).unwrap();
        link(&made.from.join("Mods"), &made.to.join("Mods"));
        let stays = it.free(true, &mut |_, _| {}).unwrap();
        assert!(stays.iter().all(|(path, _)| path.starts_with("Mods")) && stays.len() == 8, "{stays:?}");
        assert_eq!(tree(&made.to), before);
        fs::remove_dir(made.from.join("Mods")).unwrap();
        fs::remove_dir_all(&made.from).ok();
        link(&made.from, &made.to);
        assert!(it.free(true, &mut |_, _| {}).is_err());
        assert_eq!(tree(&made.to), before);
        let same = Move::begin(&made.notes, &made.to, &made.to.with_file_name("B"), "Game.toml", ("", ""));
        assert!(same.unwrap_err().to_string().contains("same folder"));
        let third = made.tmp.path().join("Third");
        let linked = Move::begin(&made.notes, &made.from, &third, "Game.toml", ("", ""));
        assert!(linked.unwrap_err().to_string().contains("is a link"));
    }

    #[test]
    fn a_move_that_is_given_up_only_tidies_up() {
        let made = made();
        // (half a copy, and the old one moved on)
        let it = made.begin();
        files::copy_dir(&made.notes, &it.partial()).unwrap();
        drop(it);
        give_up(&made.notes, "another");
        assert_eq!(cut_short(&made.notes)[0].settle().unwrap(), Stands::Before);
        give_up(&made.notes, "old");
        fs::rename(&made.from, made.tmp.path().join("Third")).unwrap();
        let it = cut_short(&made.notes).remove(0);
        assert_eq!(it.settle().unwrap(), Stands::Over(None));
        assert!(!it.partial().exists());
        it.close().unwrap();
        fs::rename(made.tmp.path().join("Third"), &made.from).unwrap();
        // (arrived, and the new one moved on: the rest of the old one can't be compared any more)
        let it = made.begin();
        bring(&it).unwrap();
        it.leave().unwrap();
        drop(it);
        give_up(&made.notes, "new");
        fs::rename(&made.to, made.tmp.path().join("Third")).unwrap();
        assert_eq!(cut_short(&made.notes)[0].settle().unwrap(), Stands::Over(Some(made.from.clone())));
        assert!(made.from.join("Mods").exists());
    }

    #[test]
    fn half_copies_go_with_stroma_and_whole_ones_stay() {
        let made = made();
        let it = made.begin();
        files::copy_dir(&made.notes, &it.partial()).unwrap();
        let partial = it.partial();
        assert!(Move::begin(&made.notes, &made.from, &made.to, "Game.toml", ("", "")).is_err(), "never over another's");
        drop(it);
        drop_half_copies(&made.notes);
        assert!(!partial.exists() && written(&made.notes).is_empty());
        let it = made.begin();
        bring(&it).unwrap();
        remove(&made.from.join("Game.toml")).unwrap();
        fs::rename(&made.to, &partial).unwrap();
        drop(it);
        drop_half_copies(&made.notes);
        assert!(partial.exists());
    }

    #[test]
    fn a_file_somebody_looks_at_is_waited_for() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let made = made();
        let path = made.from.join("Game.toml");
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
        std::thread::scope(|scope| {
            scope.spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(300));
                drop(held);
            });
            write_out(&path).unwrap();
        });
    }
}
