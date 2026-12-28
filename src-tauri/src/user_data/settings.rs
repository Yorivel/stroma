//! `%APPDATA%\Stroma\User\Settings.toml`: Stroma's own settings, readable and editable by hand, so treated as the user's
//! work (VS Code's settings.json): it holds only the settings set, a missing key is its default. [`Settings::load`]
//! takes what it can, a value that doesn't fit only falls back to its own default; [`Settings::save_changes`] changes
//! just the settings that changed, in place, so the user's own comments and lines stay (a setting put back to its
//! default loses its line), and never writes over a file it can't read. [`watch`] notices the file changing while
//! Stroma runs (edited by hand), and [`Settings::reload`] reads it again.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{io, Error, Result};
use crate::files::{missing_ok, push_comment, write_atomic, write_toml, Document};
use crate::user_data::placement;

/// Stroma's settings. Every field has a default, so a missing file or a missing key just means the default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
#[allow(clippy::struct_excessive_bools)] // (each its own setting, on or off)
pub struct Settings {
    /// Notices the user chose not to see again (their ids, e.g. "drive-root").
    pub dismissed_notices: Vec<String>,
    /// What the editor area shows at start-up when no tab was left open (VS Code's `workbench.startupEditor`).
    pub startup_editor: StartupEditor,
    /// How the Home page shows the games.
    pub home_view: HomeView,
    /// The order of the games on the Home page.
    pub home_order: HomeOrder,
    /// The colour theme (VS Code's `workbench.colorTheme`).
    pub color_theme: ColorTheme,
    /// How Stroma looks for updates (VS Code's `update.mode`).
    pub update_mode: UpdateMode,
    /// The release notes open after an update to a new major or minor version (VS Code's `update.showReleaseNotes`).
    pub update_show_release_notes: bool,
    /// A reminder to update once this version is two months old (VS Code's `update.showOutdatedBuildReminder`).
    pub update_show_outdated_build_reminder: bool,
    /// The update button in the title bar (VS Code's `update.titleBar`).
    pub update_title_bar: bool,
    /// Where the toasts and the notification centre show (VS Code's `workbench.notifications.position`).
    pub notifications_position: NotificationsPosition,
    /// A mod list's changes are saved as they are made (VS Code's `files.autoSave`, for mod lists).
    pub auto_save_mod_lists: bool,
    /// A mod just installed is on in the profile it was installed in.
    pub enable_new_mods: bool,
    /// The mods' updates are looked for by themselves (VS Code's `extensions.autoCheckUpdates`).
    pub check_mod_updates: bool,
    /// What the Recycle Bin doesn't take is asked about before it is deleted for good (`files::allow_for_good`).
    pub confirm_permanent_delete: bool,
    /// The window is locked while a game runs (`GameRunning.svelte`).
    pub lock_while_running: bool,
    /// A notice on the screen while a game started outside Stroma plays its mods (`notice.rs`).
    pub game_notice: bool,
    /// On a game's tab the status bar takes the colour of its artwork (`tint.ts`).
    pub status_bar_game_color: bool,
    /// The level Stroma logs at from its start (VS Code's default log level: the Output view's gear, "Set As Default").
    pub log_level: LogLevel,
    /// The settings Settings.toml sets (even to their default, by hand): VS Code's "modified" ones. The others are
    /// their defaults and have no line in the file. Not a setting itself.
    #[serde(skip)]
    pub set: BTreeSet<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dismissed_notices: Vec::new(),
            startup_editor: StartupEditor::default(),
            home_view: HomeView::default(),
            home_order: HomeOrder::default(),
            color_theme: ColorTheme::default(),
            update_mode: UpdateMode::default(),
            update_show_release_notes: true,
            update_show_outdated_build_reminder: true,
            update_title_bar: true,
            notifications_position: NotificationsPosition::default(),
            auto_save_mod_lists: false,
            enable_new_mods: true,
            check_mod_updates: false,
            confirm_permanent_delete: true,
            lock_while_running: true,
            game_notice: true,
            status_bar_game_color: true,
            log_level: LogLevel::default(),
            set: BTreeSet::new(),
        }
    }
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
    /// The Home page (`welcome-page`: its name until 0.9, when VS Code's Welcome page was here).
    #[default]
    #[serde(alias = "welcome-page")]
    Home,
    /// Nothing: the empty editor area.
    None,
}

