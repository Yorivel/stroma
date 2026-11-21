//! `Stroma\System\Settings.toml`: Stroma's own settings, readable and editable by hand, so treated as the user's
//! work (VS Code's settings.json): [`Settings::load`] takes what it can, a value that doesn't fit only falls back to
//! its own default; [`Settings::save_changes`] changes just the settings that changed, in place, so the user's own
//! comments and lines stay, and never writes over a file it can't read.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{io, Error, Result};
use crate::files::{missing_ok, push_comment, write_atomic, Document};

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
        "Stroma's settings. You can edit this file by hand; Stroma reads it at start-up. A setting changed
in the app changes only its own line here: your comments and other lines stay. A missing key
means its default; a value that doesn't fit is reported and means its default too.";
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

impl Settings {
    /// Reads Settings.toml: each setting from the file if its value fits, else its default; with what didn't fit,
    /// one line each for the user. A missing file means the defaults; one that isn't TOML at all means the defaults
    /// and one line saying where its mistake is ([`Self::save_changes`] then leaves it alone).
    pub fn load(path: &Path) -> (Self, Vec<String>) {
        let text = match missing_ok(std::fs::read_to_string(path)) {
            Ok(Some(text)) => text,
            Ok(None) => return (Self::default(), Vec::new()),
            Err(e) => {
                return (
                    Self::default(),
                    vec![format!("Settings.toml can't be read ({e}): the default settings are used.")],
                )
            }
        };
        let file: toml::Table = match text.parse() {
            Ok(table) => table,
            Err(e) => {
                let problem = format!(
                    "Settings.toml has a mistake{} ({}): the default settings are used, and Stroma won't change the file until it is fixed.",
                    line_of(&text, e.span()),
                    e.message()
                );
                return (Self::default(), vec![problem]);
            }
        };
        let mut good = defaults_table();
        let mut problems = Vec::new();
        for (key, value) in file {
            if !good.contains_key(&key) {
                log::info!("Settings.toml: no setting \"{key}\" (left in the file as it is)");
                continue;
            }
            let mut trial = good.clone();
            trial.insert(key.clone(), value.clone());
            match trial.try_into::<Self>() {
                Ok(_) => good.insert(key, value),
                Err(e) => {
                    problems.push(format!(
                        "Settings.toml: {key} = {value} doesn't work ({}): its default is used.",
                        e.message()
                    ));
                    None
                }
            };
        }
        (good.try_into().unwrap_or_default(), problems)
    }

    /// Writes what changed from `before` to `self` into Settings.toml: only those settings' values, in place (their
    /// comments stay); a setting the file lacks is added with its note. A missing file is written whole, with every
    /// note. A file that isn't TOML is left alone: [`Error::Broken`].
    pub fn save_changes(&self, before: &Self, path: &Path) -> Result<()> {
        let Some(text) = missing_ok(std::fs::read_to_string(path)).map_err(io("reading", path))? else {
            return self.write(path);
        };
        let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| Error::Broken {
            path: path.to_owned(),
            // ("on line 6: ...", as the start-up notice names it)
            message: [line_of(&text, e.span()).trim(), e.message()].join(": ").trim_start_matches(": ").to_owned(),
        })?;
        let (now, was) = (table_of(self, path)?, table_of(before, path)?);
        for (key, value) in &now {
            let present = doc.contains_key(key);
            if present && was.get(key) == Some(value) {
                continue; // (unchanged: the file's own text stays, even if it was edited since)
            }
            let item = edit_item(key, value, path)?;
            if present {
                // (only the value: the comments around it stay)
                match (doc[key.as_str()].as_value_mut(), item.as_value()) {
                    (Some(old), Some(new)) => {
                        let decor = old.decor().clone();
                        *old = new.clone();
                        *old.decor_mut() = decor;
                    }
                    _ => doc[key.as_str()] = item,
                }
            } else {
                doc.insert(key, item);
                if let (Some(mut k), Some((_, note))) = (doc.key_mut(key), Self::NOTES.iter().find(|(k, _)| k == key)) {
                    let mut comment = String::from(
                        "
",
                    );
                    push_comment(&mut comment, note, "");
                    k.leaf_decor_mut().set_prefix(comment);
                }
            }
        }
        write_atomic(path, doc.to_string().as_bytes())
    }
}

