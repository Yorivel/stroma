//! A game's lock (#36): `Stroma.lock` in its folder, held open by the Stroma that manages it, so two Stromas never
//! change one game at once (a library shared by two PCs, two Windows users, or a development build beside the
//! installed one).
//!
//! The holder keeps the file open with no write sharing: Windows (and a file server for a network drive) closes it
//! when the holder's process ends, a crash included, so a lock is free exactly when its holder is gone; there is no
//! stale lock to take over by hand. The file names its holder (PC, Windows user, user data folder) for the message
//! the other Stroma shows, and is deleted when the holder lets go.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{io, Error, Result};

/// The lock file's name in a game's folder.
pub const FILE: &str = "Stroma.lock";

/// Who holds a lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Holder {
    /// The PC's name.
    pub computer: String,
    /// The Windows user.
    pub user: String,
    /// The holder's user data folder.
    pub data: PathBuf,
}

impl Holder {
    /// This Stroma, using the user data folder `data`.
    pub fn this(data: &Path) -> Self {
        let var = |name| std::env::var(name).unwrap_or_default();
        Self { computer: var("COMPUTERNAME"), user: var("USERNAME"), data: data.to_path_buf() }
    }

    /// Where the holder is, as the refusal says it: "on this PC (its user data D:\x)" or "on PC (user)".
    fn place(&self, me: &Self) -> String {
        if self.computer.eq_ignore_ascii_case(&me.computer) && self.user.eq_ignore_ascii_case(&me.user) {
            format!("in another Stroma on this PC (using {})", self.data.display())
        } else if self.computer.eq_ignore_ascii_case(&me.computer) {
            format!("in Stroma on this PC by the Windows user {}", self.user)
        } else {
            format!("in Stroma on {} (the Windows user {})", self.computer, self.user)
        }
    }
}

/// A held lock; dropping it lets go.
#[derive(Debug)]
pub struct GameLock {
    file: Option<File>,
    path: PathBuf,
}

impl GameLock {
    /// Takes the lock of the game in `dir` (named `name`) for `me`.
    ///
    /// # Errors
    ///
    /// Refused, naming the holder, when another Stroma holds it; the file's errors otherwise.
    pub fn take(dir: &Path, name: &str, me: &Holder) -> Result<Self> {
        let path = dir.join(FILE);
        match open_exclusive(&path) {
            Ok(mut file) => {
                let text = toml::to_string(me).unwrap_or_default();
                file.set_len(0).and_then(|()| file.write_all(text.as_bytes())).map_err(io("write", &path))?;
                Ok(Self { file: Some(file), path })
            }
            Err(e) if is_held(&e) => {
                let holder = read_holder(&path);
                let place = holder.map_or_else(|| "in another Stroma".to_owned(), |h| h.place(me));
                Err(Error::refused("game", name, format!("it is open {place}; close it there to manage it here")))
            }
            Err(e) => Err(io("open", &path)(e)),
        }
    }
}

impl Drop for GameLock {
    fn drop(&mut self) {
        drop(self.file.take());
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Opens the lock file for writing, sharing reads only (another Stroma can read who holds it, not take it).
fn open_exclusive(path: &Path) -> std::io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        /// `FILE_SHARE_READ`.
        const SHARE_READ: u32 = 1;
        options.share_mode(SHARE_READ);
    }
    options.open(path)
}

/// Whether opening failed because another process has the file open (`ERROR_SHARING_VIOLATION`).
fn is_held(e: &std::io::Error) -> bool {
    /// `ERROR_SHARING_VIOLATION`.
    const SHARING_VIOLATION: i32 = 32;
    e.raw_os_error() == Some(SHARING_VIOLATION)
}

/// Who holds the lock at `path`, read past the holder's open handle.
fn read_holder(path: &Path) -> Option<Holder> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        /// `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`: whatever the holder does with it.
        const SHARE_ALL: u32 = 7;
        options.share_mode(SHARE_ALL);
    }
    let mut text = String::new();
    options.open(path).ok()?.read_to_string(&mut text).ok()?;
    toml::from_str(&text).ok()
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn holder(computer: &str, user: &str, data: &str) -> Holder {
        Holder { computer: computer.into(), user: user.into(), data: data.into() }
    }

    #[test]
    fn a_held_game_names_its_holder_and_is_free_once_let_go() {
        let tmp = tempfile::tempdir().unwrap();
        let me = holder("PC1", "ann", r"C:\a");
        let other = holder("PC2", "bob", r"C:\b");
        let held = GameLock::take(tmp.path(), "Game", &other).unwrap();
        let refused = GameLock::take(tmp.path(), "Game", &me).unwrap_err().to_string();
        assert!(refused.contains("it is open in Stroma on PC2 (the Windows user bob)"), "{refused}");
        drop(held);
        assert!(!tmp.path().join(FILE).exists(), "(deleted when let go)");
        let mine = GameLock::take(tmp.path(), "Game", &me).unwrap();
        assert_eq!(read_holder(&tmp.path().join(FILE)), Some(me.clone()));
        drop(mine);
    }

    #[test]
    fn a_lock_left_by_a_crash_is_free() {
        let tmp = tempfile::tempdir().unwrap();
        let me = holder("PC1", "ann", r"C:\a");
        std::fs::write(tmp.path().join(FILE), toml::to_string(&holder("PC2", "bob", r"C:\b")).unwrap()).unwrap();
        assert!(GameLock::take(tmp.path(), "Game", &me).is_ok(), "(nobody has the file open: its holder is gone)");
    }

    #[test]
    fn holders_on_this_pc_are_told_apart() {
        let me = holder("PC1", "ann", r"C:\a");
        assert_eq!(holder("pc1", "ANN", r"D:\dev").place(&me), r"in another Stroma on this PC (using D:\dev)");
        assert_eq!(holder("PC1", "bob", r"C:\b").place(&me), "in Stroma on this PC by the Windows user bob");
    }
}
