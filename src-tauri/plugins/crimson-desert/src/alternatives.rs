//! Changes that lie beside each other as loose `.json` files, one to pick of them (#96): `cost_25pct.json`, `cost_50pct.json`.
//! All of them would be made otherwise, and the last one stay. Files that change the same places of the game's become parts of
//! the mod, each in a folder of its own: variants, or, with several such sets (what spirit costs, how fast it comes
//! back), modules of which one of each set can be on. The others stay where they are, for all of them.
//!
//! From some 200 real mods: a tenth has such files. What tells them from files that belong together:
//!
//! - they change nearly all the same places (two files that happen to share one of eleven don't replace each other);
//! - with other values; or one has all that the other has (`Cooldown.json` and `Cooldown + Durability.json`);
//! - a small file that changes a few places of a large one is a correction of it, not another one;
//! - what adds up isn't the same place: two files may each put something of their own into one list. But when both also
//!   repeat one and the same change, each is meant to be all there is (`Gold Bars (10)`, `Gold Bars (40)`).

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use serde_json::Value;
use stroma_game_api::{io, Part, Parts, PartsKind, Result};

use crate::dmm::is_known_folder;
use crate::partial::{self, Changed};

/// One of the files: its folder to be, what it says of itself, and the places it changes with (a hash of) their values.
struct File {
    path: PathBuf,
    folder: String,
    description: Option<String>,
    changes: HashMap<u64, u64>,
    /// The places alone: a list that is added to is one of them.
    places: HashSet<u64>,
}

/// Puts the alternatives among the `.json` files at `root` into folders of their own; None: there are none, or they can't be
/// told apart by name.
///
/// # Errors
/// A file or folder that can't be read or moved.
pub fn split(root: &Path) -> Result<Option<Parts>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(root).map_err(io("read", root))? {
        let path = entry.map_err(io("read", root))?.path();
        if path.extension().is_some_and(|end| end.eq_ignore_ascii_case("json")) && path.is_file() {
            files.extend(read(path)?);
        }
    }
    files.sort_by_cached_key(|file| natural(&file.folder));
    let sets = sets(&files);
    let names: Vec<String> = sets.iter().flatten().map(|&at| files[at].folder.to_lowercase()).collect();
    let taken = |(at, name): (usize, &String)| {
        name.is_empty() || is_known_folder(name) || names[..at].contains(name) || root.join(name).exists()
    };
    if sets.is_empty() || names.iter().enumerate().any(taken) {
        return Ok(None);
    }
    let mut list = Vec::new();
    for (set, called) in sets.iter().zip(set_names(&files, &sets)) {
        let told: Vec<&Option<String>> = set.iter().map(|&at| &files[at].description).collect();
        let differ = told.iter().any(|one| *one != told[0]);
        for &at in set {
            let File { path, folder, description, .. } = &files[at];
            let dir = root.join(folder);
            std::fs::create_dir(&dir).map_err(io("create", &dir))?;
            std::fs::rename(path, dir.join(path.file_name().unwrap_or_default())).map_err(io("move", path))?;
            list.push(Part {
                folder: folder.clone(),
                description: description.clone().filter(|_| differ),
                required: false,
                one_of: (sets.len() > 1).then(|| called.clone()),
                needs_dlc: false,
            });
        }
    }
    let kind = if sets.len() > 1 { PartsKind::Modules } else { PartsKind::Variants };
    Ok(Some(Parts { kind, list }))
}

/// What the file at `path` changes; None: it is none of the mods' changes.
fn read(path: PathBuf) -> Result<Option<File>> {
    let bytes = std::fs::read(&path).map_err(io("read", &path))?;
    let Some(json) = partial::read_json(&bytes) else { return Ok(None) };
    // (its author wants it used whatever else is chosen)
    if [&json["modinfo"], &json].iter().any(|about| about["dmm_always_on"] == true) {
        return Ok(None);
    }
    let (changes, places) = changes(&json);
    let name = path.file_stem().map_or_default(|name| name.to_string_lossy().into_owned());
    let name = name.strip_suffix(".field").unwrap_or(&name).trim_end_matches(['.', ' ']);
    let text = json["modinfo"]["description"].as_str().or(json["description"].as_str()).map(str::trim);
    let description = text.filter(|text| !text.is_empty()).map(str::to_owned);
    Ok((!changes.is_empty()).then(|| File { folder: name.to_owned(), path, description, changes, places }))
}

