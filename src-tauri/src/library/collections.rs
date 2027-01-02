//! Which Nexus Mods collections a profile was installed from (#64): `Collections.toml` in the profile's folder, so a
//! newer revision is found as mod updates are, and travels with the profile. A copy of the profile is only based on them (#147):
//! it is the user's own, and newer revisions are for the profile it was copied from.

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
    /// The profile is a copy of this one, which has the collection: it is based on it, and gets none of its updates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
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
        (
            "copy-of",
            "The profile this one was copied from: it is only based on the collection, whose updates that one gets.",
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

/// The profile in `dir` is a copy of `original` now: what that one was installed from, this one is based on. A copy of a copy
/// keeps the first original. What the original still waits for comes into that one alone.
pub fn copied(dir: &Path, original: &str) -> Result<()> {
    change(dir, |collections| {
        for c in collections {
            c.revision = c.revision.or(c.installing.take().map(|i| i.revision));
            c.installing = None;
            c.copy_of.get_or_insert_with(|| original.to_owned());
        }
    })
}

/// What the profile in `dir` is based on as a copy: the collections' names, and the original, if that is still there
/// (`folder_of`: an existing profile's folder).
pub fn based_on<P: AsRef<Path>>(dir: &Path, folder_of: impl Fn(&str) -> Option<P>) -> Option<BasedOn> {
    let copied: Vec<Installed> = installed(dir).into_iter().filter(|c| c.copy_of.is_some()).collect();
    // (a profile made later may have the name of an original that is gone)
    let is_it = |c: &Installed| {
        let of = c.copy_of.as_deref()?;
        let its = installed(folder_of(of)?.as_ref());
        its.iter().any(|i| i.copy_of.is_none() && same_name(&i.slug, &c.slug)).then(|| of.to_owned())
    };
    let original = copied.iter().find_map(is_it);
    (!copied.is_empty()).then(|| BasedOn { collections: copied.into_iter().map(|c| c.name).collect(), original })
}

/// What a copied profile is based on ([`based_on`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BasedOn {
    pub collections: Vec<String>,
    /// The profile it was copied from, as it is called now; None: it is gone.
    pub original: Option<String>,
}

/// The profile `old` is called `new` now: a copy of it, in `dir`, knows it by that name.
pub fn original_renamed(dir: &Path, old: &str, new: &str) -> Result<()> {
    change(dir, |collections| {
        let of = collections.iter_mut().filter_map(|c| c.copy_of.as_mut());
        of.filter(|of| same_name(of, old)).for_each(|of| new.clone_into(of));
    })
}

/// Changes the file in `dir`, if there is one and `edit` changes anything.
fn change(dir: &Path, edit: impl FnOnce(&mut Vec<Installed>)) -> Result<()> {
    let path = dir.join(FILE);
    let mut file = CollectionsFile::read_to_change(&path)?;
    let before = file.clone();
    edit(&mut file.collections);
    if file == before {
        return Ok(());
    }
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
            copy_of: None,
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
            copy_of: None,
        };
        record(tmp.path(), on_its_way.clone()).unwrap();
        assert_eq!(installed(tmp.path()), std::slice::from_ref(&on_its_way));
        let done = Installed { revision: Some(33), installing: None, ..on_its_way };
        record(tmp.path(), done.clone()).unwrap();
        assert_eq!(installed(tmp.path()), [done]);
    }

    #[test]
    fn a_copy_is_based_on_the_first_original_and_waits_for_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        copied(tmp.path(), "Theirs").unwrap();
        assert!(!tmp.path().join(FILE).exists(), "a profile without collections gets no file");
        let on_its_way = Installed {
            slug: "rdd5oy".into(),
            name: "Visual & QoL".into(),
            revision: None,
            installing: Some(Installing { revision: 33, mods: 3, waiting: vec![110], lock: true }),
            copy_of: None,
        };
        record(tmp.path(), on_its_way).unwrap();
        copied(tmp.path(), "Theirs").unwrap();
        copied(tmp.path(), "Mine").unwrap();
        original_renamed(tmp.path(), "theirs", "The Original").unwrap();
        original_renamed(tmp.path(), "Mine", "Other").unwrap();
        let [now] = &installed(tmp.path())[..] else { panic!() };
        assert_eq!((now.revision, &now.installing, now.copy_of.as_deref()), (Some(33), &None, Some("The Original")));

        let original = tempfile::tempdir().unwrap();
        let on = |gone: bool| based_on(tmp.path(), |of| (of == "The Original" && !gone).then_some(original.path()));
        let collections = vec!["Visual & QoL".to_owned()];
        assert_eq!(on(true), Some(BasedOn { collections: collections.clone(), original: None }));
        assert_eq!(on(false).unwrap().original, None, "another profile of that name");
        record(original.path(), Installed { copy_of: None, ..now.clone() }).unwrap();
        assert_eq!(on(false), Some(BasedOn { collections, original: Some("The Original".into()) }));
        assert_eq!(based_on(original.path(), |_| None::<&Path>), None);
    }
}
