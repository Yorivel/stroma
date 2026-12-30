//! This PC's own data: `%APPDATA%\Stroma\`, as VS Code keeps its user data in `%APPDATA%\Code\` (see
//! docs/ROADMAP.md, "One app per PC, libraries for the mods"). The app itself lives elsewhere (the installer puts it in
//! `%LOCALAPPDATA%\Programs\Stroma\`) and the games' mod setups live in libraries (`crate::libraries`):
//!
//! ```text
//! %APPDATA%\Stroma\
//!   User\       Settings.toml, Keybindings.toml, State.toml, Window.toml; Libraries.toml (the known libraries)
//!               and Games.toml (where each game is installed on this PC); Verified\ and Builds\ (per Steam game:
//!               the vanilla check's record, the build last seen); Download History\ (per Nexus Mods account and game)
//!   Logs\  Plugins\  Tools\  Updates\
//! ```
//!
//! Development builds keep theirs in `%APPDATA%\Stroma Dev\` (VS Code's own builds from source use `Code - OSS Dev`),
//! and [`OVERRIDE_VAR`] points a run at any other folder (tests).
//!
//! - [`placement`] warns about where a library was put.
//! - [`settings`] reads and writes `User\Settings.toml`.
//! - [`ui_state`] reads and writes `User\State.toml` and `User\Window.toml` (how the app was left).

pub mod backups;
pub mod keybindings;
pub mod placement;
pub mod settings;
pub mod themes;
pub mod ui_state;

use std::path::PathBuf;

use crate::error::{Error, Result};
use crate::files;

/// An environment variable that points Stroma at another user data folder (tests, and a second development run).
pub const OVERRIDE_VAR: &str = "STROMA_USER_DATA";

/// The user data folder's name in `%APPDATA%`.
const FOLDER: &str = if cfg!(debug_assertions) { "Stroma Dev" } else { "Stroma" };

/// This PC's own data folder.
#[derive(Debug, Clone)]
pub struct UserData {
    /// `%APPDATA%\Stroma\`.
    pub dir: PathBuf,
}

impl UserData {
    /// This run's: [`OVERRIDE_VAR`] if set, else `%APPDATA%\Stroma\` (`Stroma Dev` for development builds).
    pub fn locate() -> Result<Self> {
        let dir = match std::env::var_os(OVERRIDE_VAR) {
            Some(dir) => PathBuf::from(dir),
            None => dirs::data_dir()
                .ok_or_else(|| Error::NoUserData { reason: "Windows doesn't say where AppData is".into() })?
                .join(FOLDER),
        };
        Ok(Self { dir })
    }

    /// `User\`: the user's settings and this PC's records.
    pub fn user(&self) -> PathBuf {
        self.dir.join("User")
    }

    /// `Cache\`: the Nexus Mods tab's lists as Stroma 0.65 and before kept them (`nexus::history` takes them over).
    pub fn cache(&self) -> PathBuf {
        self.dir.join("Cache")
    }

    /// `Logs\`.
    pub fn logs(&self) -> PathBuf {
        self.dir.join("Logs")
    }

    /// `Plugins\`.
    pub fn plugins(&self) -> PathBuf {
        self.dir.join("Plugins")
    }

    /// `Updates\`: an update downloaded and waiting for Restart to Update.
    pub fn updates(&self) -> PathBuf {
        self.dir.join("Updates")
    }

    /// `Tools\`: tools Stroma fetches rather than ships (`tools.rs`: 7-Zip, for rar archives).
    pub fn tools(&self) -> PathBuf {
        self.dir.join("Tools")
    }

    /// `User\Settings.toml`.
    pub fn settings_file(&self) -> PathBuf {
        self.user().join("Settings.toml")
    }

    /// `User\Keybindings.toml`: the user's keyboard shortcuts.
    pub fn keybindings_file(&self) -> PathBuf {
        self.user().join("Keybindings.toml")
    }

    /// `User\Themes\`: the user's own themes ([`themes`]).
    pub fn themes(&self) -> PathBuf {
        self.user().join("Themes")
    }

    /// `User\State.toml`: how the app was left (`ui_state::UiState`).
    pub fn state_file(&self) -> PathBuf {
        self.user().join("State.toml")
    }

    /// `User\Window.toml`: the window's size and place (`ui_state::WindowState`).
    pub fn window_file(&self) -> PathBuf {
        self.user().join("Window.toml")
    }

    /// `User\Libraries.toml`: the libraries Stroma knows on this PC (`crate::libraries`).
    pub fn libraries_file(&self) -> PathBuf {
        self.user().join("Libraries.toml")
    }

    /// `User\Games.toml`: where each managed game is installed on this PC (`crate::games`).
    pub fn games_file(&self) -> PathBuf {
        self.user().join("Games.toml")
    }

    /// `User\Verified\<app id>.toml`: a Steam game's files the last vanilla check found unchanged
    /// (`crate::games::vanilla::Verified`).
    pub fn verified_file(&self, app_id: u32) -> PathBuf {
        self.user().join("Verified").join(format!("{app_id}.toml"))
    }

    /// `User\Builds\<app id>.toml`: the files of a Steam game's build seen last (`crate::games::update::Seen`).
    pub fn build_file(&self, app_id: u32) -> PathBuf {
        self.user().join("Builds").join(format!("{app_id}.toml"))
    }

    /// `User\Backups.toml`: where the backups made went ([`backups::Backups`]).
    pub fn backups_file(&self) -> PathBuf {
        self.user().join("Backups.toml")
    }

    /// `User\Moves\`: the moves of games to other drives that aren't over (`crate::mover`).
    pub fn moves(&self) -> PathBuf {
        self.user().join("Moves")
    }

    /// Creates the folders that are missing.
    pub fn create_folders(&self) -> Result<()> {
        files::create_dirs([self.user(), self.themes(), self.logs(), self.plugins()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_its_folders() {
        let dir = tempfile::tempdir().unwrap();
        let data = UserData { dir: dir.path().to_owned() };
        data.create_folders().unwrap();
        for sub in ["User", "User/Themes", "Logs", "Plugins"] {
            assert!(dir.path().join(sub).is_dir(), "{sub}");
        }
        assert!(data.settings_file().starts_with(data.user()));
    }
}
