//! What the game makes goes to `Game Output\` (docs/VFS.md milestone 5, first part): a file or folder it creates, and
//! a file it replaces whole (created over, superseded, overwritten: its old content is thrown away, so nothing needs
//! copying), are made in `Game Output\` at the same path; nothing is written into the game's folder or a mod's.
//!
//! What this session made is remembered here ([`find`]) and comes before the index in every lookup (VFS.md: the
//! deleted list, then `Game Output\`, then the index, then the game). What earlier sessions made is read from
//! `Game Output\` itself as the DLL starts ([`preload`]), not taken from the index: a game started outside Stroma (its
//! folder DLL) runs on an index compiled before the last session, which doesn't know what that session wrote.
//!
//! The session's deleted list is here too ([`delete`], [`gone`]): a path the game deleted that a mod or the game has is
//! hidden, never removed; making it again takes it off the list.
//!
//! The other programs of the session (a tool's helpers) do the same in processes of their own: what each does is passed
//! on ([`journal`]), and what the others did is taken in before every lookup.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};

use stroma_vfs::name;

use crate::journal::{Change, Held, Journal};

/// The journal's size, in bytes: some 40,000 changes, then it starts again.
const JOURNAL: u32 = 8 * 1024 * 1024;

/// A path this session made in `Game Output\`.
#[derive(Debug, Clone)]
pub(crate) struct Made {
    /// The path in the game's folder, as first spelt.
    pub path: String,
    pub dir: bool,
}

/// How a path is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gone {
    /// It was deleted.
    Name,
    /// A folder above it was.
    Path,
}

/// What this program knows of the session's changes, by key ([`name::key`]), so a folder's entries are a range.
#[derive(Default)]
struct Known {
    made: BTreeMap<Vec<u16>, Made>,
    deleted: BTreeSet<Vec<u16>>,
}

/// `path`'s key, and what the keys of all under it start with.
fn key_and_prefix(path: &str) -> (Vec<u16>, Vec<u16>) {
    let key = name::key(path);
    let mut prefix = key.clone();
    if !prefix.is_empty() {
        prefix.push(u16::from(b'\\'));
    }
    (key, prefix)
}

impl Known {
    /// Takes `change` in: whether it changed anything, and whether what was made had been deleted.
    fn apply(&mut self, change: &Change) -> (bool, bool) {
        match change {
            Change::Made { path, dir } => {
                let key = name::key(path);
                let deleted = self.deleted.remove(&key);
                let new = !self.made.contains_key(&key);
                if new {
                    self.made.insert(key, Made { path: path.clone(), dir: *dir });
                }
                (new || deleted, deleted)
            }
            Change::Deleted { path } => {
                let (key, prefix) = key_and_prefix(path);
                self.made.remove(&key);
                self.made.retain(|k, _| !k.starts_with(&prefix));
                self.deleted.insert(key);
                (true, false)
            }
            Change::Moved { from, to } => {
                let (key, prefix) = key_and_prefix(from);
                let keys: Vec<Vec<u16>> =
                    self.made.keys().filter(|k| **k == key || k.starts_with(&prefix)).cloned().collect();
                for key in keys {
                    if let Some(entry) = self.made.remove(&key) {
                        let path = format!("{to}{}", entry.path.get(from.len()..).unwrap_or_default());
                        self.made.insert(name::key(&path), Made { path, dir: entry.dir });
                    }
                }
                (true, false)
            }
        }
    }

    /// Takes in all that is in the real folder `dir`, which is `path` in the game's folder.
    fn read(&mut self, dir: &Path, path: &str) {
        for (path, dir) in below(dir, path) {
            self.apply(&Change::Made { path, dir });
        }
    }
}

/// All that is in the real folder `dir`, which is `path` in the game's folder: its paths, and whether each is a folder. What
/// a copy that was cut short left is deleted; one being made can't be, and isn't told either.
fn below(dir: &Path, path: &str) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return found };
    for entry in entries.flatten() {
        let path = name::join(path, &entry.file_name().to_string_lossy());
        if path.ends_with(stroma_vfs::COPYING) {
            let _ = std::fs::remove_file(entry.path());
            continue;
        }
        let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
        found.push((path.clone(), is_dir));
        if is_dir {
            found.extend(below(&entry.path(), &path));
        }
    }
    found
}

