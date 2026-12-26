//! Mods' changes to the game's tables (DMM's JSON of format 3), made in the tables the game gets:
//!
//! ```json
//! { "format": 3, "targets": [{ "file": "iteminfo.pabgb", "intents": [
//!   { "op": "set", "entry": "Some_Helm", "key": 14510, "field": "max_stack_count", "new": 5 } ] }] }
//! ```
//!
//! - `<table>.pabgb`: a data table ([`info`], whose values [`record`] writes);
//! - `localizationstring_<language>.paloc`: the game's texts ([`texts`]);
//! - a path ending in `.pappt`: the part prefabs ([`prefabs`]).
//!
//! The mods' changes are made in the order of the mod list, each in what the ones before it left. One that can't be
//! made is said and left out; the others are made, but for those that name a record the same mod couldn't add: a shop
//! would sell, or an enemy carry, an item the game doesn't have ([`Missing`]).

pub mod info;
pub mod prefabs;
pub mod record;
pub mod texts;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use serde_json::Value;
use stroma_game_api::{step, Progress, Result};

use crate::exe::{run, Exe};
use crate::packs::Packed;
use info::{Editor, Table};

/// Every text file of the game, as [`crate::packs::find`] is asked for it.
const ALL_TEXTS: &str = "*.paloc";

/// The changes one mod's file has for one of the game's.
pub struct Change<'a> {
    /// The mod's place in the load order.
    pub order: usize,
    /// The mod.
    pub from: &'a str,
    /// Its file.
    pub file: &'a str,
    /// The game's, as DMM names it.
    pub target: String,
    /// What the mod's file says.
    pub json: Rc<Value>,
}

impl Change<'_> {
    /// Its changes to the target.
    pub fn each(&self) -> impl Iterator<Item = &Value> {
        let targets = self.json["targets"].as_array().into_iter().flatten();
        let own = targets.filter(|t| t["file"].as_str() == Some(&self.target));
        own.flat_map(|t| t["intents"].as_array().into_iter().flatten())
    }
}

/// Whether a change was made, or why not.
type Made = std::result::Result<(), String>;

/// The records each mod couldn't add.
#[derive(Default)]
struct Missing(RefCell<HashMap<String, ByKey>>);

/// By the record's key: the changes that couldn't add it. (A mod may try again in another way: from another record.)
type ByKey = HashMap<u64, Vec<Failed>>;

/// A change that couldn't add its record: the table it was for, the change, and why.
struct Failed {
    table: String,
    change: Value,
    why: String,
}

/// Lower keys aren't looked for in what a change says: they could as well be an amount.
const TELLING: u64 = 1000;

impl Missing {
    /// `change` of the mod `from` can't be made in `table`: if it adds a record, there is none.
    fn note(&self, from: &str, table: &str, change: &Value, why: &str) {
        if let Some(key) = added(change).filter(|key| *key >= TELLING) {
            let mut all = self.0.borrow_mut();
            let of_it = all.entry(from.to_owned()).or_default().entry(key).or_default();
            if !of_it.iter().any(|failed| failed.table == table && failed.change == *change) {
                of_it.push(Failed { table: table.to_owned(), change: change.clone(), why: why.to_owned() });
            }
        }
    }

    /// `change` of the mod `from` was made in `table`: a record it adds is there now, whatever failed before.
    fn made(&self, from: &str, table: &str, change: &Value) {
        let Some(key) = added(change) else { return };
        if let Some(keys) = self.0.borrow_mut().get_mut(from) {
            if let Some(of_it) = keys.get_mut(&key) {
                of_it.retain(|failed| failed.table != table);
                if of_it.is_empty() {
                    keys.remove(&key);
                }
            }
        }
    }

    /// Why `change` of the mod `from` can't add its record to `table`, when that is known already.
    fn refused(&self, from: &str, table: &str, change: &Value) -> Option<String> {
        let all = self.0.borrow();
        let of_it = all.get(from)?.get(&added(change)?)?;
        of_it.iter().find(|failed| failed.table == table && failed.change == *change).map(|failed| failed.why.clone())
    }

