//! `Stroma\System\Settings.toml`: Stroma's own settings, readable and editable by hand. Read with
//! [`Document::read_or_default`]: a missing or broken file means the defaults.

use serde::{Deserialize, Serialize};

use crate::files::Document;

/// Stroma's settings. Every field has a default, so a missing file or a missing key just means the default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    /// Notices the user chose not to see again (their ids, e.g. "drive-root").
    pub dismissed_notices: Vec<String>,
    /// What the editor area shows at start-up when no tab was left open (VS Code's `workbench.startupEditor`).
    pub startup_editor: StartupEditor,
    /// The colour theme (VS Code's `workbench.colorTheme`).
    pub color_theme: ColorTheme,
}

/// Stroma's colour themes: VS Code's, their colours read from VS Code itself (`tools/themes/gen_themes.py`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ColorTheme {
    /// Dark+ (the default).
    #[default]
    DarkPlus,
    /// Light+.
    LightPlus,
    /// Dark High Contrast.
    DarkHc,
    /// Light High Contrast.
    LightHc,
}

/// What opens at start-up when no tab was left open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartupEditor {
    /// The Welcome page (VS Code's default).
    #[default]
    WelcomePage,
    /// Nothing: the empty editor area.
    None,
}

impl Document for Settings {
    const HEADER: &'static str =
        "Stroma's settings. You can edit this file while Stroma is closed; Stroma rewrites it when a
setting changes in the app (unknown keys are dropped then). A missing key means its default.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        (
            "dismissed-notices",
            "Notices you chose not to see again, by id. Delete an id to see its notice again.
Ids: drive-root, program-files, windows-folder, cloud-sync, desktop, downloads, temp, network-drive, inside-game.",
        ),
        (
            "startup-editor",
            "What opens at start-up when no tab was left open: \"welcome-page\" (the default) or \"none\".
The Welcome page's \"Show welcome page on startup\" sets it.",
        ),
        (
            "color-theme",
            "The colour theme: \"dark-plus\" (Dark+, the default), \"light-plus\" (Light+), \"dark-hc\" (Dark High
Contrast) or \"light-hc\" (Light High Contrast).
The command palette's \"Preferences: Color Theme\" sets it.",
        ),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::placement;

    #[test]
    fn missing_broken_and_saved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Settings.toml");
        assert_eq!(Settings::read_or_default(&path), Settings::default());

        let settings = Settings {
            dismissed_notices: vec!["drive-root".into()],
            startup_editor: StartupEditor::None,
            color_theme: ColorTheme::LightPlus,
        };
        settings.write(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# Stroma's settings."));
        assert!(text.contains("# Notices you chose not to see again"));
        assert!(text.contains("startup-editor = \"none\""), "{text}");
        assert_eq!(Settings::read_or_default(&path), settings);

        std::fs::write(&path, "dismissed-notices = 5").unwrap();
        assert_eq!(Settings::read_or_default(&path), Settings::default());
    }

    #[test]
    fn the_note_lists_every_notice_id() {
        let note = Settings::NOTES[0].1;
        for id in placement::IDS {
            assert!(note.contains(id), "{id} is missing from the dismissed-notices note");
        }
    }
}