/// A program's part in the session.
#[derive(Default)]
struct Session {
    known: Mutex<Known>,
    shared: OnceLock<Shared>,
    /// How many changes this program made.
    changes: AtomicU64,
}

/// How far the session's changes are: another value once there are new ones.
pub(crate) type News = (u64, u64);

/// What it shares with the others.
struct Shared {
    journal: Journal,
    /// How far it was read.
    seen: AtomicU64,
    /// `Game Output\`.
    output: PathBuf,
    /// The journal didn't come free the last time: this program goes on by itself, and no longer waits for it but asks at
    /// every lookup.
    alone: AtomicBool,
    /// What it did meanwhile, for the others once the journal is free.
    missed: Mutex<Vec<Change>>,
}

impl Shared {
    /// The journal for this thread alone; None when this program is by itself.
    fn hold(&self) -> Option<Held<'_>> {
        let held = if self.alone.load(Ordering::Relaxed) { self.journal.hold_now() } else { self.journal.hold() };
        self.alone.store(held.is_none(), Ordering::Relaxed);
        held
    }
}

impl Session {
    /// Joins the others: what they did so far is taken in.
    fn join(&self, journal: Journal, output: &Path) {
        let _ = self.shared.set(Shared {
            journal,
            seen: AtomicU64::new(0),
            output: output.to_owned(),
            alone: AtomicBool::new(false),
            missed: Mutex::default(),
        });
        self.catch_up();
    }

    /// Takes in what the others did since the last time.
    fn catch_up(&self) {
        let Some(shared) = self.shared.get() else { return };
        if shared.journal.state() != shared.seen.load(Ordering::Acquire) || shared.alone.load(Ordering::Relaxed) {
            if let Some(held) = shared.hold() {
                self.take_in(shared, &held);
            }
        }
    }

    /// Takes in what is new in the journal, and tells the others what they missed; whether the disk had to be read for it.
    fn take_in(&self, shared: &Shared, held: &Held) -> bool {
        let Ok(mut known) = self.known.lock() else { return false };
        let news = held.since(shared.seen.load(Ordering::Acquire));
        let started_again = news.is_none();
        let changes = news.unwrap_or_else(|| {
            // (it started again: what was made is on the disk, what was deleted is at its start)
            *known = Known::default();
            crate::short::past_the_hooks(|| known.read(&shared.output, ""));
            held.all()
        });
        let missed = shared.missed.lock().map_or_default(|mut missed| std::mem::take(&mut *missed));
        for change in changes.iter().chain(&missed) {
            known.apply(change);
        }
        tell(held, &known, &missed);
        shared.seen.store(shared.journal.state(), Ordering::Release);
        started_again
    }

    /// Does `change` here and tells the others; whether what was made had been deleted.
    fn change(&self, change: &Change) -> bool {
        let shared = self.shared.get().map(|shared| (shared, shared.hold()));
        if let Some((shared, None)) = &shared {
            let _ = shared.missed.lock().map(|mut missed| missed.push(change.clone()));
        }
        let shared = shared.and_then(|(shared, held)| Some((shared, held?)));
        // (what this program just made is on the disk already: read from there, it looks known, but the others don't)
        let read_again = shared.as_ref().is_some_and(|(shared, held)| self.take_in(shared, held));
        let Ok(mut known) = self.known.lock() else { return false };
        let (changed, was_deleted) = known.apply(change);
        self.changes.fetch_add(1, Ordering::Release);
        if let Some((shared, held)) = shared.filter(|_| changed || read_again) {
            tell(&held, &known, std::slice::from_ref(change));
            shared.seen.store(shared.journal.state(), Ordering::Release);
        }
        was_deleted
    }

    /// What `ask` finds in what is known now.
    fn ask<T>(&self, ask: impl FnOnce(&Known) -> T) -> Option<T> {
        self.catch_up();
        Some(ask(&*self.known.lock().ok()?))
    }
}

