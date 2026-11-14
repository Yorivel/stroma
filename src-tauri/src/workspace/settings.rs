//! `Stroma\System\Settings.toml`: Stroma's own settings, readable and editable by hand.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::files;

/// Stroma's settings. Every field has a default, so a missing file or a missing key just means the default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    /// Notices the user chose not to see again (their ids, e.g. "drive-root").
    pub dismissed_notices: Vec<String>,
}

const HEADER: &str = "Stroma's settings. You can edit this file while Stroma is closed; Stroma rewrites it when a
setting changes in the app (unknown keys are dropped then). A missing key means its default.";

const NOTES: &[(&str, &str)] = &[(
    "dismissed-notices",
    "Notices you chose not to see again, by id. Delete an id to see its notice again.
Ids: drive-root, program-files, windows-folder, cloud-sync, desktop, downloads, temp, network-drive, inside-game.",
)];

impl Settings {
    /// Reads the settings. A missing file gives the defaults; a broken one too, after logging what is wrong (the
    /// file is left as it is until a setting changes, so a hand edit isn't lost silently).
    pub fn load(path: &Path) -> Self {
        match files::read_toml(path) {
            Ok(settings) => settings.unwrap_or_default(),
            Err(e) => {
                log::warn!("settings: using the defaults, {e}");
                Self::default()
            }
        }
    }

    /// Writes the settings, with comments for people who open the file.
    pub fn save(&self, path: &Path) -> Result<()> {
        files::write_toml(path, self, HEADER, NOTES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_broken_and_saved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Settings.toml");
        assert_eq!(Settings::load(&path), Settings::default());

        let settings = Settings { dismissed_notices: vec!["drive-root".into()] };
        settings.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# Stroma's settings."));
        assert!(text.contains("# Notices you chose not to see again"));
        assert_eq!(Settings::load(&path), settings);

        std::fs::write(&path, "dismissed-notices = 5").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }
}
