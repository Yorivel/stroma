//! Mod pages' files (#10): every file of a page with its version, category, upload date, file group and changelog,
//! asked of Nexus's GraphQL API (`modFiles`, no sign-in; several pages in one request), and whether an installed file
//! has an update.
//!
//! Updates follow Nexus's files, never version strings (authors re-upload under the same number, or go backwards):
//!
//! 1. A newer current file in the installed file's group (Nexus keeps a file's versions in one group).
//! 2. Else the page's only current main file, when it is newer and the page no longer offers the installed file (an
//!    add-on it still offers isn't replaced with the mod it is for).
//! 3. Else a newer current file of the same name, but for its version.
//! 4. Else, when the installed file isn't current any more, it was retired: no guess at a successor.

use std::collections::HashMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use super::client::Client;
use crate::error::Result;

/// How many pages one request asks for.
const BATCH: usize = 20;

/// One file of a mod page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModFile {
    pub file_id: u64,
    pub name: String,
    /// A label: never compared.
    #[serde(default)]
    pub version: Option<String>,
    /// `MAIN`, `OPTIONAL`, `UPDATE`, `MISCELLANEOUS`, `OLD_VERSION`, `ARCHIVED`...
    pub category: String,
    /// When it was uploaded, in seconds since 1970.
    pub date: u64,
    /// The file's versions share a group.
    #[serde(default)]
    pub group_id: Option<u64>,
    /// The author's changelog for it, a line each.
    #[serde(default)]
    pub changelog_text: Vec<String>,
    /// What its author wrote about it.
    #[serde(default)]
    pub description: Option<String>,
    /// How large it is, in KB.
    #[serde(default)]
    pub size: Option<u64>,
}

impl ModFile {
    /// Whether the page still offers it (not an old version, archived or removed).
    pub fn current(&self) -> bool {
        !matches!(self.category.as_str(), "OLD_VERSION" | "ARCHIVED" | "REMOVED" | "DELETED")
    }
}

/// What an installed file's page says of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Update {
    /// Nothing newer.
    Current,
    /// This file is its update.
    Available {
        /// The update's file id.
        file_id: u64,
    },
    /// The page no longer offers the file and nothing names its successor.
    Retired,
    /// The page doesn't list the file.
    Unknown,
}

/// Whether `installed` (a file id of the page whose files are `files`) has an update (see the module notes).
pub fn update_for(files: &[ModFile], installed: u64) -> Update {
    let Some(mine) = files.iter().find(|f| f.file_id == installed) else { return Update::Unknown };
    let newer = |f: &&ModFile| f.current() && f.date > mine.date && f.file_id != mine.file_id;
    let in_group = files
        .iter()
        .filter(newer)
        .filter(|f| mine.group_id.is_some() && f.group_id == mine.group_id)
        .max_by_key(|f| (f.date, f.file_id));
    let mains: Vec<&ModFile> = files.iter().filter(|f| f.current() && f.category == "MAIN").collect();
    let only_main = (mains.len() == 1 && !mine.current()).then(|| mains[0]).filter(newer);
    let same_name =
        files.iter().filter(newer).filter(|f| stem(&f.name) == stem(&mine.name)).max_by_key(|f| (f.date, f.file_id));
    match in_group.or(only_main).or(same_name) {
        Some(file) => Update::Available { file_id: file.file_id },
        None if mine.current() => Update::Current,
        None => Update::Retired,
    }
}

