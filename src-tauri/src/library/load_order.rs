//! `Load order.toml`: one profile's order of mods and separators, and which mods are on. Mods lower in the list win
//! over mods above them (as in MO2: the list reads top to bottom, later overrides earlier).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::files;

/// The file's name inside a profile's folder.
pub const FILE: &str = "Load order.toml";

/// One line of the load order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Entry {
    /// A heading that groups the mods below it (until the next separator).
    Separator {
        /// Its label.
        separator: String,
    },
    /// A mod: the name of its folder in `Mods\`.
    Mod {
        /// The mod's folder name.
        #[serde(rename = "mod")]
        name: String,
        /// Whether the game gets it.
        enabled: bool,
    },
}

impl Entry {
    /// The mod's folder name, for a mod entry.
    pub fn mod_name(&self) -> Option<&str> {
        match self {
            Self::Mod { name, .. } => Some(name),
            Self::Separator { .. } => None,
        }
    }
}

/// A profile's load order, top to bottom.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadOrder {
    /// The lines, top to bottom.
    #[serde(default, rename = "entry")]
    pub entries: Vec<Entry>,
}

const HEADER: &str = "This profile's load order, top to bottom: mods lower in the list win over mods above them.
Each [[entry]] is a separator (a heading for the mods below it) or a mod: the name of its folder in Mods,
and whether the game gets it (enabled = true or false). You can edit this while Strata is closed: move
entries to reorder, flip enabled, add or rename separators.";

impl LoadOrder {
    /// Reads `Load order.toml` from a profile's folder; a missing file is an empty load order.
    pub fn load(profile_dir: &Path) -> Result<Self> {
        Ok(files::read_toml(&profile_dir.join(FILE))?.unwrap_or_default())
    }

    /// Writes `Load order.toml` into a profile's folder, with comments for people who open it.
    pub fn save(&self, profile_dir: &Path) -> Result<()> {
        files::write_toml(&profile_dir.join(FILE), self, HEADER, &[])
    }

    /// The position of a mod's entry.
    pub fn position_of_mod(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.mod_name().is_some_and(|n| n.eq_ignore_ascii_case(name)))
    }

    /// The position of a separator.
    pub fn position_of_separator(&self, label: &str) -> Option<usize> {
        self.entries.iter().position(|e| matches!(e, Entry::Separator { separator } if separator == label))
    }

    /// Turns a mod on or off.
    pub fn set_enabled(&mut self, name: &str, on: bool) -> Result<()> {
        let i = self.position_of_mod(name).ok_or_else(|| not_found("mod", name))?;
        if let Entry::Mod { enabled, .. } = &mut self.entries[i] {
            *enabled = on;
        }
        Ok(())
    }

    /// Moves the entry at `from` so it ends up at `to` (both positions in the list as it is now; `to` may be the
    /// length, meaning the end).
    pub fn move_entry(&mut self, from: usize, to: usize) -> Result<()> {
        let len = self.entries.len();
        if from >= len || to > len {
            return Err(not_found("position", &format!("{from} -> {to} (of {len})")));
        }
        let entry = self.entries.remove(from);
        let to = if to > from { to - 1 } else { to };
        self.entries.insert(to, entry);
        Ok(())
    }

    /// Adds a separator at `at` (the end if past it). Labels are unique within a profile.
    pub fn add_separator(&mut self, label: &str, at: usize) -> Result<()> {
        let label = label.trim();
        if label.is_empty() {
            return Err(Error::InvalidName { name: label.to_owned(), reason: "it is empty" });
        }
        if self.position_of_separator(label).is_some() {
            return Err(Error::Exists { what: "separator", name: label.to_owned() });
        }
        let at = at.min(self.entries.len());
        self.entries.insert(at, Entry::Separator { separator: label.to_owned() });
        Ok(())
    }

    /// Renames a separator.
    pub fn rename_separator(&mut self, old: &str, new: &str) -> Result<()> {
        let new = new.trim();
        let i = self.position_of_separator(old).ok_or_else(|| not_found("separator", old))?;
        if new.is_empty() {
            return Err(Error::InvalidName { name: new.to_owned(), reason: "it is empty" });
        }
        if old != new && self.position_of_separator(new).is_some() {
            return Err(Error::Exists { what: "separator", name: new.to_owned() });
        }
        self.entries[i] = Entry::Separator { separator: new.to_owned() };
        Ok(())
    }

    /// Removes a separator; the mods under it stay where they are (under the separator above, if any).
    pub fn remove_separator(&mut self, label: &str) -> Result<()> {
        let i = self.position_of_separator(label).ok_or_else(|| not_found("separator", label))?;
        self.entries.remove(i);
        Ok(())
    }

    /// Brings the load order in step with the mod folders that exist: a folder the list doesn't have yet is added
    /// at the bottom, turned off; an entry whose folder is gone stays (so a mod moved away and back keeps its place)
    /// and is reported.
    pub fn sync(&mut self, mod_folders: &[String]) -> SyncReport {
        let mut report = SyncReport::default();
        for name in mod_folders {
            if self.position_of_mod(name).is_none() {
                self.entries.push(Entry::Mod { name: name.clone(), enabled: false });
                report.added.push(name.clone());
            }
        }
        for entry in &self.entries {
            if let Some(name) = entry.mod_name() {
                if !mod_folders.iter().any(|f| f.eq_ignore_ascii_case(name)) {
                    report.missing.push(name.to_owned());
                }
            }
        }
        report
    }
}

