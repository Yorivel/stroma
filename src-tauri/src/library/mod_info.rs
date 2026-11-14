//! `Mod.toml`: what Stroma knows about one installed mod, kept in the mod's own folder.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::files;

/// The file's name inside a mod's folder.
pub const FILE: &str = "Mod.toml";

/// A mod's information. Every field is optional: a mod folder copied in by hand has none until it is filled in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ModInfo {
    /// The mod's version, as its author writes it ("0.7.1", "2.05 fix").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The mod's page id on Nexus Mods (the number in its address).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nexus_id: Option<u64>,
    /// The archive it was installed from (a file name in the game's downloads folder).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// When it was installed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed: Option<toml::value::Datetime>,
}

#[allow(dead_code)] // (written when mods are installed, milestone M2)
const HEADER: &str = "What Stroma knows about this mod. You can edit it while Stroma is closed; every line is optional.
The mod's own files sit next to this one, as the game will see them.";

#[allow(dead_code)] // (as HEADER)
const NOTES: &[(&str, &str)] = &[
    ("version", "The mod's version, as its author writes it."),
    ("nexus-id", "The mod's page on Nexus Mods: the number in its address (nexusmods.com/<game>/mods/<number>)."),
    ("source", "The archive it was installed from, in the game's downloads folder."),
    ("installed", "When it was installed."),
];

impl ModInfo {
    /// Reads `Mod.toml` from a mod's folder; a missing file is an empty [`ModInfo`].
    pub fn load(mod_dir: &Path) -> Result<Self> {
        Ok(files::read_toml(&mod_dir.join(FILE))?.unwrap_or_default())
    }

    /// Writes `Mod.toml` into a mod's folder, with comments for people who open it.
    #[allow(dead_code)] // (called when mods are installed, milestone M2)
    pub fn save(&self, mod_dir: &Path) -> Result<()> {
        files::write_toml(&mod_dir.join(FILE), self, HEADER, NOTES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_with_comments() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(ModInfo::load(dir.path()).unwrap(), ModInfo::default());
        let info = ModInfo {
            version: Some("0.7.1".into()),
            nexus_id: Some(4029),
            source: Some("OutfitManager-0.7.1.zip".into()),
            installed: Some("2026-11-14T12:00:00Z".parse().unwrap()),
        };
        info.save(dir.path()).unwrap();
        let text = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(text.contains("# The mod's version") && text.contains("nexus-id = 4029"), "{text}");
        assert_eq!(ModInfo::load(dir.path()).unwrap(), info);
    }
}
