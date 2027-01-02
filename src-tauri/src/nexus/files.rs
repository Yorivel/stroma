//! Mod pages' files (#10): every file of a page with its version, category, upload date, file group and changelog,
//! asked of Nexus's GraphQL API (`modFiles`, no sign-in; several pages in one request), and whether an installed file
//! has an update.
//!
//! Updates follow Nexus's files, never version strings (authors re-upload under the same number, or go backwards):
//!
//! 1. A newer current file in the installed file's group (Nexus keeps a file's versions in one group), or the one the user
//!    said is its update.
//! 2. Else a *possible* update, which the user decides (`Mod.toml` keeps the answer): a newer current file of the same
//!    name but for its version, or, when the page no longer offers the installed file, the page's only current main file.
//!    Three or more offered files whose names differ only by a number are variants ("Splash Screen 05"): none is offered.
//! 3. Else, when the installed file isn't current any more, it was retired: no guess at a successor.
//!
//! Only for a mod whose file isn't known (from another mod manager, its archive gone) its version is all there is: it names
//! the page's file that has it, or shows that the page's only main file is newer ([`file_of_version`], [`update_by_version`]).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use super::client::Client;
use crate::error::Result;
use crate::library::mod_info::{DifferentFile, UpdateAnswers};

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

    /// Whether it is a version of the file whose group is `group`.
    fn grouped_with(&self, group: Option<u64>) -> bool {
        group.is_some() && self.group_id == group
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
        /// The user said earlier that it is a different file, or it would replace a mod merged from several: Auto Update
        /// leaves it to them.
        by_hand: bool,
    },
    /// This file could be its update: only the user can tell.
    Possible {
        /// The file's id.
        file_id: u64,
    },
    /// The page no longer offers the file and nothing names its successor.
    Retired,
    /// The page doesn't list the file.
    Unknown,
}

impl Update {
    /// The same, but not for Auto Update: which file is installed is a guess.
    pub fn by_hand(self) -> Self {
        match self {
            Self::Available { file_id, .. } => Self::Available { file_id, by_hand: true },
            other => other,
        }
    }
}

/// Whether `installed` (a file id of the page whose files are `files`) has an update (see the module notes). `others`: the
/// page's other files that are installed; `said`: what the user answered about it so far.
pub fn update_for(files: &[ModFile], installed: u64, others: &[u64], said: &UpdateAnswers) -> Update {
    let by_id = |id: u64| files.iter().find(|f| f.file_id == id);
    let Some(mine) = by_id(installed) else { return Update::Unknown };
    let newest = |fits: &dyn Fn(&ModFile) -> bool| {
        let newer = files.iter().filter(|f| f.current() && f.date > mine.date && f.file_id != mine.file_id);
        newer.filter(|f| fits(f)).max_by_key(|f| (f.date, f.file_id))
    };
    if let Some(file) = newest(&|f| f.grouped_with(mine.group_id)) {
        let by_hand = said.different.iter().any(|other| is_different(file, other));
        return Update::Available { file_id: file.file_id, by_hand };
    }
    if let Some(chosen) = said.update.and_then(by_id) {
        if let Some(file) = newest(&|f| f.file_id == chosen.file_id || f.grouped_with(chosen.group_id)) {
            return Update::Available { file_id: file.file_id, by_hand: false };
        }
    }
    // (another installed file, or a later version of it, isn't this one's)
    let taken = |f: &ModFile| {
        others.iter().any(|&id| id == f.file_id || by_id(id).is_some_and(|other| f.grouped_with(other.group_id)))
    };
    // (asked about only when it came after the last file that was refused; all over again once the page drops the installed one)
    let refused = |f: &ModFile| {
        let counts = said.different.iter().filter(|other| mine.current() || !other.installed_offered);
        counts.into_iter().any(|other| is_different(f, other) || f.date <= other.date)
    };
    let free = |f: &ModFile| !taken(f) && !refused(f);
    let name = stem(&mine.name);
    let offered: HashSet<String> =
        files.iter().filter(|f| f.current() && stem(&f.name) == name).map(|f| f.name.to_lowercase()).collect();
    let same_name = || newest(&|f| offered.len() < 3 && stem(&f.name) == name && free(f));
    let only_main = || {
        let mut mains = files.iter().filter(|f| f.current() && f.category == "MAIN");
        let main = mains.next().filter(|_| mains.next().is_none() && !mine.current())?;
        newest(&|f| f.file_id == main.file_id && free(f))
    };
    match same_name().or_else(only_main) {
        Some(file) => Update::Possible { file_id: file.file_id },
        None if mine.current() => Update::Current,
        None => Update::Retired,
    }
}