/// The places `json` changes, each with its new value (what is added to a list is a place of its own); and the places alone.
fn changes(json: &Value) -> (HashMap<u64, u64>, HashSet<u64>) {
    fn of(value: impl Hash) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let (mut all, mut places) = (HashMap::new(), HashSet::new());
    let Some(Changed { tables, .. }) = partial::changed(json) else { return (all, places) };
    let targets = if tables.is_empty() { Vec::new() } else { list(&json["targets"]) };
    for target in targets {
        let file = target["file"].as_str().unwrap_or_default().to_lowercase();
        for each in list(&target["intents"]) {
            let record = ["key", "entry", "match"].iter().map(|name| &each[*name]).find(|v| !v.is_null());
            let value = ["new", "value", "patches", "template"].map(|name| each[name].to_string());
            let op = each["op"].as_str().unwrap_or("set");
            let of_it = ["new_key", "field", "where"].map(|name| each[name].to_string());
            let place = of((&file, record.map(Value::to_string), of_it));
            let adds = !["set", "new_record", "clone_record"].contains(&op);
            all.insert(of((place, adds.then_some((op, &value)))), of(&value));
            places.insert(place);
        }
    }
    for patch in list(&json["patches"]) {
        let file = patch["game_file"].as_str().unwrap_or_default().to_lowercase();
        for each in list(&patch["changes"]) {
            let place = of((&file, ["entry", "offset", "rel_offset"].map(|name| each[name].to_string())));
            all.insert(place, of(["patched", "bytes"].map(|name| each[name].to_string())));
            places.insert(place);
        }
    }
    (all, places)
}

/// The sets of files that replace each other, by their places in `files`.
fn sets(files: &[File]) -> Vec<Vec<usize>> {
    let mut set_of: Vec<usize> = (0..files.len()).collect();
    for a in 0..files.len() {
        for b in a + 1..files.len() {
            if set_of[a] != set_of[b] && replace_each_other(&files[a], &files[b]) {
                let (from, to) = (set_of[b], set_of[a]);
                set_of.iter_mut().filter(|set| **set == from).for_each(|set| *set = to);
            }
        }
    }
    let of = |set: usize| (0..files.len()).filter(|&at| set_of[at] == set).collect::<Vec<_>>();
    (0..files.len()).map(of).filter(|set| set.len() > 1).collect()
}

/// Whether only one of two files is to be used (see the module notes).
fn replace_each_other(a: &File, b: &File) -> bool {
    let (small, large) = if a.changes.len() <= b.changes.len() { (a, b) } else { (b, a) };
    let complete = a.places == b.places;
    let (small, large) = (&small.changes, &large.changes);
    let both = small.iter().filter_map(|(place, value)| large.get(place).map(|other| other == value));
    let (shared, alike) = both.fold((0, 0), |(shared, alike), same| (shared + 1, alike + usize::from(same)));
    let contained = alike == small.len();
    contained
        || (complete && alike > 0)
        || (shared * 5 >= small.len() * 4 && alike < shared && small.len() * 10 >= large.len())
}

/// What each of `sets` is called ([`set_name`]). Only one of the parts of one name can be on, so two sets that begin alike
/// are called by their first files.
fn set_names(files: &[File], sets: &[Vec<usize>]) -> Vec<String> {
    let names: Vec<String> = sets.iter().map(|set| set_name(files, set)).collect();
    let is = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    let mut own: Vec<String> = Vec::new();
    for (set, name) in sets.iter().zip(&names) {
        let alone = names.iter().filter(|other| is(other, name)).count() == 1;
        let name = if alone { name } else { &files[set[0]].folder };
        // (a file can have the name another set begins with)
        let free = |name: &String| !own.iter().any(|other| is(other, name));
        let numbered = (2..).map(|n| format!("{name} ({n})"));
        let name = std::iter::once(name.clone()).chain(numbered).find(free).unwrap_or_else(|| name.clone());
        own.push(name);
    }
    own
}

