//! `Mod.toml`: what Stroma knows about one installed mod, kept in the mod's own folder.

use serde::{Deserialize, Serialize};

use crate::files::Document;

/// The file's name inside a mod's folder.
pub const FILE: &str = "Mod.toml";

/// A mod's information. Every field is optional: a mod folder copied in by hand has none until it is filled in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ModInfo {
    /// The mod's version, as its author writes it ("0.7.1", "2.05 fix").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Who made it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// What it does, in its author's words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The mod's page id on Nexus Mods (the number in its address).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nexus_id: Option<u64>,
    /// The archive it was installed from: its full path when it was installed (archives aren't copied or moved).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// When it was installed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed: Option<toml::value::Datetime>,
}

impl Document for ModInfo {
    const HEADER: &'static str =
        "What Stroma knows about this mod. You can edit it while Stroma is closed; every line is optional.
The mod's own files sit next to this one, as the game will see them.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("version", "The mod's version, as its author writes it."),
        ("author", "Who made it."),
        ("description", "What it does, in its author's words."),
        ("nexus-id", "The mod's page on Nexus Mods: the number in its address (nexusmods.com/<game>/mods/<number>)."),
        ("source", "The archive it was installed from, where it was then (Stroma leaves archives where they are)."),
        ("installed", "When it was installed."),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_with_comments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        assert_eq!(ModInfo::read_or_default(&path), ModInfo::default());
        let info = ModInfo {
            version: Some("0.7.1".into()),
            author: Some("Strahlimeier".into()),
            description: None,
            nexus_id: Some(4029),
            source: Some("OutfitManager-0.7.1.zip".into()),
            installed: Some("2026-11-14T12:00:00Z".parse().unwrap()),
        };
        info.write(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# The mod's version") && text.contains("nexus-id = 4029"), "{text}");
        assert_eq!(ModInfo::read(&path).unwrap(), Some(info));
    }
}