/// A file name without its version numbers and case, to tell a file's versions apart from other files.
fn stem(name: &str) -> String {
    name.split(|c: char| c.is_whitespace() || c == '_' || c == '-')
        .filter(|w| !w.trim_start_matches(['v', 'V']).chars().all(|c| c.is_ascii_digit() || c == '.'))
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The files of each page in `ids` on the game Nexus numbers `game_id` (pages it doesn't know answer none).
pub async fn fetch(client: &Client, game_id: u64, ids: &[u64]) -> Result<HashMap<u64, Vec<ModFile>>> {
    const FIELDS: &str = "fileId name version category date groupId changelogText description size";
    let mut found = HashMap::new();
    for batch in ids.chunks(BATCH) {
        let mut query = String::new();
        for id in batch {
            // (one aliased modFiles per page: p<id>)
            let _ = write!(query, "p{id}: modFiles(modId: {id}, gameId: \"{game_id}\") {{ {FIELDS} }} ");
        }
        let answer =
            client.graphql("reading mod files", &format!("{{ {query}}}"), serde_json::Value::Null, None).await?;
        for &id in batch {
            let files = answer.pointer(&format!("/p{id}")).cloned().unwrap_or_default();
            let files: Vec<ModFile> = serde_json::from_value(files).unwrap_or_default();
            found.insert(id, files);
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(file_id: u64, name: &str, category: &str, date: u64, group_id: u64) -> ModFile {
        ModFile {
            file_id,
            name: name.into(),
            version: None,
            category: category.into(),
            date,
            group_id: Some(group_id),
            changelog_text: Vec::new(),
            description: None,
            size: None,
        }
    }

    /// The interface reads it so (lib/types.ts `DownloadUpdate`).
    #[test]
    fn an_update_names_its_file_as_the_interface_reads_it() {
        let told = serde_json::to_value(Update::Available { file_id: 7 }).unwrap();
        assert_eq!(told, serde_json::json!({ "kind": "available", "fileId": 7 }));
    }

    #[test]
    fn updates_follow_groups_then_the_only_main_file_then_names() {
        // (Smaller Crosshair's files: two groups, one per file)
        let files = [
            file(2183, "Smaller Crosshair", "OLD_VERSION", 10, 1),
            file(2306, "No Crosshair", "OLD_VERSION", 11, 2),
            file(21036, "Smaller Crosshair", "MAIN", 30, 1),
            file(21037, "No Crosshair", "MAIN", 31, 2),
        ];
        assert_eq!(update_for(&files, 2183), Update::Available { file_id: 21036 }, "its own group, not the newest");
        assert_eq!(update_for(&files, 21036), Update::Current);
        assert_eq!(update_for(&files, 99), Update::Unknown);

        // (a fresh upload instead of a new version: the only main file)
        let files = [file(1, "Mod 1.0", "OLD_VERSION", 10, 1), file(2, "Mod Reworked", "MAIN", 20, 2)];
        assert_eq!(update_for(&files, 1), Update::Available { file_id: 2 });

        // (an add-on still on the page isn't the main file's older version)
        let files = [file(1, "Mod - Props", "MISCELLANEOUS", 10, 1), file(2, "Mod", "MAIN", 20, 2)];
        assert_eq!(update_for(&files, 1), Update::Current);

        // (several main files: the same name but for the version)
        let files = [
            file(1, "Body v2.4.3", "OLD_VERSION", 10, 1),
            file(2, "Body v2.5.1", "MAIN", 20, 2),
            file(3, "Shading 2.5.1", "MAIN", 21, 3),
        ];
        assert_eq!(update_for(&files, 1), Update::Available { file_id: 2 });

        // (pieces merged into a new package: no guess)
        let files =
            [file(1, "Thighs", "ARCHIVED", 10, 1), file(2, "Pack A", "MAIN", 20, 2), file(3, "Pack B", "MAIN", 21, 3)];
        assert_eq!(update_for(&files, 1), Update::Retired);

        // (a re-upload under the same version is still newer; an older current file never is)
        let files = [file(1, "Mod", "MAIN", 20, 1), file(2, "Mod", "MAIN", 10, 1)];
        assert_eq!(update_for(&files, 1), Update::Current);
        assert_eq!(update_for(&files, 2), Update::Available { file_id: 1 });
    }

    #[test]
    fn stems_drop_versions() {
        assert_eq!(stem("AmbientMixer 2.1.4"), stem("AmbientMixer 2.0.9"));
        assert_eq!(stem("Body v2.5.1"), "body");
        assert_ne!(stem("Smaller Crosshair"), stem("No Crosshair"));
    }
}