/// What a set's files are called together: how their names begin, else the first one's.
fn set_name(files: &[File], set: &[usize]) -> String {
    let first = &files[set[0]].folder;
    let begins = |end: usize| set.iter().all(|&at| files[at].folder.get(..end) == Some(&first[..end]));
    let end = first.char_indices().map(|(at, c)| at + c.len_utf8()).take_while(|&end| begins(end)).last().unwrap_or(0);
    // (not in the middle of a word)
    let end = first[..end].rfind(|c: char| !c.is_alphanumeric()).unwrap_or(0);
    let name = first[..end].trim_matches(|c: char| !c.is_alphanumeric());
    if name.is_empty() {
        first.clone()
    } else {
        name.to_owned()
    }
}

/// Sorts names as people count: `x2` before `x10`.
fn natural(name: &str) -> Vec<(String, u64)> {
    let lower = name.to_lowercase();
    let parts = lower.split_inclusive(|c: char| !c.is_ascii_digit()).fold(vec![(String::new(), 0)], |mut all, part| {
        let digits = part.trim_end_matches(|c: char| !c.is_ascii_digit());
        if let (Ok(number), Some(last)) = (digits.parse(), all.last_mut()) {
            last.1 = number;
            all.push((String::new(), 0));
        }
        if let Some(last) = all.last_mut() {
            last.0.push_str(&part[digits.len()..]);
        }
        all
    });
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mod's file: format 3, `set` of each `record.field=value` (`+value`: added to a list).
    fn sets_of(says: &str) -> String {
        let intent = |one: &str| {
            let (place, value) = one.split_once('=').unwrap();
            let (key, field) = place.split_once('.').unwrap();
            let op = if value.starts_with('+') { "list_append" } else { "set" };
            format!(r#"{{"op":"{op}","key":{key},"field":"{field}","new":"{value}"}}"#)
        };
        let all: Vec<String> = says.split(' ').map(intent).collect();
        format!(r#"{{"format":3,"targets":[{{"file":"iteminfo.pabgb","intents":[{}]}}]}}"#, all.join(","))
    }

    /// The parts of a mod of `files` (name, changes), `*` before those in a set of several, and what stays beside them.
    fn parts(files: &[(&str, &str)]) -> (Option<PartsKind>, Vec<String>, Vec<String>) {
        let tmp = tempfile::tempdir().unwrap();
        for (name, says) in files {
            std::fs::write(tmp.path().join(name), if says.contains('=') { sets_of(says) } else { (*says).into() })
                .unwrap();
        }
        let found = split(tmp.path()).unwrap();
        let shown = |part: &Part| {
            assert_eq!(std::fs::read_dir(tmp.path().join(&part.folder)).unwrap().count(), 1);
            part.one_of.as_ref().map_or(part.folder.clone(), |set| format!("{set}: {}", part.folder))
        };
        let list = found.iter().flat_map(|parts| &parts.list).map(shown).collect();
        let entries = std::fs::read_dir(tmp.path()).unwrap().flatten().filter(|e| e.path().is_file());
        let mut left: Vec<String> = entries.map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        (found.map(|parts| parts.kind), list, left)
    }

    #[test]
    fn files_that_change_the_same_are_variants_and_the_rest_stays() {
        let files = [
            ("x10.json", "1.a=10 2.a=10"),
            ("x2.json", "1.a=2 2.a=2"),
            ("Speed.json", "7.b=1"),
            ("readme.txt", "Pick"),
        ];
        let (kind, list, left) = parts(&files);
        assert_eq!((kind, list), (Some(PartsKind::Variants), vec!["x2".into(), "x10".into()]));
        assert_eq!(left, ["Speed.json", "readme.txt"]);
    }

    #[test]
    fn one_of_each_of_several_sets_can_be_on() {
        let cost = [("spirit_cost_25pct.json", "1.a=1 2.a=1"), ("spirit_cost_50pct.json", "1.a=2 2.a=2")];
        let regen = [("spirit_regen_x2.json", "1.b=1"), ("spirit_regen_x5.field.json", "1.b=2")];
        let (kind, list, _) = parts(&[cost, regen].concat());
        assert_eq!(kind, Some(PartsKind::Modules));
        let want =
            ["spirit_cost: spirit_cost_25pct", "spirit_cost: spirit_cost_50pct", "spirit_regen: spirit_regen_x2"];
        assert_eq!((&list[..3], &*list[3]), (&want.map(String::from)[..], "spirit_regen: spirit_regen_x5"));
    }

    #[test]
    fn sets_that_begin_alike_have_names_of_their_own() {
        let cost = [("My cost 25.json", "1.a=1 2.a=1"), ("My cost 50.json", "1.a=2 2.a=2")];
        let regen = [("My regen.json", "1.b=1"), ("My speed.json", "1.b=2")];
        let jump = [("My jump.json", "1.c=1"), ("My leap.json", "1.c=2")];
        let sets: std::collections::BTreeSet<String> = parts(&[cost, regen, jump].concat())
            .1
            .iter()
            .map(|part| part.split_once(": ").unwrap().0.to_owned())
            .collect();
        assert_eq!(sets.into_iter().collect::<Vec<_>>(), ["My cost", "My jump", "My regen"]);
    }

    #[test]
    fn a_file_with_all_of_another_replaces_it() {
        let files = [("Both.json", "1.a=1 2.a=1 3.b=1"), ("Only a.json", "1.a=1 2.a=1"), ("Only b.json", "3.b=1")];
        assert_eq!(parts(&files).1, ["Both", "Only a", "Only b"]);
    }

    #[test]
    fn files_that_add_to_a_list_and_repeat_a_change_replace_each_other() {
        assert_eq!(parts(&[("5.json", "1.a=1 5.list=+5"), ("40.json", "1.a=1 5.list=+40")]).1, ["5", "40"]);
    }

    #[test]
    fn files_that_belong_together_stay_together() {
        let none = |files: &[(&str, &str)]| assert_eq!(parts(files).0, None, "{files:?}");
        none(&[("Horse.json", "1.a=1 2.a=1 9.c=1"), ("Pet.json", "3.a=1 4.a=1 9.c=2")]);
        none(&[("Shop.json", "5.list=+1"), ("Shop 2.json", "5.list=+2")]);
        let many: Vec<String> = (0..40).map(|n| format!("{n}.a=1")).collect();
        none(&[("All.json", &many.join(" ")), ("Correction.json", "3.a=2 4.a=2")]);
        none(&[("a.json", r#"{"title":"no change"}"#), ("b.json", r#"{"title":"no change"}"#)]);
        none(&[("ui.json", "1.a=1"), ("character.json", "1.a=2")]);
    }

    #[test]
    fn changes_of_bytes_count_by_their_place() {
        let patch = |to: &str| {
            format!(
                r#"{{"patches":[{{"game_file":"a.pabgb","changes":[{{"offset":7,"original":"00","patched":"{to}"}}]}}]}}"#
            )
        };
        assert_eq!(parts(&[("One.json", &patch("01")), ("Two.json", &patch("02"))]).1, ["One", "Two"]);
        for on in [r#"{"dmm_always_on":true,"#, r#"{"modinfo":{"dmm_always_on":true},"#] {
            let always = patch("03").replacen('{', on, 1);
            let files = [("Always.json", &*always), ("One.json", &patch("01")), ("Two.json", &patch("02"))];
            assert_eq!(parts(&files).1, ["One", "Two"], "beside whichever is chosen");
        }
    }
}
