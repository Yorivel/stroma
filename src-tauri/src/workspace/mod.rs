//! The workspace: the folder `Stroma.exe` is in. Stroma keeps everything it makes in one folder next to it,
//! `Stroma\`, with the games' mod setups and its own files apart (see docs/ROADMAP.md):
//!
//! ```text
//! Stroma.exe
//! Stroma\
//!   Library\<Game>\     one folder per managed game (crate::library)
//!   System\             Settings.toml, State.toml, Plugins\, Logs\, Updates\, Tools\, This PC\
//! ```
//!
//! A workspace copied to another PC is the same setup: nothing in it stores a full path except `System\This PC\`.
//!
//! - [`placement`] warns about where `Stroma.exe` was put.
//! - [`settings`] reads and writes `System\Settings.toml`.
//! - [`ui_state`] reads and writes `System\State.toml` and `System\This PC\Window.toml` (how the app was left).

pub mod keybindings;
pub mod placement;
pub mod settings;
pub mod ui_state;

use std::path::{Path, PathBuf};

use crate::error::{io, Result};
use crate::files;

/// An environment variable that points Stroma at another workspace folder (development and tests); normally the
/// workspace is the folder `Stroma.exe` is in.
pub const OVERRIDE_VAR: &str = "STROMA_WORKSPACE";

/// The workspace's folders.
#[derive(Debug, Clone)]
pub struct Workspace {
    /// The folder `Stroma.exe` is in.
    pub root: PathBuf,
}

impl Workspace {
    /// The workspace of this run: [`OVERRIDE_VAR`] if set, else the folder of the running exe.
    pub fn locate() -> Result<Self> {
        if let Some(dir) = std::env::var_os(OVERRIDE_VAR) {
            return Ok(Self { root: PathBuf::from(dir) });
        }
        let exe = std::env::current_exe().map_err(io("find", "Stroma.exe"))?;
        let root = exe.parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        Ok(Self { root })
    }

    /// `Stroma\`, the one folder Stroma creates next to itself.
    pub fn stroma(&self) -> PathBuf {
        self.root.join("Stroma")
    }

    /// `Stroma\Library\`: one folder per managed game.
    pub fn library(&self) -> PathBuf {
        self.stroma().join("Library")
    }

    /// `Stroma\System\`: Stroma's own files.
    pub fn system(&self) -> PathBuf {
        self.stroma().join("System")
    }

    /// `Stroma\System\Logs\`.
    pub fn logs(&self) -> PathBuf {
        self.system().join("Logs")
    }

    /// `Stroma\System\Plugins\`.
    pub fn plugins(&self) -> PathBuf {
        self.system().join("Plugins")
    }

    /// `Stroma\System\Updates\`: an update downloaded and waiting for Restart to Update.
    pub fn updates(&self) -> PathBuf {
        self.system().join("Updates")
    }

    /// `Stroma\System\Tools\`: tools Stroma fetches rather than ships (`tools.rs`: 7-Zip, for rar archives).
    pub fn tools(&self) -> PathBuf {
        self.system().join("Tools")
    }

    /// `Stroma\System\This PC\`: the only machine-specific files (where games are installed here, chosen folders).
    pub fn this_pc(&self) -> PathBuf {
        self.system().join("This PC")
    }

    /// `Stroma\System\Settings.toml`.
    pub fn settings_file(&self) -> PathBuf {
        self.system().join("Settings.toml")
    }

    /// `Stroma\System\Keybindings.toml`: the user's keyboard shortcuts.
    pub fn keybindings_file(&self) -> PathBuf {
        self.system().join("Keybindings.toml")
    }

    /// `Stroma\System\State.toml`: how the app was left (`ui_state::UiState`).
    pub fn state_file(&self) -> PathBuf {
        self.system().join("State.toml")
    }

    /// `Stroma\System\This PC\Window.toml`: the window's size and place on this PC (`ui_state::WindowState`).
    pub fn window_file(&self) -> PathBuf {
        self.this_pc().join("Window.toml")
    }

    /// Creates the workspace's folders that are missing. Nothing outside `Stroma\` is touched.
    pub fn create_folders(&self) -> Result<()> {
        files::create_dirs([self.library(), self.logs(), self.plugins(), self.this_pc()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_its_folders_inside_stroma_only() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace { root: dir.path().to_owned() };
        ws.create_folders().unwrap();
        for sub in ["Library", "System/Logs", "System/Plugins", "System/This PC"] {
            assert!(dir.path().join("Stroma").join(sub).is_dir(), "{sub}");
        }
        let top: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(top, ["Stroma"]);
    }
}