/// How the Home page shows the games (its View menu).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HomeView {
    /// Wide pictures, the first game's a large one.
    #[default]
    Banners,
    /// Upright boxes side by side.
    Covers,
    /// Rows.
    List,
}

/// The order of the games on the Home page (its View menu).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HomeOrder {
    /// Last played first.
    #[default]
    Recent,
    /// By name.
    Alphabetical,
    /// As the user dragged them (State.toml `home-order`).
    Custom,
}

/// How Stroma looks for updates (VS Code's `update.mode`, with its values and default).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpdateMode {
    /// No updates.
    None,
    /// Only when asked (Check for Updates...).
    Manual,
    /// Once, shortly after start-up.
    Start,
    /// Shortly after start-up, then every hour.
    #[default]
    Default,
}

/// Where notifications show (VS Code's `workbench.notifications.position`, with its values and default).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotificationsPosition {
    /// The bottom right corner, the bell at the status bar's right end.
    #[default]
    BottomRight,
    /// The bottom left corner, the bell at the status bar's left end.
    BottomLeft,
    /// The top right corner, the bell in the title bar.
    TopRight,
}

/// How much Stroma logs (VS Code's log levels, with its words and default: `Info`, `Debug` in debug builds as
/// `logging::START`). Lines of a level below it aren't logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LogLevel {
    /// Everything.
    Trace,
    /// Debug lines and up.
    Debug,
    /// Info lines and up.
    Info,
    /// Warnings and errors.
    Warning,
    /// Errors only.
    Error,
    /// Nothing.
    Off,
}

impl Default for LogLevel {
    fn default() -> Self {
        if cfg!(debug_assertions) {
            Self::Debug
        } else {
            Self::Info
        }
    }
}

impl LogLevel {
    /// Every level, in the gear menu's order.
    pub const ALL: [Self; 6] = [Self::Trace, Self::Debug, Self::Info, Self::Warning, Self::Error, Self::Off];

    /// The `log` crate's filter for it.
    pub fn filter(self) -> log::LevelFilter {
        match self {
            Self::Trace => log::LevelFilter::Trace,
            Self::Debug => log::LevelFilter::Debug,
            Self::Info => log::LevelFilter::Info,
            Self::Warning => log::LevelFilter::Warn,
            Self::Error => log::LevelFilter::Error,
            Self::Off => log::LevelFilter::Off,
        }
    }
}

/// One setting, as the Settings page shows it and Settings.toml's note describes it. Every field of [`Settings`] has
/// one in [`LIST`] (a test checks); its default comes from [`Settings::default`]. Plugins' settings will join the same
/// list (#12).
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingInfo {
    /// The key in Settings.toml, also the setting's id ("color-theme").
    pub key: &'static str,
    /// The group it belongs to, shown before its title as VS Code does ("Workbench: Color Theme").
    pub category: &'static str,
    /// Its name on the page.
    pub title: &'static str,
    /// What it does, one sentence.
    pub description: &'static str,
    /// What kind of value it takes.
    pub kind: Kind,
    /// Where in the app it is also set, for the file's note ("" if only here and in the file).
    pub set_by: &'static str,
}

/// The kinds of value a setting takes (each its own row on the page).
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Kind {
    /// One of a few values: a dropdown.
    Choice {
        /// The values, in the dropdown's order.
        choices: &'static [Choice],
    },
    /// On or off: a checkbox before the description (VS Code's boolean settings).
    Bool,
    /// The ids of notices the user chose not to see again: a list of their titles, each with "Show Again".
    Notices {
        /// Every notice, for the titles.
        notices: &'static [placement::NoticeInfo],
    },
}