/// Writes `changes`, which are in `known` already, to the journal; when it is full it starts again.
fn tell(held: &Held, known: &Known, changes: &[Change]) {
    if !changes.iter().all(|change| held.append(change)) {
        let path = |key: &Vec<u16>| Change::Deleted { path: String::from_utf16_lossy(key) };
        held.restart(&known.deleted.iter().map(path).collect::<Vec<_>>());
    }
}

static SESSION: LazyLock<Session> = LazyLock::new(Session::default);

/// How far the session's changes are, this program's and the others'.
pub(crate) fn news() -> News {
    let others = SESSION.shared.get().map_or(0, |shared| shared.journal.state());
    (others, SESSION.changes.load(Ordering::Acquire))
}

/// Whether `path` was deleted this session, or a folder above it was.
pub(crate) fn gone(path: &str) -> Option<Gone> {
    SESSION.ask(|known| {
        if known.deleted.is_empty() {
            return None;
        }
        let key = name::key(path);
        if known.deleted.contains(&key) {
            return Some(Gone::Name);
        }
        let above = |(at, &unit): (usize, &u16)| unit == u16::from(b'\\') && known.deleted.contains(&key[..at]);
        key.iter().enumerate().any(above).then_some(Gone::Path)
    })?
}

/// Puts `path` on the deleted list, and forgets what this session made there (and under it, for a folder).
pub(crate) fn delete(path: &str) {
    SESSION.change(&Change::Deleted { path: path.to_owned() });
}

/// What this session made at `from` (and under it) is at `to` now: it was renamed.
pub(crate) fn moved(from: &str, to: &str) {
    SESSION.change(&Change::Moved { from: from.to_owned(), to: to.to_owned() });
}

/// Whether something under folder `path` was deleted this session (its listing must leave it out).
pub(crate) fn has_deleted_children(path: &str) -> bool {
    let (_, prefix) = key_and_prefix(path);
    let first_starts_with_it =
        |known: &Known| known.deleted.range(prefix.clone()..).next().is_some_and(|key| key.starts_with(&prefix));
    SESSION.ask(first_starts_with_it).unwrap_or_default()
}

/// `NtCreateFile`'s dispositions.
pub(crate) const FILE_SUPERSEDE: u32 = 0;
pub(crate) const FILE_OPEN: u32 = 1;
pub(crate) const FILE_CREATE: u32 = 2;
pub(crate) const FILE_OPEN_IF: u32 = 3;
pub(crate) const FILE_OVERWRITE: u32 = 4;
pub(crate) const FILE_OVERWRITE_IF: u32 = 5;

/// What an open with `disposition` does to `path`, which exists (as a file, or a folder when `dir`) or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Plan {
    /// Leave it to the usual lookup (it opens what is there, or fails as it would).
    Lookup,
    /// Make it in `Game Output\`, with this disposition.
    Make(u32),
}

/// Where an open with `disposition` goes: a new path, or a file replaced whole, is made in `Game Output\`.
pub(crate) fn plan(disposition: u32, exists: Option<bool>) -> Plan {
    match (disposition, exists) {
        // (a folder is never replaced by a file: the real call refuses as it would)
        (_, Some(true)) => Plan::Lookup,
        (FILE_SUPERSEDE | FILE_OVERWRITE_IF, _) | (FILE_OVERWRITE, Some(false)) => Plan::Make(FILE_OVERWRITE_IF),
        (FILE_CREATE | FILE_OPEN_IF, None) => Plan::Make(disposition),
        _ => Plan::Lookup,
    }
}

/// Takes in what is in `Game Output\` (`dir`) already, from earlier sessions, as if this one had made it: it comes
/// first in every lookup, and deleting or renaming it is real (it is the game's own). Read before the hooks are on. Then
/// joins the other programs of the `session`.
pub(crate) fn preload(dir: &Path, session: &str) {
    if let Ok(mut known) = SESSION.known.lock() {
        known.read(dir, "");
    }
    if let Some(journal) = Journal::open(&format!("StromaVFS-{session}"), JOURNAL) {
        SESSION.join(journal, dir);
    }
}