    /// The missing record that `change` of the mod `from` names in what it puts into the game.
    fn needed(&self, from: &str, change: &Value) -> Option<u64> {
        fn named(value: &Value, keys: &ByKey) -> Option<u64> {
            match value {
                Value::Array(all) => all.iter().find_map(|value| named(value, keys)),
                Value::Object(all) => all.values().find_map(|value| named(value, keys)),
                value => value.as_u64().filter(|number| keys.contains_key(number)),
            }
        }
        let missing = self.0.borrow();
        let keys = missing.get(from)?;
        ["new", "value", "patches", "template"].iter().find_map(|name| named(&change[*name], keys))
    }
}

/// The key of the record `change` adds, if it adds one.
fn added(change: &Value) -> Option<u64> {
    let adds = matches!(change["op"].as_str(), Some("clone_record" | "new_record"));
    change["new_key"].as_u64().filter(|_| adds)
}

/// Why a change isn't tried.
enum Stopped {
    /// The record it adds couldn't be added before.
    Refused(String),
    /// It names this missing record.
    Needs(u64),
}

/// The changes one after the other, and why some can't be made: for each mod's file the first reason stands for all.
struct Changes<'c> {
    of: Vec<&'c Change<'c>>,
    /// The game's file, as the user knows it.
    name: String,
    missing: &'c Missing,
}

impl Changes<'_> {
    fn make(&self, notes: &mut Vec<String>, mut make: impl FnMut(&Change, &Value) -> Made) {
        self.make_runs(notes, |_, _| false, |change, run| run.iter().map(|each| make(change, each)).collect());
    }

    /// As [`Self::make`], those after one another that `go` together in one go.
    fn make_runs(
        &self,
        notes: &mut Vec<String>,
        go: impl Fn(&Value, &Value) -> bool,
        mut make: impl FnMut(&Change, &[&Value]) -> Vec<Made>,
    ) {
        for change in &self.of {
            let all: Vec<&Value> = change.each().collect();
            // (what stands for all is a change's own reason, before that it needs another)
            let (mut failed, mut own, mut need) = (0, None, None);
            for run in all.chunk_by(|one, other| go(one, other)) {
                let stopped: Vec<_> = run.iter().map(|each| self.stopped(change, each)).collect();
                let left: Vec<&Value> =
                    run.iter().zip(&stopped).filter(|(_, by)| by.is_none()).map(|(each, _)| *each).collect();
                let mut tried = if left.is_empty() { Vec::new() } else { make(change, &left) }.into_iter();
                for (each, stopped) in run.iter().zip(stopped) {
                    let needs = matches!(stopped, Some(Stopped::Needs(_)));
                    let why = match stopped {
                        Some(Stopped::Needs(key)) => Some(format!("it needs {key}, which can't be added")),
                        Some(Stopped::Refused(why)) => Some(why),
                        None => {
                            let outcome = tried.next();
                            if matches!(outcome, Some(Ok(()))) {
                                self.missing.made(change.from, &self.name, each);
                            }
                            outcome.and_then(Made::err)
                        }
                    };
                    let Some(why) = why else { continue };
                    if needs {
                        self.missing.note(change.from, &self.name, each, &why);
                    }
                    // (the mod expects an optional one not to fit every version of the game)
                    if each["optional"] != true {
                        failed += 1;
                        if needs { &mut need } else { &mut own }.get_or_insert(why);
                    }
                }
            }
            let first = own.or(need);
            let all = all.len();
            if let Some(first) = first {
                let many = if all == 1 { "its change".into() } else { format!("{failed} of its {all} changes") };
                let first = if failed == 1 { first } else { format!("the first: {first}") };
                notes
                    .push(format!("{}: {}: {many} to {} can't be made ({first})", change.from, change.file, self.name));
            }
        }
    }

    /// None of them can be made.
    fn refuse(&self, notes: &mut Vec<String>, why: &str) {
        self.make(notes, |change, each| {
            self.missing.note(change.from, &self.name, each, why);
            Err(why.to_owned())
        });
    }

    /// Why `each` of `change` isn't even tried.
    fn stopped(&self, change: &Change, each: &Value) -> Option<Stopped> {
        let refused = self.missing.refused(change.from, &self.name, each).map(Stopped::Refused);
        refused.or_else(|| self.missing.needed(change.from, each).map(Stopped::Needs))
    }

    /// How many of them name a record that is missing by now.
    fn in_need(&self) -> usize {
        let needs = |change: &Change, each: &Value| matches!(self.stopped(change, each), Some(Stopped::Needs(_)));
        let of = |change: &&Change| change.each().filter(|each| needs(change, each)).count();
        self.of.iter().map(of).sum()
    }
}