/// [`update_for`] a mod that the page's files `merged` were merged into: the update of the first of them that has one (the
/// main file comes before what was added to it). It would replace the whole mod, so Auto Update leaves it to the user.
pub fn update_of_merged(
    files: &[ModFile],
    installed: u64,
    merged: &[u64],
    others: &[u64],
    said: &UpdateAnswers,
) -> Update {
    if merged.is_empty() {
        return update_for(files, installed, others, said);
    }
    let others: Vec<u64> = others.iter().chain(merged).copied().filter(|&id| id != installed).collect();
    let found = |id: u64| update_for(files, id, &others, said);
    let first = merged.iter().map(|&id| found(id)).find(|u| matches!(u, Update::Available { .. }));
    match first.unwrap_or_else(|| found(installed)) {
        Update::Available { file_id, .. } => Update::Available { file_id, by_hand: true },
        other => other,
    }
}

/// A version's numbers, without a "v" before it and zeros at its end; none for one that isn't only numbers.
fn numbers(version: &str) -> Option<Vec<u64>> {
    let parts = version.trim().trim_start_matches(['v', 'V']).split('.').map(str::parse);
    let mut numbers: Vec<u64> = parts.collect::<std::result::Result<_, _>>().ok()?;
    while numbers.last() == Some(&0) {
        numbers.pop();
    }
    Some(numbers)
}

/// Whether two versions are the same, however they are written.
fn same_version(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim()) || numbers(a).is_some_and(|a| numbers(b).is_some_and(|b| a == b))
}

/// The page's file that an installed mod of the version `installed` came from, when only one can be it: the only one of that
/// version, or the only main file among them. `others`: the files other mods came from.
pub fn file_of_version(files: &[ModFile], installed: &str, others: &[u64]) -> Option<u64> {
    let fits =
        |f: &&ModFile| f.version.as_deref().is_some_and(|v| same_version(v, installed)) && !others.contains(&f.file_id);
    let only = |of: Vec<&ModFile>| if let [one] = of[..] { Some(one.file_id) } else { None };
    only(files.iter().filter(fits).collect())
        .or_else(|| only(files.iter().filter(fits).filter(|f| f.category == "MAIN").collect()))
}

/// Whether a mod of the version `installed`, whose file isn't known, has an update: the page's only current main file with a
/// higher version could be it. What can't be told is `Unknown`.
pub fn update_by_version(files: &[ModFile], installed: &str, others: &[u64], said: &UpdateAnswers) -> Update {
    let mut mains = files.iter().filter(|f| f.current() && f.category == "MAIN");
    let (Some(main), None) = (mains.next(), mains.next()) else { return Update::Unknown };
    let newer = numbers(installed).zip(main.version.as_deref().and_then(numbers)).is_some_and(|(old, new)| new > old);
    let refused = said.different.iter().any(|other| is_different(main, other) || main.date <= other.date);
    if !newer || others.contains(&main.file_id) {
        return Update::Unknown;
    }
    let chosen = said.update.and_then(|id| files.iter().find(|f| f.file_id == id));
    if chosen.is_some_and(|f| f.file_id == main.file_id || main.grouped_with(f.group_id)) {
        return Update::Available { file_id: main.file_id, by_hand: true };
    }
    if refused {
        return Update::Unknown;
    }
    Update::Possible { file_id: main.file_id }
}