/// The settings' defaults as a TOML table (what a file's values are tried against).
fn defaults_table() -> toml::Table {
    toml::Table::try_from(Settings::default()).unwrap_or_default()
}

/// `settings` as a TOML table.
fn table_of(settings: &Settings, path: &Path) -> Result<toml::Table> {
    toml::Table::try_from(settings).map_err(|e| Error::Serialize { path: path.to_owned(), message: e.to_string() })
}

/// `key = value` as an item of an editable document.
fn edit_item(key: &str, value: &toml::Value, path: &Path) -> Result<toml_edit::Item> {
    let mut one = toml::Table::new();
    one.insert(key.to_owned(), value.clone());
    let text = toml::to_string(&one).map_err(|e| Error::Serialize { path: path.to_owned(), message: e.to_string() })?;
    let doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| Error::Serialize { path: path.to_owned(), message: e.to_string() })?;
    Ok(doc[key].clone())
}

/// " on line N" for a mistake at `span` in `text` (empty without one).
fn line_of(text: &str, span: Option<std::ops::Range<usize>>) -> String {
    span.map_or_else(String::new, |s| format!(" on line {}", text[..s.start.min(text.len())].lines().count().max(1)))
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
    fn a_value_that_doesnt_fit_only_resets_itself() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Settings.toml");
        std::fs::write(&path, "color-theme = \"monokai\"\nstartup-editor = \"none\"\nmy-own = 1\n").unwrap();
        let (settings, problems) = Settings::load(&path);
        assert_eq!(settings.startup_editor, StartupEditor::None);
        assert_eq!(settings.color_theme, ColorTheme::DarkPlus);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("color-theme = \"monokai\""), "{}", problems[0]);
    }

    #[test]
    fn a_change_keeps_the_users_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Settings.toml");
        let text =
            "# my notes\ncolor-theme = \"light-plus\" # I like it light\nstartup-editor = \"none\"\nmy-own = 1\n";
        std::fs::write(&path, text).unwrap();
        let (before, _) = Settings::load(&path);
        // edited by hand meanwhile: the app's copy still has "none", and must not write it back
        std::fs::write(&path, text.replace("\"none\"", "\"welcome-page\"")).unwrap();
        let after = Settings { color_theme: ColorTheme::DarkHc, ..before.clone() };
        after.save_changes(&before, &path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.starts_with("# my notes\ncolor-theme = \"dark-hc\" # I like it light\n"), "{written}");
        assert!(written.contains("startup-editor = \"welcome-page\""), "{written}");
        assert!(written.contains("my-own = 1"), "{written}");
        // a setting the file lacks is added with its note
        assert!(written.contains("# Notices you chose not to see again"), "{written}");
        assert!(written.contains("dismissed-notices = []"), "{written}");
    }

    #[test]
    fn a_broken_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Settings.toml");
        let text = "startup-editor = \"none\"\ncolor-theme = \n";
        std::fs::write(&path, text).unwrap();
        let (settings, problems) = Settings::load(&path);
        assert_eq!(settings, Settings::default());
        assert!(problems[0].contains("on line 2"), "{}", problems[0]);
        let after = Settings { color_theme: ColorTheme::LightPlus, ..Settings::default() };
        assert!(matches!(after.save_changes(&settings, &path), Err(Error::Broken { .. })));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        // a missing file is written whole, with its notes
        std::fs::remove_file(&path).unwrap();
        after.save_changes(&settings, &path).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("# Stroma's settings."));
    }

    #[test]
    fn the_note_lists_every_notice_id() {
        let note = Settings::NOTES[0].1;
        for id in placement::IDS {
            assert!(note.contains(id), "{id} is missing from the dismissed-notices note");
        }
    }
}