/// What [`LoadOrder::sync`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncReport {
    /// Mod folders that weren't in the load order (now at the bottom, off).
    pub added: Vec<String>,
    /// Entries whose mod folder is gone.
    pub missing: Vec<String>,
}

fn not_found(what: &'static str, name: &str) -> Error {
    Error::NotFound { what, name: name.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readable_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let order = LoadOrder {
            entries: vec![
                Entry::Separator { separator: "Core".into() },
                Entry::Mod { name: "Outfit Manager".into(), enabled: true },
                Entry::Mod { name: "Splash Screen Swap".into(), enabled: false },
            ],
        };
        order.save(dir.path()).unwrap();
        let text = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(text.contains("[[entry]]\nseparator = \"Core\""), "{text}");
        assert!(text.contains("mod = \"Outfit Manager\"\nenabled = true"), "{text}");
        assert_eq!(LoadOrder::load(dir.path()).unwrap(), order);
        assert_eq!(order.position_of_mod("outfit manager"), Some(1));
        assert_eq!(order.position_of_separator("Core"), Some(0));
    }

    fn names(order: &LoadOrder) -> Vec<String> {
        order
            .entries
            .iter()
            .map(|e| match e {
                Entry::Separator { separator } => format!("[{separator}]"),
                Entry::Mod { name, enabled } => format!("{name}{}", if *enabled { "" } else { "(off)" }),
            })
            .collect()
    }

    #[test]
    fn edits() {
        let mut order = LoadOrder::default();
        order.sync(&["A".into(), "B".into(), "C".into()]);
        assert_eq!(names(&order), ["A(off)", "B(off)", "C(off)"]);
        order.set_enabled("b", true).unwrap();
        order.add_separator("Core", 0).unwrap();
        assert_eq!(names(&order), ["[Core]", "A(off)", "B", "C(off)"]);
        order.move_entry(3, 1).unwrap(); // C up under the separator
        order.move_entry(1, 4).unwrap(); // and to the end again
        assert_eq!(names(&order), ["[Core]", "A(off)", "B", "C(off)"]);
        order.rename_separator("Core", "Base").unwrap();
        assert!(matches!(order.add_separator("Base", 9), Err(Error::Exists { .. })));
        assert!(matches!(order.set_enabled("Nope", true), Err(Error::NotFound { .. })));
        assert!(order.move_entry(9, 0).is_err());
        order.remove_separator("Base").unwrap();
        assert_eq!(names(&order), ["A(off)", "B", "C(off)"]);
    }

    #[test]
    fn sync_adds_new_folders_off_and_reports_missing_ones() {
        let mut order = LoadOrder {
            entries: vec![
                Entry::Mod { name: "Gone".into(), enabled: true },
                Entry::Mod { name: "Kept".into(), enabled: true },
            ],
        };
        let report = order.sync(&["kept".into(), "New".into()]);
        assert_eq!(report.added, ["New"]);
        assert_eq!(report.missing, ["Gone"]);
        assert_eq!(names(&order), ["Gone", "Kept", "New(off)"]);
    }
}