/// The game's files that the changes to `target` need, by name.
pub fn names(target: &str) -> Vec<String> {
    let target = target.to_ascii_lowercase().replace('\\', "/");
    let name = target.rsplit('/').next().unwrap_or_default();
    match name.rsplit_once('.') {
        Some((table, "pabgb" | "staticinfobody")) => ["header", "body"].map(|part| pattern(table, part)).into(),
        Some((_, "paloc")) => vec![ALL_TEXTS.to_owned()],
        _ => vec![name.to_owned()],
    }
}

/// The files of a data table, its DLCs' too, as [`crate::packs::find`] is asked for them.
fn pattern(table: &str, part: &str) -> String {
    format!("{table}*.staticinfo{part}")
}

/// A packed file's name without its folder.
fn name_of(file: &Packed) -> &str {
    file.path.rsplit('\\').next().unwrap_or(&file.path)
}

/// The game, for [`make`].
pub struct Game<'a> {
    /// Its exe.
    pub exe: &'a Path,
    /// Its packed files by name.
    pub named: &'a dyn Fn(&str) -> &'a [Packed],
    /// A packed file as the mods have it so far.
    pub now: &'a dyn Fn(&Packed) -> Result<Vec<u8>>,
}

/// The files that `changes` (in the order they are made in) change, by path. What can't be changed is said in `notes`.
///
/// # Errors
/// The game's files can't be read.
pub fn make(
    changes: &[Change],
    game: &Game,
    notes: &mut Vec<String>,
    progress: Progress,
) -> Result<Vec<(String, Vec<u8>)>> {
    let mut targets: BTreeMap<String, Vec<&Change>> = BTreeMap::new();
    for change in changes {
        targets.entry(change.target.to_ascii_lowercase()).or_default().push(change);
    }
    let missing = Missing::default();
    let targets: Vec<(String, Changes)> = targets
        .into_iter()
        .map(|(target, of)| {
            let short = target.rsplit(['/', '\\']).next().unwrap_or(&target).to_owned();
            let name = short.rsplit_once('.').map_or(&*short, |(name, _)| name).to_owned();
            (short, Changes { of, name, missing: &missing })
        })
        .collect();
    // (those that add records first, as the others may name them; and once more, each that had a change made which names
    // one that turned out to be missing)
    let adds = |changes: &Changes| changes.of.iter().any(|change| change.each().any(|each| added(each).is_some()));
    let (mut next, others): (Vec<usize>, Vec<usize>) = (0..targets.len()).partition(|&at| adds(&targets[at].1));
    next.extend(others);
    let mut done: BTreeMap<usize, (usize, Files, Vec<String>)> = BTreeMap::new();
    let (mut exe, mut kinds) = (None, HashMap::new());
    while !next.is_empty() {
        for at in std::mem::take(&mut next) {
            let (short, changes) = &targets[at];
            step(
                progress,
                [0.0, 1.0],
                done.len().min(targets.len() - 1),
                targets.len(),
                &format!("Editing {}", changes.name),
            )?;
            let (in_need, mut said) = (changes.in_need(), Vec::new());
            let files = table(short, changes, game, (&mut exe, &mut kinds), &mut said, progress)?;
            done.insert(at, (in_need, files, said));
        }
        next.extend(done.iter().filter(|(at, (in_need, ..))| targets[**at].1.in_need() > *in_need).map(|(at, _)| *at));
    }
    let mut made = Vec::new();
    for (_, files, said) in done.into_values() {
        made.extend(files);
        notes.extend(said);
    }
    Ok(made)
}

/// Changed files of the game: path and content.
type Files = Vec<(String, Vec<u8>)>;

/// Which files have which kind of text: see [`texts`].
type Kinds = HashMap<u64, Vec<String>>;

/// The game's file called `short` with the changes. `exe` and `kinds` are kept for the next.
fn table(
    short: &str,
    changes: &Changes,
    game: &Game,
    (exe, kinds): (&mut Code, &mut Kinds),
    notes: &mut Vec<String>,
    progress: Progress,
) -> Result<Files> {
    let (name, end) = short.rsplit_once('.').unwrap_or((short, ""));
    match end {
        "pabgb" | "staticinfobody" => info(name, changes, game, exe, notes, progress),
        "paloc" => texts(name.rsplit('_').next().unwrap_or_default(), changes, game, kinds, notes),
        "pappt" => {
            let Some(file) = (game.named)(short).first() else {
                changes.refuse(notes, "the game has no such table");
                return Ok(Vec::new());
            };
            let table = prefabs(&(game.now)(file)?, changes, notes);
            Ok(table.map(|table| (file.path.clone(), table)).into_iter().collect())
        }
        _ => {
            changes.refuse(notes, "it isn't a table this version of Stroma knows");
            Ok(Vec::new())
        }
    }
}

