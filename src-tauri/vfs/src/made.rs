//! The game files an index's mods were made from (a merge, a table without some rows), as they were then: beside the
//! index, `Index.made-from`, one line each. After a game update, what was made from the old files no longer fits the
//! game, so `StromaVFS.dll` asks [`changed`] before it serves anything; Stroma makes them again at the next launch.
//!
//! ```text
//! <size>\t<last write, FILETIME>\t<path in the game's folder>
//! ```

use std::fmt::Write as _;
use std::io;
use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

/// The list beside the index at `index`.
fn list(index: &Path) -> PathBuf {
    index.with_extension("made-from")
}

/// A file's size and last write.
pub(crate) fn stamp(path: &Path) -> io::Result<(u64, u64)> {
    std::fs::metadata(path).map(|m| (m.file_size(), m.last_write_time()))
}

/// The list's text for `files` (paths in the game's folder `game`), as they are now.
///
/// # Errors
/// One of them can't be read.
pub fn describe<'a>(game: &Path, files: impl IntoIterator<Item = &'a str>) -> io::Result<String> {
    let mut text = String::new();
    for file in files {
        let (size, written) = stamp(&game.join(file))?;
        let _ = writeln!(text, "{size}\t{written}\t{file}"); // (writing to a String can't fail)
    }
    Ok(text)
}

/// Writes the list beside `index` (removes it when `text` is empty: nothing was made from the game's files).
///
/// # Errors
/// It can't be written or removed.
pub fn write(index: &Path, text: &str) -> io::Result<()> {
    if text.is_empty() {
        return match std::fs::remove_file(list(index)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    std::fs::write(list(index), text)
}

/// The first of the game's files (in `game`) that changed since `index`'s mods were made from them.
pub fn changed(index: &Path, game: &Path) -> Option<String> {
    let text = std::fs::read_to_string(list(index)).ok()?;
    text.lines().find_map(|line| {
        let mut parts = line.splitn(3, '\t');
        let (size, written, file) = (parts.next()?.parse().ok(), parts.next()?.parse().ok(), parts.next()?);
        let now = stamp(&game.join(file)).ok();
        (now.is_none() || now != size.zip(written)).then(|| file.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_file_that_changed_is_named() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let (game, index) = (tmp.path(), tmp.path().join("Index.bin"));
        std::fs::write(game.join("a.bin"), "a").expect("(written)");
        std::fs::write(game.join("b.bin"), "b").expect("(written)");
        assert_eq!(changed(&index, game), None, "nothing was made");
        write(&index, &describe(game, ["a.bin", "b.bin"]).expect("(read)")).expect("(written)");
        assert_eq!(changed(&index, game), None);
        std::fs::write(game.join("b.bin"), "longer").expect("(written)");
        assert_eq!(changed(&index, game).as_deref(), Some("b.bin"));
        std::fs::remove_file(game.join("a.bin")).expect("(removed)");
        assert_eq!(changed(&index, game).as_deref(), Some("a.bin"));
        assert!(describe(game, ["a.bin"]).is_err());
        write(&index, "").expect("(removed)");
        assert_eq!(changed(&index, game), None);
    }
}
