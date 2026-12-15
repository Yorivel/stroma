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

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{LazyLock, Mutex};

use stroma_vfs::name;

/// A path this session made in `Game Output\`.
#[derive(Debug, Clone)]
pub(crate) struct Made {
    /// The path in the game's folder, as first spelt.
    pub path: String,
    pub dir: bool,
}

/// The paths made this session, by key ([`name::key`]), so a folder's entries are a range.
static MADE: LazyLock<Mutex<BTreeMap<Vec<u16>, Made>>> = LazyLock::new(|| Mutex::new(BTreeMap::new()));

/// The paths deleted this session, by key.
static DELETED: LazyLock<Mutex<BTreeSet<Vec<u16>>>> = LazyLock::new(|| Mutex::new(BTreeSet::new()));

/// How a path is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gone {
    /// It was deleted.
    Name,
    /// A folder above it was.
    Path,
}

/// Whether `path` was deleted this session, or a folder above it was.
pub(crate) fn gone(path: &str) -> Option<Gone> {
    let deleted = DELETED.lock().ok()?;
    if deleted.is_empty() {
        return None;
    }
    let key = name::key(path);
    if deleted.contains(&key) {
        return Some(Gone::Name);
    }
    let separator = u16::from(b'\\');
    key.iter().enumerate().any(|(at, &unit)| unit == separator && deleted.contains(&key[..at])).then_some(Gone::Path)
}

/// Puts `path` on the deleted list, and forgets what this session made there (and under it, for a folder).
pub(crate) fn delete(path: &str) {
    forget(path);
    if let Ok(mut deleted) = DELETED.lock() {
        deleted.insert(name::key(path));
    }
}

/// Forgets what this session made at `path` and under it (it was moved away, or deleted).
pub(crate) fn forget(path: &str) {
    let Ok(mut made) = MADE.lock() else { return };
    let key = name::key(path);
    made.remove(&key);
    let mut prefix = key;
    prefix.push(u16::from(b'\\'));
    made.retain(|k, _| !k.starts_with(&prefix));
}

/// What this session made at `from` (and under it) is at `to` now: it was renamed.
pub(crate) fn moved(from: &str, to: &str) {
    let Ok(mut made) = MADE.lock() else { return };
    let from_key = name::key(from);
    let mut prefix = from_key.clone();
    prefix.push(u16::from(b'\\'));
    let keys: Vec<Vec<u16>> = made.keys().filter(|k| **k == from_key || k.starts_with(&prefix)).cloned().collect();
    for key in keys {
        if let Some(entry) = made.remove(&key) {
            let path = format!("{to}{}", entry.path.get(from.len()..).unwrap_or_default());
            made.insert(name::key(&path), Made { path, dir: entry.dir });
        }
    }
}

/// Whether something under folder `path` was deleted this session (its listing must leave it out).
pub(crate) fn has_deleted_children(path: &str) -> bool {
    let Ok(deleted) = DELETED.lock() else { return false };
    let mut prefix = name::key(path);
    if !prefix.is_empty() {
        prefix.push(u16::from(b'\\'));
    }
    deleted.range(prefix.clone()..).next().is_some_and(|key| key.starts_with(&prefix))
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
/// first in every lookup, and deleting or renaming it is real (it is the game's own). Read before the hooks are on.
pub(crate) fn preload(dir: &std::path::Path) {
    fn walk(dir: &std::path::Path, prefix: &str) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if prefix.is_empty() { name } else { format!("{prefix}\\{name}") };
            let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
            add(&path, is_dir);
            if is_dir {
                walk(&entry.path(), &path);
            }
        }
    }
    walk(dir, "");
}

/// What this session made at `path`, if anything.
pub(crate) fn find(path: &str) -> Option<Made> {
    MADE.lock().ok()?.get(&name::key(path)).cloned()
}

/// Remembers that this session made `path` (a folder when `dir`) in `Game Output\`. Whether it had been deleted (it is
/// off the deleted list now).
pub(crate) fn add(path: &str, dir: bool) -> bool {
    if let Ok(mut made) = MADE.lock() {
        made.entry(name::key(path)).or_insert_with(|| Made { path: path.to_owned(), dir });
    }
    DELETED.lock().is_ok_and(|mut deleted| deleted.remove(&name::key(path)))
}

/// The names (with whether each is a folder) this session made directly in folder `path`.
pub(crate) fn children(path: &str) -> Vec<(String, bool)> {
    let Ok(made) = MADE.lock() else { return Vec::new() };
    let mut prefix = name::key(path);
    if !prefix.is_empty() {
        prefix.push(u16::from(b'\\'));
    }
    made.range(prefix.clone()..)
        .take_while(|(key, _)| key.starts_with(&prefix))
        .filter(|(key, _)| !key[prefix.len()..].contains(&u16::from(b'\\')))
        .map(|(_, m)| (name::split(&m.path).1.to_owned(), m.dir))
        .collect()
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
    fn what_earlier_sessions_made_is_read_from_game_output() {
        let dir = std::env::temp_dir().join(format!("stroma-preload-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Earlier").join("Inner")).unwrap();
        std::fs::write(dir.join("Earlier").join("Inner").join("settings.ini"), "x").unwrap();
        preload(&dir);
        assert!(find("earlier").is_some_and(|m| m.dir));
        assert_eq!(find("EARLIER\\INNER\\SETTINGS.INI").map(|m| m.path), Some("Earlier\\Inner\\settings.ini".into()));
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
}
