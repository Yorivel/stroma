//! What a file is known by, so that what was read of it can be kept while it stays as it is.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A file as it was when it was read: its path, date and size.
pub type Stamp = (PathBuf, Option<SystemTime>, u64);

/// The file at `path` as it is now. (Look at it before it is read: what changes meanwhile counts as another the next time.)
#[must_use]
pub fn stamp(path: &Path) -> Stamp {
    let facts = std::fs::metadata(path).ok();
    let changed = facts.as_ref().and_then(|facts| facts.modified().ok());
    (path.to_owned(), changed, facts.map_or(0, |facts| facts.len()))
}
