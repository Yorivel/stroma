//! What the game makes goes to `Game Output\` (docs/VFS.md milestone 5, first part): a file or folder it creates, and
//! a file it replaces whole (created over, superseded, overwritten: its old content is thrown away, so nothing needs
//! copying), are made in `Game Output\` at the same path; nothing is written into the game's folder or a mod's.
//!
//! What this session made is remembered here ([`find`]) and comes before the index in every lookup (VFS.md: the
//! deleted list, then `Game Output\`, then the index, then the game). What earlier sessions made is in the index
//! already: `Game Output\` is its top layer.
//!
//! Still to come: a write to a file that exists (copied on the first real write), deletes and renames (the deleted
//! list).

use std::collections::BTreeMap;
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

/// What this session made at `path`, if anything.
pub(crate) fn find(path: &str) -> Option<Made> {
    MADE.lock().ok()?.get(&name::key(path)).cloned()
}

/// Remembers that this session made `path` (a folder when `dir`) in `Game Output\`.
pub(crate) fn add(path: &str, dir: bool) {
    if let Ok(mut made) = MADE.lock() {
        made.entry(name::key(path)).or_insert_with(|| Made { path: path.to_owned(), dir });
    }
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
}