/// The game's exe and what is known of its code, read when the first table needs it; None when it can't be.
type Code = Option<Option<(Exe, run::Known, Vec<(String, u64)>)>>;

/// A data table's two files with the changes.
fn info(
    table: &str,
    changes: &Changes,
    game: &Game,
    code: &mut Code,
    notes: &mut Vec<String>,
    progress: Progress,
) -> Result<Files> {
    // (the game's own part, then the DLCs'; a DLC that has nothing for it has no body)
    let files = |part| {
        let start = format!("{table}.");
        let mut files: Vec<_> =
            (game.named)(&pattern(table, part)).iter().filter(|p| name_of(p).starts_with(&start)).collect();
        files.sort_by_key(|p| (name_of(p).len(), &p.path));
        files
    };
    let (headers, bodies) = (files("header"), files("body"));
    let mut pairs = Vec::new();
    let mut parts: Vec<Table> = Vec::new();
    for body in bodies {
        let of_it = body.path.strip_suffix("body").map(|p| format!("{p}header"));
        let Some(header) = headers.iter().find(|h| Some(&h.path) == of_it.as_ref()) else { continue };
        let part = Table::read(&(game.now)(header)?, &(game.now)(body)?);
        let Some(part) = part.filter(|part| parts.first().map_or(part.counts(), |first| first.like(part))) else {
            changes.refuse(notes, "the table isn't laid out as this version of Stroma knows");
            return Ok(Vec::new());
        };
        parts.push(part);
        pairs.push([header.path.clone(), body.path.clone()]);
    }
    if parts.is_empty() {
        changes.refuse(notes, "the game has no such table");
        return Ok(Vec::new());
    }
    let code = code.get_or_insert_with(|| {
        let exe = Exe::read(game.exe).map_err(|why| notes.push(why.to_string())).ok()?;
        let readers = exe.record_readers();
        Some((exe, run::Known::default(), readers))
    });
    let reader = code.as_mut().and_then(|(exe, known, readers)| {
        let reader = reader_of(table, readers, |at| {
            parts.iter().flat_map(Table::samples).all(|r| run::read(exe, known, at, r).is_ok())
        })?;
        Some((exe, known, reader))
    });
    let Some((exe, known, reader)) = reader else {
        changes.refuse(notes, "how the game reads the table isn't known");
        return Ok(Vec::new());
    };
    // (each thread that reads takes what one before it learned of the exe)
    let learned = Mutex::new(vec![std::mem::take(known)]);
    let of_exe = || learned.lock().unwrap_or_else(PoisonError::into_inner);
    let read = |record: &[u8]| {
        // (stopped: nothing is read any more, so the rest is over at once; what came of it is dropped below)
        progress(0.0, "").map_err(|e| e.to_string())?;
        let mut known = of_exe().pop().unwrap_or_default();
        let read = run::read(exe, &mut known, reader, record);
        of_exe().push(known);
        read
    };
    let mut editor = Editor::new(parts, &read);
    let name = |change: &Value| change["field"].as_str().map(str::to_owned);
    let are_newer = |by: &Change| by.each().filter_map(name).any(|n| record::are_newer([&*n].into_iter()));
    let newer: Vec<bool> = changes.of.iter().map(|by| table == "characterinfo" && are_newer(by)).collect();
    let edit = |editor: &mut Editor, by: &Change, run: &[&Value]| -> Vec<Made> {
        if !changes.of.iter().zip(&newer).any(|(of, newer)| *newer && std::ptr::eq(*of, by)) {
            return editor.edit_all(by.from, run);
        }
        let named = |change: &Value| {
            let mut change = change.clone();
            if let Some(name) = name(&change) {
                change["field"] = record::newer(&name)?.into();
            }
            if let Some(asked) = change["match"].as_object() {
                let newer = asked.iter().map(|(path, asked)| {
                    let own = path.starts_with('$') || path == "key" || path == "string_key";
                    Ok((if own { path.clone() } else { record::newer(path)?.to_owned() }, asked.clone()))
                });
                change["match"] = newer.collect::<std::result::Result<serde_json::Map<_, _>, String>>()?.into();
            }
            Ok(change)
        };
        let named: Vec<std::result::Result<Value, String>> = run.iter().map(|change| named(change)).collect();
        if named.iter().all(std::result::Result::is_ok) {
            return editor.edit_all(by.from, &named.iter().flatten().collect::<Vec<_>>());
        }
        named.into_iter().map(|change| editor.edit(by.from, &change?)).collect()
    };
    changes.make_runs(notes, Editor::go_together, |by, run| {
        let made = edit(&mut editor, by, run);
        for (each, why) in run.iter().zip(&made).filter_map(|(each, made)| Some((each, made.as_ref().err()?))) {
            // (the game may have one of that key: then that is what the others name)
            if !added(each).is_some_and(|key| editor.has(key)) {
                changes.missing.note(by.from, table, each, why);
            }
        }
        made
    });
    progress(0.0, "")?;
    let parts = match editor.done() {
        Ok(parts) => parts,
        Err(why) => {
            changes.refuse(notes, &why);
            return Ok(Vec::new());
        }
    };
    let written: Option<Vec<_>> = parts.iter().map(Table::write).collect();
    let Some(written) = written else {
        changes.refuse(notes, "the table would get too big");
        return Ok(Vec::new());
    };
    Ok(pairs.into_iter().zip(written).flat_map(|(paths, files)| paths.into_iter().zip(files)).collect())
}

