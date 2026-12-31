//! Which Nexus Mods collections a profile was installed from (#64): `Collections.toml` in the profile's folder, so a
//! newer revision is found as mod updates are, and travels with the profile (rename, copy).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::files::{same_name, Document};

/// The file's name in a profile's folder.
pub const FILE: &str = "Collections.toml";

/// A collection installed into the profile, and the revision it got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Installed {
    pub slug: String,
    pub name: String,
    /// The revision all of whose mods are in; none while the first one is still being installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u32>,
    /// The revision being installed, until all its mods are in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installing: Option<Installing>,
}

/// A collection's revision on its way into a profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Installing {
    pub revision: u32,
    /// How many of its mods the profile is to have.
    pub mods: u32,
    /// The Nexus Mods file ids of those not in yet.
    pub waiting: Vec<u64>,
    /// The profile was made for it: its list is locked once all of them are in (#147).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lock: bool,
}

/// `Collections.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct CollectionsFile {
    #[serde(default, rename = "collection")]
    collections: Vec<Installed>,
}

impl Document for CollectionsFile {
    const HEADER: &'static str = "The Nexus Mods collections this profile was installed from: Stroma tells when one has
a newer revision. Edit it while Stroma is closed.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("slug", "The collection's id in its address (nexusmods.com/games/<game>/collections/<slug>)."),
        ("name", "Its name when it was installed."),
        (
            "revision",
            "The revision installed: a newer one is offered as an update. Under installing, the one on its way in.",
        ),
        ("mods", "How many mods that revision brings into this profile."),
        (
            "waiting",
            "The Nexus Mods file ids of those still to come: each is turned on and put in order as it arrives.",
        ),
        ("lock", "true: the profile was made for this collection, and its mod list is locked once all of them are in."),
    ];
}

/// The collections the profile in `dir` was installed from.
pub fn installed(dir: &Path) -> Vec<Installed> {
    CollectionsFile::read_or_default(&dir.join(FILE)).collections
}

/// Keeps that the profile in `dir` has `this` (a collection installed again or updated: its revision replaced).
pub fn record(dir: &Path, this: Installed) -> Result<()> {
    let path = dir.join(FILE);
    let mut file = CollectionsFile::read_to_change(&path)?;
    file.collections.retain(|c| !same_name(&c.slug, &this.slug));
    file.collections.push(this);
    file.write(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_collection_is_kept_once_with_its_newest_revision() {
        let tmp = tempfile::tempdir().unwrap();
        let one = |revision| Installed {
            slug: "rdd5oy".into(),
            name: "Visual & QoL".into(),
            revision: Some(revision),
            installing: None,
        };
        assert_eq!(installed(tmp.path()), []);
        record(tmp.path(), one(32)).unwrap();
        record(tmp.path(), one(33)).unwrap();
        assert_eq!(installed(tmp.path()), [one(33)]);
        let text = std::fs::read_to_string(tmp.path().join(FILE)).unwrap();
        assert!(text.contains("[[collection]]") && text.contains("# The revision installed"), "{text}");
    }

    #[test]
    fn what_a_collection_still_waits_for_is_kept_until_it_is_in() {
        let tmp = tempfile::tempdir().unwrap();
        let on_its_way = Installed {
            slug: "rdd5oy".into(),
            name: "Visual & QoL".into(),
            revision: None,
            installing: Some(Installing { revision: 33, mods: 3, waiting: vec![110, 120], lock: true }),
        };
        record(tmp.path(), on_its_way.clone()).unwrap();
        assert_eq!(installed(tmp.path()), std::slice::from_ref(&on_its_way));
        let done = Installed { revision: Some(33), installing: None, ..on_its_way };
        record(tmp.path(), done.clone()).unwrap();
        assert_eq!(installed(tmp.path()), [done]);
    }
}