/// A value of a [`Kind::Choice`] setting.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Choice {
    /// As written in Settings.toml.
    pub value: &'static str,
    /// Its name in the dropdown.
    pub label: &'static str,
    /// What it does, shown under the dropdown's list for the highlighted value ("" for none, as VS Code's themes).
    pub description: &'static str,
}

/// Every setting, in the page's order.
pub const LIST: &[SettingInfo] = &[
    SettingInfo {
        key: "color-theme",
        category: "Workbench",
        title: "Color Theme",
        description: "Specifies the color theme used in the workbench.",
        kind: Kind::Choice {
            choices: &[
                Choice { value: "dark-plus", label: "Dark+", description: "" },
                Choice { value: "light-plus", label: "Light+", description: "" },
                Choice { value: "dark-hc", label: "Dark High Contrast", description: "" },
                Choice { value: "light-hc", label: "Light High Contrast", description: "" },
            ],
        },
        set_by: "The command palette's \"Preferences: Color Theme\" sets it.",
    },
    SettingInfo {
        key: "startup-editor",
        category: "Workbench",
        title: "Startup Editor",
        description: "Controls which editor is shown at startup, if none are restored from the previous session.",
        kind: Kind::Choice {
            choices: &[
                Choice {
                    value: "none",
                    label: "none",
                    description: "Start without a tab (Home shows until one opens).",
                },
                Choice {
                    value: "home",
                    label: "home",
                    description: "Open the Home page, with the games Stroma manages.",
                },
            ],
        },
        set_by: "",
    },
    SettingInfo {
        key: "home-view",
        category: "Home",
        title: "View",
        description: "Controls how the Home page shows the games.",
        kind: Kind::Choice {
            choices: &[
                Choice {
                    value: "banners",
                    label: "banners",
                    description: "Wide pictures, the first game's a large one.",
                },
                Choice { value: "covers", label: "covers", description: "Covers side by side." },
                Choice { value: "list", label: "list", description: "One row for each game." },
            ],
        },
        set_by: "The Home page's View button sets it.",
    },
    SettingInfo {
        key: "home-order",
        category: "Home",
        title: "Order",
        description: "Controls the order of the games on the Home page.",
        kind: Kind::Choice {
            choices: &[
                Choice { value: "recent", label: "recent", description: "The game played last comes first." },
                Choice { value: "alphabetical", label: "alphabetical", description: "By name." },
                Choice { value: "custom", label: "custom", description: "As you dragged them on the Home page." },
            ],
        },
        set_by: "The Home page's View button sets it, and dragging a game there.",
    },
    SettingInfo {
        key: "notifications-position",
        category: "Workbench › Notifications",
        title: "Position",
        description: "Controls the position of the notification toasts and notification center.",
        kind: Kind::Choice {
            choices: &[
                Choice {
                    value: "bottom-right",
                    label: "bottom-right",
                    description: "Show notifications in the bottom right corner.",
                },
                Choice {
                    value: "bottom-left",
                    label: "bottom-left",
                    description: "Show notifications in the bottom left corner.",
                },
                Choice {
                    value: "top-right",
                    label: "top-right",
                    description: "Show notifications in the top right corner, similar to OS-level notifications.",
                },
            ],
        },
        set_by: "The notification centre's \"Configure Notifications Position...\" sets it.",
    },
    SettingInfo {
        key: "update-mode",
        category: "Update",
        title: "Mode",
        description: "Configure whether you receive automatic updates. The updates are fetched from GitHub and \
                      downloaded in the background; restart Stroma to apply one.",
        kind: Kind::Choice {
            choices: &[
                Choice { value: "none", label: "none", description: "Disable updates." },
                Choice {
                    value: "manual",
                    label: "manual",
                    description: "Disable automatic background update checks. Updates will be available if you \
                                  manually check for updates.",
                },
                Choice {
                    value: "start",
                    label: "start",
                    description: "Check for updates only on startup. Disable automatic background update checks.",
                },
                Choice {
                    value: "default",
                    label: "default",
                    description: "Enable automatic update checks. Stroma will check for updates automatically and \
                                  periodically.",
                },
            ],
        },
        set_by: "",
    },
    SettingInfo {
        key: "update-show-release-notes",
        category: "Update",
        title: "Show Release Notes",
        description: "Show Release Notes after an update.",
        kind: Kind::Bool,
        set_by: "",
    },
    SettingInfo {
        key: "update-show-outdated-build-reminder",
        category: "Update",
        title: "Show Outdated Build Reminder",
        description: "Show a reminder to update once this version of Stroma is two months old. The reminder is shown \
                      at most once a month.",
        kind: Kind::Bool,
        set_by: "",
    },
    SettingInfo {
        key: "update-title-bar",
        category: "Update",
        title: "Title Bar",
        description: "Show the update indicator in the title bar.",
        kind: Kind::Bool,
        set_by: "",
    },
    SettingInfo {
        key: "auto-save-mod-lists",
        category: "Mods",
        title: "Auto Save",
        description:
            "Saves every change to a mod list at once. When off, a dot on its tab shows changes that aren't saved \
                      yet: Ctrl+S saves them, and so does launching the game.",
        kind: Kind::Bool,
        set_by: "File > Auto Save Mod Lists turns it on and off.",
    },
    SettingInfo {
        key: "enable-new-mods",
        category: "Mods",
        title: "Turn On New Mods",
        description: "Turns a mod you install on in the profile you install it in. In the others it starts off.",
        kind: Kind::Bool,
        set_by: "",
    },
    SettingInfo {
        key: "check-mod-updates",
        category: "Mods",
        title: "Check for Updates",
        description: "Looks for updates of every game's mods once a day while Stroma is open, and says when there are \
                      new ones. Never while a game runs.",
        kind: Kind::Bool,
        set_by: "",
    },
    SettingInfo {
        key: "confirm-permanent-delete",
        category: "Files",
        title: "Confirm Permanent Delete",
        description:
            "Asks before something the Recycle Bin doesn't take (it is turned off, or too small) is deleted for good. \
                      When off, it is deleted without this second question. Saves and whole games are always asked about.",
        kind: Kind::Bool,
        set_by: "\"Do not ask me again\" on that question turns it off.",
    },
    SettingInfo {
        key: "lock-while-running",
        category: "Games",
        title: "Lock While Running",
        description:
            "Locks the window while a game runs. A running game takes changes only at its next start, and can \
                      fail when a mod it is using is removed or updated.",
        kind: Kind::Bool,
        set_by: "\"Don't Lock Again\" on the lock turns it off.",
    },
    SettingInfo {
        key: "game-notice",
        category: "Games",
        title: "Notice",
        description: "Shows a notice in the screen's bottom right corner when a game started outside Stroma plays its \
                      mods. It never shows over the game.",
        kind: Kind::Bool,
        set_by: "\"Don't Show Again\" on the notice turns it off.",
    },
    SettingInfo {
        key: "status-bar-game-color",
        category: "Games",
        title: "Status Bar Color",
        description: "Gives the status bar a soft color from the game's artwork while one of the game's tabs is open. \
                      The high contrast themes keep their own.",
        kind: Kind::Bool,
        set_by: "The status bar's right-click menu turns it on and off.",
    },
    SettingInfo {
        key: "log-level",
        category: "Developer",
        title: "Log Level",
        description:
            "The log level Stroma starts with. The Output view's \"Set Log Level...\" changes it until Stroma \
                      closes.",
        kind: Kind::Choice {
            choices: &[
                Choice { value: "trace", label: "Trace", description: "" },
                Choice { value: "debug", label: "Debug", description: "" },
                Choice { value: "info", label: "Info", description: "" },
                Choice { value: "warning", label: "Warning", description: "" },
                Choice { value: "error", label: "Error", description: "" },
                Choice { value: "off", label: "Off", description: "" },
            ],
        },
        set_by: "The Output view's \"Set Log Level...\" > \"Set As Default\" sets it.",
    },
    SettingInfo {
        key: "dismissed-notices",
        category: "Workbench",
        title: "Dismissed Notices",
        description: "Notices you chose not to see again (\"Don't Show Again\").",
        kind: Kind::Notices { notices: &placement::NOTICES },
        set_by: "",
    },
];