/// Remembers all that is in the real folder `dir`, which is `path` in the game's folder.
pub(crate) fn add_below(dir: &Path, path: &str) {
    for (path, dir) in below(dir, path) {
        add(&path, dir);
    }
}

/// What this session made at `path`, if anything.
pub(crate) fn find(path: &str) -> Option<Made> {
    SESSION.ask(|known| known.made.get(&name::key(path)).cloned())?
}

/// Remembers that this session made `path` (a folder when `dir`) in `Game Output\`. Whether it had been deleted (it is
/// off the deleted list now).
pub(crate) fn add(path: &str, dir: bool) -> bool {
    SESSION.change(&Change::Made { path: path.to_owned(), dir })
}

/// The names (with whether each is a folder) this session made directly in folder `path`.
pub(crate) fn children(path: &str) -> Vec<(String, bool)> {
    let (_, prefix) = key_and_prefix(path);
    let direct = |known: &Known| {
        let under = known.made.range(prefix.clone()..).take_while(|(key, _)| key.starts_with(&prefix));
        under
            .filter(|(key, _)| !key[prefix.len()..].contains(&u16::from(b'\\')))
            .map(|(_, m)| (name::split(&m.path).1.to_owned(), m.dir))
            .collect()
    };
    SESSION.ask(direct).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_paths_and_whole_replacements_are_made_in_game_output() {
        for disposition in [FILE_SUPERSEDE, FILE_OVERWRITE_IF] {
            assert_eq!(plan(disposition, None), Plan::Make(FILE_OVERWRITE_IF));
            assert_eq!(plan(disposition, Some(false)), Plan::Make(FILE_OVERWRITE_IF));
        }
        assert_eq!(plan(FILE_OVERWRITE, Some(false)), Plan::Make(FILE_OVERWRITE_IF));
        assert_eq!(plan(FILE_OVERWRITE, None), Plan::Lookup, "(fails: nothing to overwrite)");
        assert_eq!(plan(FILE_CREATE, None), Plan::Make(FILE_CREATE));
        assert_eq!(plan(FILE_CREATE, Some(false)), Plan::Lookup, "(fails: it exists)");
        assert_eq!(plan(FILE_OPEN_IF, None), Plan::Make(FILE_OPEN_IF));
        assert_eq!(plan(FILE_OPEN_IF, Some(false)), Plan::Lookup, "(copy-on-write: later)");
        assert_eq!(plan(FILE_OPEN, None), Plan::Lookup);
        assert_eq!(plan(FILE_OVERWRITE_IF, Some(true)), Plan::Lookup, "(a folder)");
    }

    #[test]
    fn a_folders_children_are_only_its_own() {
        add("Saves", true);
        add("saves\\one.sav", false);
        add("SAVES\\deep", true);
        add("saves\\deep\\two.sav", false);
        add("savesX.txt", false);
        let mut found = children("saves");
        found.sort();
        assert_eq!(found, [("deep".to_owned(), true), ("one.sav".to_owned(), false)]);
        assert!(children("").iter().any(|(n, d)| n == "Saves" && *d));
        assert_eq!(find("SAVES\\ONE.SAV").map(|m| m.path), Some("saves\\one.sav".into()));
    }

    #[test]
    fn a_program_that_waited_in_vain_hears_of_the_others_again() {
        let dir = tempfile::tempdir().unwrap();
        let name = format!("StromaVFS-alone-{}", std::process::id());
        let joined = || {
            let session = Session::default();
            session.join(Journal::open(&name, 4096).unwrap(), dir.path());
            session
        };
        let (one, other) = (joined(), joined());
        let made = |path: &str| Change::Made { path: path.into(), dir: false };
        let knows = |session: &Session, path: &str| session.ask(|k| k.made.contains_key(&name::key(path))).unwrap();
        let (taken, free) = (std::sync::Barrier::new(2), std::sync::Barrier::new(2));
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let journal = Journal::open(&name, 4096).unwrap();
                let _held = journal.hold().unwrap();
                taken.wait();
                free.wait();
            });
            taken.wait();
            one.change(&made("alone.txt"));
            let since = std::time::Instant::now();
            assert!(knows(&one, "alone.txt"));
            assert!(since.elapsed().as_millis() < 500, "it waits once");
            free.wait();
        });
        other.change(&made("later.txt"));
        assert!(knows(&one, "later.txt"));
        assert!(knows(&other, "alone.txt"), "told afterwards");
    }

    #[test]
    fn what_earlier_sessions_made_is_read_from_game_output() {
        let dir = std::env::temp_dir().join(format!("stroma-preload-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Earlier").join("Inner")).unwrap();
        std::fs::write(dir.join("Earlier").join("Inner").join("settings.ini"), "x").unwrap();
        let half = format!("half.ini.7-0{}", stroma_vfs::COPYING);
        std::fs::write(dir.join("Earlier").join(&half), "x").unwrap();
        preload(&dir, &format!("preload-test-{}", std::process::id()));
        assert!(find("earlier").is_some_and(|m| m.dir));
        assert_eq!(find("EARLIER\\INNER\\SETTINGS.INI").map(|m| m.path), Some("Earlier\\Inner\\settings.ini".into()));
        assert!(find(&format!("earlier\\{half}")).is_none() && !dir.join("Earlier").join(&half).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_deleted_folder_hides_what_is_under_it_until_made_again() {
        add("Logs", true);
        add("logs\\a.log", false);
        delete("LOGS");
        assert_eq!(gone("logs"), Some(Gone::Name));
        assert_eq!(gone("Logs\\a.log"), Some(Gone::Path));
        assert_eq!(gone("LogsX"), None);
        assert!(find("logs\\a.log").is_none(), "(forgotten with its folder)");
        assert!(has_deleted_children(""));
        assert!(add("logs", true), "(it had been deleted)");
        assert_eq!(gone("logs\\a.log"), None);
    }

    #[test]
    fn the_programs_of_a_session_know_what_the_others_did() {
        let dir = std::env::temp_dir().join(format!("stroma-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let joined = || {
            let session = Session::default();
            session.known.lock().unwrap().read(&dir, "");
            // (small: it starts again a few times below)
            session.join(Journal::open(&format!("StromaVFS-session-{}", std::process::id()), 512).unwrap(), &dir);
            session
        };
        let made = |session: &Session, path: &str| {
            std::fs::write(dir.join(path), "").unwrap();
            session.change(&Change::Made { path: path.into(), dir: false })
        };
        let knows = |session: &Session, path: &str| session.ask(|k| k.made.contains_key(&name::key(path))).unwrap();
        let misses = |session: &Session, path: &str| session.ask(|k| k.deleted.contains(&name::key(path))).unwrap();

        let (tool, helper) = (joined(), joined());
        made(&helper, "made.hkx");
        assert!(knows(&tool, "MADE.HKX"));
        tool.change(&Change::Deleted { path: "vanilla.txt".into() });
        assert!(misses(&helper, "vanilla.txt"));
        tool.change(&Change::Moved { from: "made.hkx".into(), to: "moved.hkx".into() });
        std::fs::rename(dir.join("made.hkx"), dir.join("moved.hkx")).unwrap();
        for turn in 0..60 {
            made(if turn % 2 == 0 { &tool } else { &helper }, &format!("file {turn}.txt"));
        }
        let late = joined();
        for (who, session) in [("the tool", &tool), ("the helper", &helper), ("a late one", &late)] {
            assert!((0..60).all(|turn| knows(session, &format!("file {turn}.txt"))), "{who}");
            assert!(knows(session, "moved.hkx") && !knows(session, "made.hkx"), "{who}");
            assert!(misses(session, "vanilla.txt"), "{who}: deleted before the journal started again");
        }
        assert!(made(&late, "vanilla.txt"), "it had been deleted");
        assert!(!misses(&tool, "vanilla.txt") && knows(&helper, "vanilla.txt"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