/// The reader of `table`: the one for a class named like it, else the only one that `reads` its records.
fn reader_of(table: &str, readers: &[(String, u64)], mut reads: impl FnMut(u64) -> bool) -> Option<u64> {
    // (this one is named like none)
    let table = if table == "equipslotinfo" { "equipinfo" } else { table };
    let like = |class: &str| {
        let class = class.to_ascii_lowercase();
        class.strip_suffix("info").unwrap_or(&class) == table.strip_suffix("info").unwrap_or(table)
    };
    if let Some((_, reader)) = readers.iter().filter(|r| like(&r.0)).find(|r| reads(r.1)) {
        return Some(*reader);
    }
    let mut fit = readers.iter().filter(|r| reads(r.1));
    let only = fit.next()?;
    fit.all(|other| other.0 == only.0).then_some(only.1)
}

/// A file of texts, as it is in the game and read.
type Opened<'f> = (&'f Packed, Vec<u8>, Vec<texts::Text>);

/// The text files of a language with the changes. `kinds`: which files have which kind of text, the game's own first, then
/// the DLCs'.
fn texts(
    language: &str,
    changes: &Changes,
    game: &Game,
    kinds: &mut Kinds,
    notes: &mut Vec<String>,
) -> Result<Vec<(String, Vec<u8>)>> {
    let own = |p: &&Packed| p.path.rsplit('\\').nth(1) == Some(language);
    let mut files: Vec<&Packed> = (game.named)(ALL_TEXTS).iter().filter(own).collect();
    files.sort_by_key(|file| name_of(file).len());
    if kinds.is_empty() {
        for file in &files {
            let kind = texts::read(&file.read()?).and_then(|texts| texts.first().map(|t| t.kind));
            if let Some(kind) = kind {
                kinds.entry(kind).or_default().push(name_of(file).to_owned());
            }
        }
    }
    // (by kind, the files open: as they were, and their texts)
    let mut open: BTreeMap<u64, Vec<Opened>> = BTreeMap::new();
    let mut failed = None;
    changes.make(notes, |_, change| {
        let op = change["op"].as_str().unwrap_or("set");
        if op != "set" && op != "new_record" {
            return Err(format!("{op} isn't a change this version of Stroma knows"));
        }
        let kind = change["key"].as_u64().ok_or("it doesn't say what kind of text it is")?;
        let entry = change["entry"].as_str().ok_or("it doesn't say which text")?;
        let text = change["new"].as_str().or_else(|| change["value"].as_str()).ok_or("it has no text")?;
        if let std::collections::btree_map::Entry::Vacant(new) = open.entry(kind) {
            let names = kinds.get(&kind).map_or(&[][..], Vec::as_slice);
            let mut of_kind = Vec::new();
            for file in names.iter().filter_map(|name| files.iter().find(|f| name_of(f) == name)) {
                let bytes = (game.now)(file).map_err(|why| {
                    let said = why.to_string();
                    failed.get_or_insert(why);
                    said
                })?;
                let texts = texts::read(&bytes).ok_or("the texts aren't laid out as this version of Stroma knows")?;
                of_kind.push((*file, bytes, texts));
            }
            new.insert(of_kind);
        }
        let of_kind = open.get_mut(&kind).into_iter().flatten();
        let mut none = true;
        for (i, (_, _, texts)) in of_kind.enumerate() {
            none = false;
            // (a DLC has its own wording of some of the game's)
            if i == 0 || texts::has(texts, entry) {
                texts::set(texts, kind, entry, text)?;
            }
        }
        if none {
            return Err(format!("the game has no texts of kind {kind} in this language"));
        }
        Ok(())
    });
    if let Some(why) = failed {
        return Err(why);
    }
    let files = open.into_values().flatten();
    Ok(files.filter_map(|(file, bytes, texts)| Some((file.path.clone(), texts::write(&bytes, &texts)?))).collect())
}