impl SettingInfo {
    /// Its note in Settings.toml: what it does, the values that work (the default marked), where the app sets it.
    fn note(&self, default: Option<&toml::Value>) -> String {
        let mut note = String::from(self.description);
        match self.kind {
            Kind::Choice { choices } => {
                for choice in choices {
                    let is_default = default.and_then(toml::Value::as_str) == Some(choice.value);
                    let what = if choice.description.is_empty() { choice.label } else { choice.description };
                    note.push_str(
                        &["\n  \"", choice.value, "\"", if is_default { " (the default)" } else { "" }, ": ", what]
                            .concat(),
                    );
                }
            }
            Kind::Bool => {
                let default = default.and_then(toml::Value::as_bool).unwrap_or_default();
                note.push_str(if default {
                    "\n  true (the default) or false"
                } else {
                    "\n  true or false (the default)"
                });
            }
            Kind::Notices { notices } => {
                note.push_str("\nBy id; delete an id to see its notice again. Ids: ");
                note.push_str(&notices.iter().map(|n| n.id).collect::<Vec<_>>().join(", "));
                note.push('.');
            }
        }
        if !self.set_by.is_empty() {
            note.push('\n');
            note.push_str(self.set_by);
        }
        note
    }
}

impl Document for Settings {
    const HEADER: &'static str =
        "Stroma's settings: the ones you set (the Settings page, Ctrl+, lists them all with their
defaults). You can edit this file by hand; Stroma applies it at once. A setting changed in the
app changes only its own line here; one put back to its default loses its line and the
comment above it. Your other comments and lines stay. A missing key means its default; a value that doesn't fit is
reported and means its default too.";

    fn notes() -> Vec<(&'static str, String)> {
        let defaults = defaults_table();
        LIST.iter().map(|setting| (setting.key, setting.note(defaults.get(setting.key)))).collect()
    }

    /// Only the settings set, as VS Code's settings.json (a missing file is written so: a header and nothing set).
    fn write(&self, path: &Path) -> Result<()> {
        let mut table = table_of(self, path)?;
        table.retain(|key, _| self.set.contains(key));
        let notes = Self::notes();
        let notes: Vec<(&str, &str)> = notes.iter().map(|(key, note)| (*key, note.as_str())).collect();
        write_toml(path, &table, Self::HEADER, &notes)
    }
}

