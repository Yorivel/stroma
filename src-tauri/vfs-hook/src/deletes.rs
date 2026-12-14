//! Deletes and renames (docs/VFS.md milestone 5): a handle opened to delete or rename something in the game's folder
//! is remembered with its path ([`track`]). A delete is noted on it and done when it closes, as Windows does
//! ([`set_pending`], [`take`]); a rename takes effect at once ([`moved`]). What a mod or the game has is never deleted
//! or moved: it goes on the session's deleted list (`output::delete`), and a renamed file is copied to `Game Output\`
//! under its new name. What this session made (in `Game Output\`) is deleted or moved for real.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

/// A handle that may delete or rename its path.
#[derive(Debug, Clone)]
pub(crate) struct Doomed {
    /// Its path in the game's folder.
    pub path: String,
    /// Whether it is a folder.
    pub dir: bool,
    /// Whether it was opened at its real place (made this session, in `Game Output\`): deletes and renames happen for
    /// real there.
    pub real: bool,
    /// Whether it is to be deleted when closed.
    pub pending: bool,
}

static DOOMED: LazyLock<Mutex<HashMap<usize, Doomed>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// How many handles are tracked: `NtClose` and `NtSetInformationFile` skip the lock while there are none.
static TRACKED: AtomicUsize = AtomicUsize::new(0);

/// `DELETE`, the access right deleting and renaming need.
pub(crate) const DELETE: u32 = 0x1_0000;

/// Remembers `handle`, opened to delete or rename.
pub(crate) fn track(handle: usize, doomed: Doomed) {
    if let Ok(mut all) = DOOMED.lock() {
        if all.insert(handle, doomed).is_none() {
            TRACKED.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// What `handle` may delete or rename, if it is tracked.
pub(crate) fn get(handle: usize) -> Option<Doomed> {
    if TRACKED.load(Ordering::Relaxed) == 0 {
        return None;
    }
    DOOMED.lock().ok()?.get(&handle).cloned()
}

/// Notes whether `handle`'s path is to be deleted when it closes.
pub(crate) fn set_pending(handle: usize, pending: bool) {
    if let Ok(mut all) = DOOMED.lock() {
        if let Some(doomed) = all.get_mut(&handle) {
            doomed.pending = pending;
        }
    }
}

/// `handle` names `path` now (it was renamed), at its real place in `Game Output\`.
pub(crate) fn moved(handle: usize, path: String) {
    if let Ok(mut all) = DOOMED.lock() {
        if let Some(doomed) = all.get_mut(&handle) {
            (doomed.path, doomed.real) = (path, true);
        }
    }
}

/// `handle` is being closed: what it was, to delete its path when that is pending.
pub(crate) fn take(handle: usize) -> Option<Doomed> {
    if TRACKED.load(Ordering::Relaxed) == 0 {
        return None;
    }
    let doomed = DOOMED.lock().ok()?.remove(&handle)?;
    TRACKED.fetch_sub(1, Ordering::Relaxed);
    Some(doomed)
}