/// Whether `file` is the one the user said is different, or another version of it.
fn is_different(file: &ModFile, other: &DifferentFile) -> bool {
    file.file_id == other.file || file.grouped_with(other.group)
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
        let told = serde_json::to_value(available(7)).unwrap();
        assert_eq!(told, serde_json::json!({ "kind": "available", "fileId": 7, "byHand": false }));
        let told = serde_json::to_value(possible(7)).unwrap();
        assert_eq!(told, serde_json::json!({ "kind": "possible", "fileId": 7 }));
    }

    fn available(file_id: u64) -> Update {
        Update::Available { file_id, by_hand: false }
    }

    fn possible(file_id: u64) -> Update {
        Update::Possible { file_id }
    }

    #[test]
    fn a_version_names_the_file_of_a_mod_whose_file_is_not_known() {
        let of = |id, category: &str, version: &str| ModFile {
            version: Some(version.into()),
            ..file(id, "Fur", category, id, id)
        };
        let files =
            [of(1, "OLD_VERSION", "7.0"), of(2, "OPTIONAL", "8"), of(3, "MAIN", "8.0"), of(4, "OLD_VERSION", "6b")];
        assert_eq!(file_of_version(&files, "v7", &[]), Some(1));
        assert_eq!(file_of_version(&files, "8", &[]), Some(3), "the main one of two");
        assert_eq!(file_of_version(&files, "8", &[3]), Some(2), "the main one is another mod's");
        assert_eq!(file_of_version(&files, "6B", &[]), Some(4));
        assert_eq!(file_of_version(&files, "5", &[]), None);

        let mut said = UpdateAnswers::default();
        let look = |installed: &str, said: &UpdateAnswers| update_by_version(&files, installed, &[], said);
        assert_eq!(look("5.2", &said), possible(3));
        assert_eq!(look("9", &said), Update::Unknown, "newer than the page");
        assert_eq!(look("final", &said), Update::Unknown);
        assert_eq!(update_by_version(&files, "5", &[3], &said), Update::Unknown, "another mod's");
        said.update = Some(3);
        assert_eq!(look("5.2", &said), Update::Available { file_id: 3, by_hand: true });
        let other = DifferentFile { file: 3, group: Some(3), date: 3, installed_offered: false };
        assert_eq!(look("5.2", &UpdateAnswers { update: None, different: vec![other] }), Update::Unknown);
        let two = [of(3, "MAIN", "8"), of(5, "MAIN", "9")];
        assert_eq!(update_by_version(&two, "5", &[], &UpdateAnswers::default()), Update::Unknown, "which main file?");
    }

    /// With nothing else installed and nothing answered.
    fn alone(files: &[ModFile], installed: u64) -> Update {
        update_for(files, installed, &[], &UpdateAnswers::default())
    }

    #[test]
    fn a_later_file_of_the_group_is_the_update() {
        // (Smaller Crosshair's files: two groups, one per file)
        let files = [
            file(2183, "Smaller Crosshair", "OLD_VERSION", 10, 1),
            file(2306, "No Crosshair", "OLD_VERSION", 11, 2),
            file(21036, "Smaller Crosshair", "MAIN", 30, 1),
            file(21037, "No Crosshair", "MAIN", 31, 2),
        ];
        assert_eq!(alone(&files, 2183), available(21036), "its own group, not the newest");
        assert_eq!(alone(&files, 21036), Update::Current);
        assert_eq!(alone(&files, 99), Update::Unknown);

        // (a re-upload under the same version is still newer; an older current file never is)
        let files = [file(1, "Mod", "MAIN", 20, 1), file(2, "Mod", "MAIN", 10, 1)];
        assert_eq!(alone(&files, 1), Update::Current);
        assert_eq!(alone(&files, 2), available(1));
    }

    #[test]
    fn a_merged_mod_goes_by_its_main_file_and_is_left_to_the_user() {
        let main = file(1, "Roads", "OLD_VERSION", 10, 1);
        let patch = file(2, "Roads - Patch", "OPTIONAL", 11, 2);
        let of = |files: &[ModFile]| update_of_merged(files, 2, &[1], &[2], &UpdateAnswers::default());
        let by_hand = |file_id| Update::Available { file_id, by_hand: true };
        let newer = [file(3, "Roads", "MAIN", 20, 1), file(4, "Roads - Patch", "OPTIONAL", 21, 2)];
        assert_eq!(of(&[main.clone(), patch.clone()]), Update::Current);
        assert_eq!(of(&[main.clone(), patch.clone(), newer[1].clone()]), by_hand(4));
        assert_eq!(of(&[main.clone(), patch.clone(), newer[0].clone(), newer[1].clone()]), by_hand(3));
        assert_eq!(update_of_merged(&[main, newer[0].clone()], 1, &[], &[1], &UpdateAnswers::default()), available(3));
    }

    #[test]
    fn what_only_its_name_or_place_says_is_asked() {
        // (a fresh upload instead of a new version: the only main file)
        let files = [file(1, "Mod 1.0", "OLD_VERSION", 10, 1), file(2, "Mod Reworked", "MAIN", 20, 2)];
        assert_eq!(alone(&files, 1), possible(2));
        // (it is installed already, or a later version of what is)
        assert_eq!(update_for(&files, 1, &[2], &UpdateAnswers::default()), Update::Retired);

        // (an add-on still on the page isn't the main file's older version)
        let files = [file(1, "Mod - Props", "MISCELLANEOUS", 10, 1), file(2, "Mod", "MAIN", 20, 2)];
        assert_eq!(alone(&files, 1), Update::Current);

        // (several main files: the same name but for the version, whatever the version field says)
        let files = [
            file(1, "Body v2.4.3", "OLD_VERSION", 10, 1),
            file(2, "Body v2.5.1", "MAIN", 20, 2),
            file(3, "Shading 2.5.1", "MAIN", 21, 3),
        ];
        assert_eq!(alone(&files, 1), possible(2));

        // (two variants with the same name)
        let files = [file(1, "Mod", "MAIN", 10, 1), file(2, "Mod", "MAIN", 20, 2)];
        assert_eq!(alone(&files, 1), possible(2));

        // (pieces merged into a new package: no guess)
        let files =
            [file(1, "Thighs", "ARCHIVED", 10, 1), file(2, "Pack A", "MAIN", 20, 2), file(3, "Pack B", "MAIN", 21, 3)];
        assert_eq!(alone(&files, 1), Update::Retired);
    }

    #[test]
    fn files_that_differ_by_a_number_are_variants() {
        let mut files = vec![
            file(1, "Splash Screen 05", "MAIN", 10, 1),
            file(2, "Splash Screen 12", "MAIN", 20, 2),
            file(3, "Splash Screen 20", "OPTIONAL", 30, 3),
        ];
        assert_eq!(alone(&files, 1), Update::Current);
        files[0].category = "OLD_VERSION".into();
        files.push(file(4, "Splash Screen 21", "MAIN", 31, 4));
        assert_eq!(alone(&files, 1), Update::Retired);
        files.push(file(5, "Splash Screen 05", "MAIN", 40, 1));
        assert_eq!(alone(&files, 1), available(5), "Nexus links those two");
    }

    #[test]
    fn an_answer_holds_until_it_could_be_another() {
        let mut files = vec![file(1, "Orchard 60", "MAIN", 10, 1), file(2, "Orchard 20", "MAIN", 20, 2)];
        let ask = |files: &[ModFile], said: &UpdateAnswers| update_for(files, 1, &[], said);
        let yes = UpdateAnswers { update: Some(2), different: Vec::new() };
        assert_eq!(ask(&files, &yes), available(2));
        let mut later = files.clone();
        later[1].category = "OLD_VERSION".into();
        later.push(file(3, "Orchard 20 fixed", "MAIN", 30, 2));
        assert_eq!(ask(&later, &yes), available(3), "a later version of the one that is its update");

        let other = DifferentFile { file: 2, group: Some(2), date: 20, installed_offered: true };
        let no = UpdateAnswers { update: None, different: vec![other.clone()] };
        assert_eq!(ask(&files, &no), Update::Current);
        assert_eq!(ask(&later, &no), Update::Current, "the other file gets a newer version");
        later.push(file(4, "Something else", "OPTIONAL", 40, 4));
        assert_eq!(ask(&later, &no), Update::Current, "an unrelated file");
        later[2].category = "OLD_VERSION".into();
        later.push(file(5, "Orchard 61", "MAIN", 50, 5));
        assert_eq!(ask(&later, &no), possible(5), "another new file could be it");

        files[0].category = "OLD_VERSION".into();
        assert_eq!(ask(&files, &no), possible(2), "the page dropped the installed file");
        let again = UpdateAnswers {
            different: vec![DifferentFile { installed_offered: false, ..other }],
            ..UpdateAnswers::default()
        };
        assert_eq!(ask(&files, &again), Update::Retired);
        files[1].group_id = Some(1);
        assert_eq!(ask(&files, &again), Update::Available { file_id: 2, by_hand: true }, "Nexus links them now");
    }

    #[test]
    fn stems_drop_versions() {
        assert_eq!(stem("AmbientMixer 2.1.4"), stem("AmbientMixer 2.0.9"));
        assert_eq!(stem("Body v2.5.1"), "body");
        assert_ne!(stem("Smaller Crosshair"), stem("No Crosshair"));
    }
}