impl Settings {
    /// These settings with one changed: `key` set to `value`, as Settings.toml would have it (the Settings page's
    /// rows send what they show). Its default resets it: no longer set (VS Code's Settings editor does the same with a
    /// value chosen back to its default). A key that isn't a setting, or a value it doesn't take, is an error.
    pub fn with(&self, key: &str, value: toml::Value) -> Result<Self> {
        let mut table = table_of(self, Path::new("Settings.toml"))?;
        if !table.contains_key(key) {
            return Err(Error::not_found("setting", key));
        }
        let reset = defaults_table().get(key) == Some(&value);
        table.insert(key.to_owned(), value);
        let mut changed: Self =
            table.try_into().map_err(|_| Error::refused("setting", key, "it doesn't take that value"))?;
        changed.set.clone_from(&self.set);
        if reset {
            changed.set.remove(key);
        } else {
            changed.set.insert(key.to_owned());
        }
        Ok(changed)
    }

    /// Reads Settings.toml: each setting from the file if its value fits, else its default; with what didn't fit,
    /// one line each for the user. A missing file means the defaults; one that isn't TOML at all means the defaults
    /// and one line saying where its mistake is ([`Self::save_changes`] then leaves it alone).
    pub fn load(path: &Path) -> (Self, Vec<String>) {
        Self::read_over(path, &Self::default(), "the default settings are used")
    }

    /// Reads Settings.toml again after it changed while Stroma runs: as [`Self::load`], except that a file that can't
    /// be read or isn't TOML (mid-edit, perhaps) leaves the settings as they are (`current`), with one line saying so.
    pub fn reload(path: &Path, current: &Self) -> (Self, Vec<String>) {
        Self::read_over(path, current, "the settings stay as they were")
    }

