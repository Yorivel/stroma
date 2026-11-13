//! The workspace: the folder `Strata.exe` is in. Strata keeps everything it makes in one folder next to it,
//! `Strata\`, with the games' mod setups and its own files apart (see docs/ROADMAP.md):
//!
//! ```text
//! Strata.exe
//! Strata\
//!   Library\<Game>\     one folder per managed game (crate::library)
//!   System\             Settings.toml, Plugins\, Logs\, This PC\
//! ```
//!
//! A workspace copied to another PC is the same setup: nothing in it stores a full path except `System\This PC\`.
//!
//! - [`placement`] warns about where `Strata.exe` was put.
//! - [`settings`] reads and writes `System\Settings.toml`.

pub mod placement;
pub mod settings;

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{io, Result};

/// An environment variable that points Strata at another workspace folder (development and tests); normally the
/// workspace is the folder `Strata.exe` is in.
pub const OVERRIDE_VAR: &str = "STRATA_WORKSPACE";

/// The workspace's folders.
#[derive(Debug, Clone)]
pub struct Workspace {
    /// The folder `Strata.exe` is in.
    pub root: PathBuf,
}

impl Workspace {
    /// The workspace of this run: [`OVERRIDE_VAR`] if set, else the folder of the running exe.
    pub fn locate() -> Result<Self> {
        if let Some(dir) = std::env::var_os(OVERRIDE_VAR) {
            return Ok(Self { root: PathBuf::from(dir) });
        }
        let exe = std::env::current_exe().map_err(io("finding", "Strata.exe"))?;
        let root = exe.parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        Ok(Self { root })
    }

    /// `Strata\`, the one folder Strata creates next to itself.
    pub fn strata(&self) -> PathBuf {
        self.root.join("Strata")
    }

    /// `Strata\Library\`: one folder per managed game.
    pub fn library(&self) -> PathBuf {
        self.strata().join("Library")
    }

    /// `Strata\System\`: Strata's own files.
    pub fn system(&self) -> PathBuf {
        self.strata().join("System")
    }

    /// `Strata\System\Logs\`.
    pub fn logs(&self) -> PathBuf {
        self.system().join("Logs")
    }

    /// `Strata\System\Plugins\`.
    pub fn plugins(&self) -> PathBuf {
        self.system().join("Plugins")
    }

    /// `Strata\System\This PC\`: the only machine-specific files (where games are installed here, chosen folders).
    pub fn this_pc(&self) -> PathBuf {
        self.system().join("This PC")
    }

    /// `Strata\System\Settings.toml`.
    pub fn settings_file(&self) -> PathBuf {
        self.system().join("Settings.toml")
    }

    /// Creates the workspace's folders that are missing. Nothing outside `Strata\` is touched.
    pub fn create_folders(&self) -> Result<()> {
        for dir in [self.library(), self.logs(), self.plugins(), self.this_pc()] {
            fs::create_dir_all(&dir).map_err(io("creating", &dir))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_its_folders_inside_strata_only() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace { root: dir.path().to_owned() };
        ws.create_folders().unwrap();
        for sub in ["Library", "System/Logs", "System/Plugins", "System/This PC"] {
            assert!(dir.path().join("Strata").join(sub).is_dir(), "{sub}");
        }
        let top: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(top, ["Strata"]);
    }
}
