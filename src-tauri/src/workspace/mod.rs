//! The workspace: the folder `Stroma.exe` is in, its `Stroma\` folder (the setup page puts it in one, `setup.rs`).
//! Everything Stroma makes is in there beside it, the games' mod setups and its own files apart (see
//! docs/ROADMAP.md):
//!
//! ```text
//! Stroma\
//!   Stroma.exe
//!   Library\<Game>\     one folder per managed game (crate::library)
//!   System\             Settings.toml, State.toml, Plugins\, Logs\, Updates\, Tools\, This PC\
//! ```
//!
//! Before 0.1.36 the exe sat next to its `Stroma\` folder; such an install moves itself in ([`move_into_old_folder`]).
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
    /// The workspace of this run: [`OVERRIDE_VAR`] if set, else the folder of the running exe; in either, the
    /// `Stroma\` folder of the layout before 0.1.36 when that is what it holds.
    pub fn locate() -> Result<Self> {
        let root = if let Some(dir) = std::env::var_os(OVERRIDE_VAR) {
            PathBuf::from(dir)
        } else {
            let exe = std::env::current_exe().map_err(io("find", "Stroma.exe"))?;
            exe.parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf)
        };
        Ok(Self { root: old_folder(&root).unwrap_or(root) })
    }

    /// Whether Stroma is set up here: its `System\` folder exists.
    pub fn exists(&self) -> bool {
        self.system().is_dir()
    }

    /// `Library\`: one folder per managed game.
    pub fn library(&self) -> PathBuf {
        self.root.join("Library")
    }

    /// `System\`: Stroma's own files.
    pub fn system(&self) -> PathBuf {
        self.root.join("System")
    }

    /// `System\Logs\`.
    pub fn logs(&self) -> PathBuf {
        self.system().join("Logs")
    }

    /// `System\Plugins\`.
    pub fn plugins(&self) -> PathBuf {
        self.system().join("Plugins")
    }

    /// `System\Updates\`: an update downloaded and waiting for Restart to Update.
    pub fn updates(&self) -> PathBuf {
        self.system().join("Updates")
    }

    /// `System\Tools\`: tools Stroma fetches rather than ships (`tools.rs`: 7-Zip, for rar archives).
    pub fn tools(&self) -> PathBuf {
        self.system().join("Tools")
    }

    /// `System\This PC\`: the only machine-specific files (where games are installed here, chosen folders).
    pub fn this_pc(&self) -> PathBuf {
        self.system().join("This PC")
    }

    /// `System\Settings.toml`.
    pub fn settings_file(&self) -> PathBuf {
        self.system().join("Settings.toml")
    }

    /// `System\Keybindings.toml`: the user's keyboard shortcuts.
    pub fn keybindings_file(&self) -> PathBuf {
        self.system().join("Keybindings.toml")
    }

    /// `System\State.toml`: how the app was left (`ui_state::UiState`).
    pub fn state_file(&self) -> PathBuf {
        self.system().join("State.toml")
    }

    /// `System\This PC\Window.toml`: the window's size and place on this PC (`ui_state::WindowState`).
    pub fn window_file(&self) -> PathBuf {
        self.this_pc().join("Window.toml")
    }

    /// Creates the workspace's folders that are missing, in its folder only.
    pub fn create_folders(&self) -> Result<()> {
        files::create_dirs([self.library(), self.logs(), self.plugins(), self.this_pc()])
    }
}

/// The workspace in `dir`'s `Stroma\` folder when `dir` holds the layout before 0.1.36 (`Stroma.exe` next to
/// `Stroma\System\`) and isn't a workspace itself.
fn old_folder(dir: &Path) -> Option<PathBuf> {
    let inner = dir.join("Stroma");
    (!dir.join("System").is_dir() && inner.join("System").is_dir()).then_some(inner)
}

/// An install from before 0.1.36 (this exe next to its `Stroma\` folder) moves itself in: the exe goes into the folder
/// (with the update's leftover beside it removed), and starts from there with the same arguments. Answers whether it
/// moved: this run then only waits for the window it takes over from (`handoff.rs`) to be gone, so that window doesn't
/// think the next Stroma failed, and quits. Release builds only, and not with [`OVERRIDE_VAR`]: a build in
/// `target\` keeps its place (the dev workspace, `target\debug\Stroma\`, is found by [`Workspace::locate`]).
pub fn move_into_old_folder() -> bool {
    if cfg!(debug_assertions) || std::env::var_os(OVERRIDE_VAR).is_some() {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let Some(inner) = exe.parent().and_then(old_folder) else { return false };
    let target = inner.join(exe.file_name().unwrap_or_else(|| "Stroma.exe".as_ref()));
    // (a stray copy goes: this one is the install's; Windows lets a running exe be renamed on its own drive)
    let _ = std::fs::remove_file(&target);
    if std::fs::rename(&exe, &target).is_err() {
        return false;
    }
    let _ = std::fs::remove_file(crate::update::old_exe(&exe));
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let Ok(child) = std::process::Command::new(&target).args(&args).current_dir(&inner).spawn() else {
        let _ = std::fs::rename(&target, &exe); // (back where it was: this run goes on in the old layout)
        return false;
    };
    crate::desktop::allow_foreground(child.id());
    crate::handoff::wait_until_gone(&args);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_its_folders_beside_the_exe() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace { root: dir.path().to_owned() };
        ws.create_folders().unwrap();
        for sub in ["Library", "System/Logs", "System/Plugins", "System/This PC"] {
            assert!(dir.path().join(sub).is_dir(), "{sub}");
        }
        let mut top: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        top.sort();
        assert_eq!(top, ["Library", "System"]);
        assert!(ws.exists());
    }

    #[test]
    fn a_workspace_in_the_old_layout_is_its_stroma_folder() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(old_folder(dir.path()), None);
        std::fs::create_dir_all(dir.path().join("Stroma").join("System")).unwrap();
        assert_eq!(old_folder(dir.path()), Some(dir.path().join("Stroma")));
        std::fs::create_dir(dir.path().join("System")).unwrap();
        assert_eq!(old_folder(dir.path()), None, "(a workspace itself, with a game named Stroma, say)");
    }
}