    /// [`Self::load`] / [`Self::reload`]: `unreadable` is what an unreadable or broken file leaves (`what_then` says
    /// it to the user).
    fn read_over(path: &Path, unreadable: &Self, what_then: &str) -> (Self, Vec<String>) {
        let text = match missing_ok(std::fs::read_to_string(path)) {
            Ok(Some(text)) => text,
            Ok(None) => return (Self::default(), Vec::new()),
            Err(e) => return (unreadable.clone(), vec![format!("Settings.toml can't be read ({e}): {what_then}.")]),
        };
        let file: toml::Table = match text.parse() {
            Ok(table) => table,
            Err(e) => {
                let problem = format!(
                    "Settings.toml has a mistake{} ({}): {what_then}, and Stroma won't change the file until it is fixed.",
                    line_of(&text, e.span()),
                    e.message()
                );
                return (unreadable.clone(), vec![problem]);
            }
        };
        let mut good = defaults_table();
        let mut set = BTreeSet::new();
        let mut problems = Vec::new();
        for (key, value) in file {
            if !good.contains_key(&key) {
                log::info!("Settings.toml: no setting \"{key}\" (left in the file as it is)");
                continue;
            }
            let mut trial = good.clone();
            trial.insert(key.clone(), value.clone());
            match trial.try_into::<Self>() {
                Ok(_) => {
                    good.insert(key.clone(), value);
                    set.insert(key);
                }
                Err(e) => problems.push(format!(
                    "Settings.toml: {key} = {value} doesn't work ({}): its default is used.",
                    e.message()
                )),
            }
        }
        (Self { set, ..good.try_into().unwrap_or_default() }, problems)
    }

    /// Writes what changed from `before` to `self` into Settings.toml: only those settings' values, in place (their
    /// comments stay); a setting the file lacks is added with its note, one no longer set loses its line. A missing
    /// file is written as [`Document::write`] does. A file that isn't TOML is left alone: [`Error::Broken`].
    pub fn save_changes(&self, before: &Self, path: &Path) -> Result<()> {
        let Some(text) = missing_ok(std::fs::read_to_string(path)).map_err(io("read", path))? else {
            return self.write(path);
        };
        let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| Error::Broken {
            path: path.to_owned(),
            // ("on line 6: ...", as the start-up notice names it)
            message: [line_of(&text, e.span()).trim(), e.message()].join(": ").trim_start_matches(": ").to_owned(),
        })?;
        let (now, was) = (table_of(self, path)?, table_of(before, path)?);
        for (key, value) in &now {
            if !self.set.contains(key) {
                // (reset: its line goes, as VS Code's reset takes it out of settings.json; a line that didn't fit and
                // wasn't set stays for the user to fix)
                if before.set.contains(key) {
                    doc.remove(key);
                }
                continue;
            }
            let present = doc.contains_key(key);
            if present && was.get(key) == Some(value) && before.set.contains(key) {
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
                // (a blank line before its note, unless it is the file's first line)
                let mut comment = String::from(if doc.to_string().trim().is_empty() { "" } else { "\n" });
                doc.insert(key, item);
                if let (Some(mut k), Some((_, note))) =
                    (doc.key_mut(key), Self::notes().into_iter().find(|(k, _)| k == key))
                {
                    push_comment(&mut comment, &note, "");
                    k.leaf_decor_mut().set_prefix(comment);
                }
            }
        }
        write_atomic(path, doc.to_string().as_bytes())
    }
}

/// How long file events are gathered before a watched file is read again: editors save in several steps (VS Code's
/// own settings reload waits 50 ms the same way, configuration.ts' reloadConfigurationScheduler).
const GATHER: Duration = Duration::from_millis(50);

/// What [`watch`] answers: the watch, which ends when it is dropped.
pub type Watch = notify_debouncer_mini::Debouncer<notify_debouncer_mini::notify::RecommendedWatcher>;

