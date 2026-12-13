//! Where Stroma is set up on this PC: `%LOCALAPPDATA%\Stroma\Installs.toml`, an index of the installs (each one's
//! Stroma.exe and version), so a newly downloaded Stroma.exe can find an install and update or open it (the setup
//! page, `setup.rs`) instead of setting up a second one. Everything else stays in each install's own
//! folder; this file is the only thing Stroma writes outside it.
//!
//! Each start of a release build with a workspace records itself; an install whose exe or workspace is gone
//! is left out when the list is read, and dropped the next time it is written.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{io, Result};
use crate::files::Document;

/// The index of installs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Installs {
    #[serde(default, rename = "install")]
    installs: Vec<Install>,
}

/// One install: its exe and the version that last ran there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Install {
    /// Its Stroma.exe.
    pub exe: PathBuf,
    /// The version that last ran there.
    pub version: String,
}

impl Document for Installs {
    const HEADER: &'static str =
        "Where Stroma is set up on this PC, so a newly downloaded Stroma.exe can update an install
instead of setting up a second one. Each install records itself when it starts; one whose
folder is gone is dropped. Nothing else is kept here: each install keeps its own files in
its Stroma folder, beside its Stroma.exe.";
    const NOTES: &'static [(&'static str, &'static str)] =
        &[("exe", "The install's Stroma.exe."), ("version", "The version that last ran there.")];
}

impl Install {
    /// The folder it is set up in.
    pub fn folder(&self) -> &Path {
        self.exe.parent().unwrap_or(&self.exe)
    }

    /// Whether it is still there: its exe and its workspace (beside it, or in its `Stroma\` folder: the layout
    /// before 0.1.36, which moves in when it next starts).
    fn exists(&self) -> bool {
        let folder = self.folder();
        self.exe.is_file() && (folder.join("System").is_dir() || folder.join("Stroma").join("System").is_dir())
    }

    /// Whether it is running now (Windows doesn't let a running exe be opened for writing).
    pub fn is_running(&self) -> bool {
        std::fs::OpenOptions::new()
            .write(true)
            .open(&self.exe)
            .is_err_and(|e| e.raw_os_error() == Some(SHARING_VIOLATION))
    }
}

/// `ERROR_SHARING_VIOLATION`: the file is in use (a running exe).
const SHARING_VIOLATION: i32 = 32;

/// Another index to use instead (the tests of the setup page, so they leave this PC's own alone).
pub const FILE_VAR: &str = "STROMA_INSTALLS";

/// `%LOCALAPPDATA%\Stroma\Installs.toml` (or [`FILE_VAR`]'s).
fn file() -> Option<PathBuf> {
    if let Some(file) = std::env::var_os(FILE_VAR) {
        return Some(file.into());
    }
    dirs::data_local_dir().map(|d| d.join("Stroma").join("Installs.toml"))
}

/// The installs on this PC that are still there.
pub fn list() -> Vec<Install> {
    file().map_or_default(|f| Installs::read_or_default(&f).installs).into_iter().filter(Install::exists).collect()
}

/// Records the running exe as an install of `version` (written only when that changes the list; nothing without an
/// AppData folder).
pub fn record(exe: &Path, version: &str) -> Result<()> {
    let Some(file) = file() else { return Ok(()) };
    let read = Installs::read_or_default(&file);
    let mut list = read.clone();
    list.installs.retain(|i| i.exists() && !same_file(&i.exe, exe));
    list.installs.push(Install { exe: exe.to_owned(), version: version.to_owned() });
    list.installs.sort_by_key(|i| i.exe.to_string_lossy().to_lowercase());
    if list != read {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(io("create", dir))?;
        }
        list.write(&file)?;
    }
    Ok(())
}

/// Whether two paths name the same file (Windows: letter case doesn't matter).
fn same_file(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_reads_back_with_its_notes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Installs.toml");
        let list =
            Installs { installs: vec![Install { exe: r"D:\Games\Stroma\Stroma.exe".into(), version: "0.1.3".into() }] };
        list.write(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# The install's Stroma.exe."), "{text}");
        assert_eq!(Installs::read(&path).unwrap(), Some(list));
    }

    #[test]
    fn an_install_is_there_while_its_exe_and_folder_are() {
        let dir = tempfile::tempdir().unwrap();
        let install = Install { exe: dir.path().join("Stroma.exe"), version: "0.1.3".into() };
        assert!(!install.exists());
        std::fs::write(&install.exe, b"").unwrap();
        assert!(!install.exists(), "no workspace yet");
        std::fs::create_dir_all(dir.path().join("Stroma").join("System")).unwrap();
        assert!(install.exists(), "(the layout before 0.1.36)");
        std::fs::remove_dir_all(dir.path().join("Stroma")).unwrap();
        std::fs::create_dir(dir.path().join("System")).unwrap();
        assert!(install.exists());
        assert!(!install.is_running());
    }
}