/// The part prefab table with the changes.
fn prefabs(table: &[u8], changes: &Changes, notes: &mut Vec<String>) -> Option<Vec<u8>> {
    let mut entries = Vec::new();
    changes.make(notes, |_, change| {
        if change["op"] != "list_append" || change["field"] != "primary" {
            return Err("it isn't a list_append to primary".into());
        }
        let new = change.get("new").or_else(|| change.get("value")).ok_or("it has no entry")?;
        for new in new.as_array().map_or(std::slice::from_ref(new), Vec::as_slice) {
            entries.push(prefabs::entry(new)?);
        }
        Ok(())
    });
    let table = prefabs::add(table, &entries);
    if table.is_none() {
        changes.refuse(notes, "the table isn't laid out as this version of Stroma knows");
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_names_a_record_that_is_missing_isnt_made() {
        let json = serde_json::json!({"targets": [{"file": "shops", "intents": [
            {"op": "clone_record", "source_key": 1, "new_key": 5001, "patches": [{"path": "list", "new": [{"item": 5000}]}]},
            {"op": "list_append", "key": 3, "field": "rows", "new": {"drops": 5001}},
            {"op": "set", "key": 5000, "field": "count", "new": 7},
            {"op": "set", "key": 3, "field": "count", "new": 7, "label": "beside 5000"}]}]});
        let change =
            |from| Change { order: 0, from, file: "a.json", target: "shops".into(), json: Rc::new(json.clone()) };
        let (one, two, missing) = (change("One"), change("Two"), Missing::default());
        let changes = Changes { of: vec![&one, &two], name: "shops".into(), missing: &missing };
        let clone = |key: u64| serde_json::json!({"op": "clone_record", "new_key": key});
        missing.note("One", "items", &clone(7), "why");
        assert_eq!(changes.in_need(), 0, "an amount");
        missing.note("One", "items", &clone(5000), "why");
        assert_eq!(changes.in_need(), 1);
        let (mut notes, mut made) = (Vec::new(), Vec::new());
        changes.make(&mut notes, |by, each| {
            made.push((by.from.to_owned(), each["op"].as_str().unwrap_or_default().to_owned()));
            Ok(())
        });
        let pair = |from: &str, op: &str| (from.to_owned(), op.to_owned());
        assert_eq!(made[..2], [pair("One", "set"), pair("One", "set")], "nor what names the one that names it");
        assert_eq!(made.len(), 6, "the other mod's are its own");
        assert_eq!(
            notes,
            ["One: a.json: 2 of its 4 changes to shops can't be made (the first: it needs 5000, which can't be added)"]
        );
    }

    #[test]
    fn a_record_added_in_another_way_isnt_missing() {
        let clone = |source: u64| serde_json::json!({"op": "clone_record", "source_key": source, "new_key": 5000});
        let json = serde_json::json!({"targets": [{"file": "items", "intents": [
            clone(1), {"op": "set", "key": 3, "field": "gives", "new": 5000}, clone(2),
            {"op": "set", "key": 4, "field": "gives", "new": 5000}]}]});
        let change = Change { order: 0, from: "One", file: "a.json", target: "items".into(), json: Rc::new(json) };
        let missing = Missing::default();
        let changes = Changes { of: vec![&change], name: "items".into(), missing: &missing };
        for _again in 0..2 {
            let (mut notes, mut made) = (Vec::new(), Vec::new());
            changes.make(&mut notes, |by, each| {
                if each["source_key"] == 1 {
                    missing.note(by.from, "items", each, "there is no 1");
                    return Err("there is no 1".into());
                }
                made.push(each["source_key"].as_u64().or(each["key"].as_u64()).unwrap_or_default());
                Ok(())
            });
            assert_eq!(made, [2, 4], "the second way is tried, and what comes after it finds the record");
            assert_eq!(changes.in_need(), 0);
            assert_eq!(notes.len(), 1, "{notes:?}");
        }
    }

    /// On the game itself: `STROMA_GAME_EXE` names its exe. Run after each game update (`--ignored`).
    #[test]
    #[ignore = "needs the game"]
    fn the_installed_games_data_tables_are_known() {
        let exe = std::env::var("STROMA_GAME_EXE").expect("STROMA_GAME_EXE names the game's exe");
        let game = Path::new(&exe).ancestors().nth(2).expect("(in bin64)");
        let asked = ["*.staticinfoheader", "*.staticinfobody", ALL_TEXTS].map(str::to_owned);
        let found = crate::packs::find(game, &asked.clone().into(), &|_, _| Ok(())).unwrap();
        for file in &found[ALL_TEXTS] {
            assert!(texts::read(&file.read().unwrap()).is_some(), "{}", file.path);
        }
        let exe = Exe::read(Path::new(&exe)).unwrap();
        let (readers, mut known) = (exe.record_readers(), run::Known::default());
        let mut unknown = Vec::new();
        for body in &found[&asked[1]] {
            let header = body.path.replace(".staticinfobody", ".staticinfoheader");
            let header = found[&asked[0]].iter().find(|h| h.path == header).expect("(a pair)");
            let name = name_of(body).trim_end_matches(".staticinfobody");
            let Some(table) = Table::read(&header.read().unwrap(), &body.read().unwrap()) else {
                unknown.push(format!("{name}: its layout"));
                continue;
            };
            let reads = |at| table.samples().all(|r| run::read(&exe, &mut known, at, r).is_ok());
            if reader_of(name.split('.').next().unwrap(), &readers, reads).is_none() {
                unknown.push(format!("{name}: its reader"));
            }
        }
        println!("{} tables, not known: {unknown:#?}", found[&asked[1]].len());
        // (the ones mods change so far)
        for name in [
            "characterinfo",
            "equipslotinfo",
            "inventory",
            "iteminfo",
            "itemuseinfo",
            "knowledgeinfo",
            "storeinfo",
            "stringinfo",
        ] {
            assert!(!unknown.iter().any(|u| u.split(['.', ':']).next() == Some(name)), "{name}");
        }
    }

    /// The tables made from mods (`STROMA_MADE`: the folder they are in), every record of them read as the game
    /// (`STROMA_GAME_EXE`) reads it.
    #[test]
    #[ignore = "needs the game"]
    fn the_tables_made_from_mods_read_in_the_installed_game() {
        let of = |name| std::env::var(name).unwrap_or_else(|_| panic!("{name} names it"));
        let exe = Exe::read(Path::new(&of("STROMA_GAME_EXE"))).unwrap();
        let (readers, mut known) = (exe.record_readers(), run::Known::default());
        let mut wrong = Vec::new();
        for body in std::fs::read_dir(of("STROMA_MADE")).unwrap().map(|f| f.unwrap().path()) {
            if body.extension().is_none_or(|e| e != "staticinfobody") {
                continue;
            }
            let name = body.file_stem().unwrap().to_str().unwrap();
            let read = |path: &Path| std::fs::read(path).unwrap();
            let table = Table::read(&read(&body.with_extension("staticinfoheader")), &read(&body)).expect(name);
            let reads = |at| table.samples().all(|r| run::read(&exe, &mut known, at, r).is_ok());
            let reader = reader_of(name.split('.').next().unwrap(), &readers, reads).expect(name);
            let bad = table.all().filter(|(_, record)| run::read(&exe, &mut known, reader, record).is_err());
            let failed: Vec<_> = bad.map(|(record, _)| String::from_utf8_lossy(record).into_owned()).collect();
            println!("{name}: {} records, {} not read", table.all().count(), failed.len());
            wrong.extend(failed);
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }
}