/// Watches a file Stroma reads while it runs (Settings.toml, Keybindings.toml) at `path` (through its folder:
/// Stroma's own saves replace the file) and calls `changed` after each change, Stroma's own included (reading it
/// again then finds nothing new).
pub fn watch(path: &Path, changed: impl Fn() + Send + 'static) -> notify_debouncer_mini::notify::Result<Watch> {
    use notify_debouncer_mini::notify::RecursiveMode;
    let name = path.file_name().map(std::ffi::OsStr::to_owned);
    let shown = path.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    let mut debouncer =
        notify_debouncer_mini::new_debouncer(GATHER, move |events: notify_debouncer_mini::DebounceEventResult| {
            use notify_debouncer_mini::DebouncedEventBatch::{Events, Rescan};
            match events {
                Ok(Events(events)) if events.iter().any(|e| e.path.file_name() == name.as_deref()) => changed(),
                // (the watcher missed events: read it again in case)
                Ok(Rescan) => changed(),
                Ok(_) => {}
                Err(e) => log::warn!("watching {shown}: {e}"),
            }
        })?;
    if let Some(folder) = path.parent() {
        debouncer.watcher().watch(folder, RecursiveMode::NonRecursive)?;
    }
    Ok(debouncer)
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
pub(crate) fn line_of(text: &str, span: Option<std::ops::Range<usize>>) -> String {
    span.map_or_else(String::new, |s| format!(" on line {}", text[..s.start.min(text.len())].lines().count().max(1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_broken_and_saved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Settings.toml");
        assert_eq!(Settings::load(&path).0, Settings::default());

        let settings = Settings::default()
            .with("dismissed-notices", toml::Value::Array(vec!["drive-root".into()]))
            .and_then(|s| s.with("startup-editor", "none".into()))
            .unwrap();
        settings.write(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# Stroma's settings:"));
        assert!(text.contains("# Notices you chose not to see again"));
        assert!(text.contains("startup-editor = \"none\""), "{text}");
        // only what is set
        assert!(!text.contains("color-theme"), "{text}");
        assert_eq!(Settings::load(&path).0, settings);

        std::fs::write(&path, "dismissed-notices = 5").unwrap();
        assert_eq!(Settings::load(&path).0, Settings::default());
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
        // a setting the file lacks isn't added unless it is set; then it comes with its note
        assert!(!written.contains("dismissed-notices"), "{written}");
        let (before, _) = Settings::load(&path);
        let after = before.with("dismissed-notices", toml::Value::Array(vec!["desktop".into()])).unwrap();
        after.save_changes(&before, &path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains("# Notices you chose not to see again"), "{written}");
        assert!(written.contains("dismissed-notices = [\"desktop\"]"), "{written}");
    }

    #[test]
    fn set_means_in_the_file_and_a_reset_takes_the_line_out() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Settings.toml");
        // set by hand to its default: still set (VS Code's "modified")
        std::fs::write(&path, "# mine\ncolor-theme = \"dark-plus\"\nstartup-editor = \"none\"\nmy-own = 1\n").unwrap();
        let (before, _) = Settings::load(&path);
        assert_eq!(before.set.iter().map(String::as_str).collect::<Vec<_>>(), ["color-theme", "startup-editor"]);
        let after = before.with("startup-editor", "home".into()).unwrap();
        assert!(!after.set.contains("startup-editor"));
        after.save_changes(&before, &path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\ncolor-theme = \"dark-plus\"\nmy-own = 1\n");
        // emptied, then one set again: its note on the first line
        std::fs::write(&path, "").unwrap();
        let (before, _) = Settings::load(&path);
        before.with("startup-editor", "none".into()).unwrap().save_changes(&before, &path).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("# Controls which editor"));
        // a value that didn't fit isn't set, and its line stays for the user to fix
        std::fs::write(&path, "color-theme = \"monokai\"\n").unwrap();
        let (before, _) = Settings::load(&path);
        assert!(before.set.is_empty());
        let after = before.with("startup-editor", "none".into()).unwrap();
        after.save_changes(&before, &path).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("color-theme = \"monokai\"\n"));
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
        let after = settings.with("color-theme", "light-plus".into()).unwrap();
        assert!(matches!(after.save_changes(&settings, &path), Err(Error::Broken { .. })));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        // a missing file is written with its header and what is set
        std::fs::remove_file(&path).unwrap();
        after.save_changes(&settings, &path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.starts_with("# Stroma's settings:"), "{written}");
        assert!(written.contains("color-theme = \"light-plus\""), "{written}");
    }

    #[test]
    fn a_reload_keeps_the_settings_over_a_broken_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Settings.toml");
        let current = Settings::default().with("color-theme", "light-plus".into()).unwrap();
        std::fs::write(&path, "color-theme = ").unwrap();
        let (settings, problems) = Settings::reload(&path, &current);
        assert_eq!(settings, current);
        assert!(problems[0].contains("stay as they were"), "{}", problems[0]);
        std::fs::write(&path, "color-theme = \"dark-hc\"").unwrap();
        assert_eq!(Settings::reload(&path, &current).0.color_theme, ColorTheme::DarkHc);
    }

    #[test]
    fn the_watch_sees_a_hand_edit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Settings.toml");
        std::fs::write(&path, "").unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        let _watch = watch(&path, move || sender.send(()).unwrap_or_default()).unwrap();
        std::fs::write(dir.path().join("Other.toml"), "x = 1").unwrap();
        std::fs::write(&path, "color-theme = \"light-plus\"").unwrap();
        assert!(receiver.recv_timeout(Duration::from_secs(5)).is_ok(), "no change seen");
    }

    #[test]
    fn with_changes_one_setting_or_refuses() {
        let settings = Settings::default();
        let light = settings.with("color-theme", "light-plus".into()).unwrap();
        assert_eq!(light.color_theme, ColorTheme::LightPlus);
        assert!(light.set.contains("color-theme"));
        // its default: reset, no longer set
        assert_eq!(light.with("color-theme", "dark-plus".into()).unwrap(), settings);
        assert!(matches!(settings.with("color-theme", "monokai".into()), Err(Error::Refused { .. })));
        assert!(matches!(settings.with("colour", "x".into()), Err(Error::NotFound { .. })));
        let notices = toml::Value::Array(vec!["desktop".into()]);
        assert_eq!(settings.with("dismissed-notices", notices).unwrap().dismissed_notices, ["desktop"]);
    }

    #[test]
    fn every_setting_is_listed_once_with_its_values() {
        let defaults = defaults_table();
        let keys: Vec<&str> = LIST.iter().map(|s| s.key).collect();
        let mut fields: Vec<&str> = defaults.keys().map(String::as_str).collect();
        let mut listed = keys.clone();
        fields.sort_unstable();
        listed.sort_unstable();
        listed.dedup();
        assert_eq!(listed.len(), keys.len(), "a key is listed twice");
        assert_eq!(fields, listed, "Settings' fields and LIST differ");
        for setting in LIST {
            if let Kind::Choice { choices } = setting.kind {
                // every choice is a value the setting takes, and the default is one of them
                for choice in choices {
                    let mut table = defaults.clone();
                    table.insert(setting.key.into(), choice.value.into());
                    assert!(table.try_into::<Settings>().is_ok(), "{} = {} doesn't load", setting.key, choice.value);
                }
                let default = defaults[setting.key].as_str();
                assert!(choices.iter().any(|c| Some(c.value) == default), "{}'s default isn't a choice", setting.key);
            }
        }
    }

    #[test]
    fn the_notes_name_the_values_and_the_default() {
        let notes = Settings::notes();
        let theme = &notes.iter().find(|(k, _)| *k == "color-theme").unwrap().1;
        assert!(theme.contains("\"dark-plus\" (the default): Dark+"), "{theme}");
        let notices = &notes.iter().find(|(k, _)| *k == "dismissed-notices").unwrap().1;
        for id in placement::NOTICES.map(|n| n.id) {
            assert!(notices.contains(id), "{id} is missing from the dismissed-notices note");
        }
    }
}
