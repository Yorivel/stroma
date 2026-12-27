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
//! A DLC has tables of its own beside the game's ([`info`]). A change to `iteminfo.pabgb` is made in both, one to
//! `iteminfo.dlc_01.pabgb` in the DLC's alone.
//!
//! A mod can bring a whole copy of a table or of a file of texts too: what it has otherwise than the game's is made in the
//! game's, in the mod's place in the list ([`copies`]).
//!
//! The mods' changes are made in the order of the mod list, each in what the ones before it left. One that can't be
//! made is said and left out; the others are made, but for those that name a record the same mod couldn't add: a shop
//! would sell, or an enemy carry, an item the game doesn't have ([`Missing`]).

pub mod buffs;
pub mod copies;
pub mod forms;
mod gone;
pub mod info;
pub mod older;
pub mod prefabs;
pub mod record;
mod shops;
pub mod texts;

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::Path;
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use serde_json::Value;
use stroma_game_api::{step, Progress, Result};

use crate::exe::{run, Exe};
use crate::packs::Packed;
use copies::{Contrary, Copy, Said, Whole};
use info::{Editor, Table};
pub use older::{placed, Seen};
use shops::Goods;

/// Every text file of the game, as [`crate::packs::find`] is asked for it.
const ALL_TEXTS: &str = "*.paloc";
/// What mods call a language's texts, before the language.
const TEXTS: &str = "localizationstring_";

/// The changes one mod's file has for one of the game's.
pub struct Change<'a> {
    /// The mod's place in the load order.
    pub order: usize,
    /// The mods the user's rules let it win over.
    pub over: &'a [usize],
    /// The mod.
    pub from: &'a str,
    /// Its file.
    pub file: &'a str,
    /// Where that is on the disk.
    pub source: &'a Path,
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

    /// The table it names, as the user knows it: without its folder and ending.
    fn table(&self) -> String {
        let short = file_of(&self.target);
        short.rsplit_once('.').map_or(&*short, |(name, _)| name).to_owned()
    }
}

/// The name of the file `target` names, without its folder. The texts of a language are one however a mod names them: by the
/// language, or by one of the game's files in its folder (`…/eng/item.paloc`). The kind each change gives says which.
fn file_of(target: &str) -> String {
    let target = target.to_ascii_lowercase();
    let mut parts = target.rsplit(['/', '\\']);
    let name = parts.next().unwrap_or_default();
    match parts.next() {
        Some(language) if name.rsplit_once('.').is_some_and(|n| n.1 == "paloc") && !name.starts_with(TEXTS) => {
            format!("{TEXTS}{language}.paloc")
        }
        _ => name.to_owned(),
    }
}

/// A table's name without the DLC it is of, and that: `iteminfo.dlc_01` is `iteminfo` and `dlc_01`.
fn of_dlc(table: &str) -> (&str, Option<&str>) {
    match table.split_once('.') {
        Some((base, dlc)) if dlc.starts_with("dlc") => (base, Some(dlc)),
        _ => (table, None),
    }
}

/// The table `target` is for, its DLCs' too: what changes one name meet in. (A file of texts is one with its ending.)
pub fn whole(target: &str) -> String {
    let short = file_of(target);
    match short.rsplit_once('.') {
        Some((_, "paloc")) | None => short,
        Some((table, _)) => of_dlc(table).0.to_owned(),
    }
}

/// What the mods' files for the packed file `path` come together with, in one order: a table's, its DLCs' too; for texts, one
/// file with its DLCs'.
pub fn together(path: &str) -> String {
    let name = file_name(path);
    match name.rsplit_once('.') {
        Some((stem, "paloc")) => format!("{} {}", file_of(path), of_dlc(stem).0),
        _ => whole(path),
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
                // (made in the game's own or a DLC's, there is one)
                of_it.retain(|failed| of_dlc(&failed.table).0 != of_dlc(table).0);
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
    /// The mods' whole copies of its files, in the order of the list.
    copies: Vec<&'c Copy<'c>>,
    /// The game's file, as the user knows it. (Each change may name a DLC's of it: [`Change::table`].)
    name: String,
    missing: &'c Missing,
    /// The keys of the items the mods add.
    items: &'c HashSet<u64>,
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
            let table = change.table();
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
                                self.missing.made(change.from, &table, each);
                            }
                            outcome.and_then(Made::err)
                        }
                    };
                    let Some(why) = why else { continue };
                    if needs {
                        self.missing.note(change.from, &table, each, &why);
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
                notes.push(format!("{}: {}: {many} to {table} can't be made ({first})", change.from, change.file));
            }
        }
    }

    /// None of them can be made.
    fn refuse(&self, notes: &mut Vec<String>, why: &str) {
        self.make(notes, |change, each| {
            self.missing.note(change.from, &change.table(), each, why);
            Err(why.to_owned())
        });
    }

    /// Why `each` of `change` isn't even tried.
    fn stopped(&self, change: &Change, each: &Value) -> Option<Stopped> {
        let refused = self.missing.refused(change.from, &change.table(), each).map(Stopped::Refused);
        refused.or_else(|| self.missing.needed(change.from, each).map(Stopped::Needs))
    }

    /// How many of them name a record that is missing by now. (What a whole copy names isn't known: all that are missing of its
    /// mod count, but for those of the table itself.)
    fn in_need(&self) -> usize {
        let mods: HashSet<&str> = self.copies.iter().map(|copy| copy.from).collect();
        let missing = self.missing.0.borrow();
        let elsewhere = |of_it: &&Vec<Failed>| of_it.iter().any(|failed| of_dlc(&failed.table).0 != self.name);
        let of_copies = mods.iter().filter_map(|from| missing.get(*from)).flat_map(HashMap::values);
        let of_copies = of_copies.filter(elsewhere).count();
        let needs = |change: &Change, each: &Value| matches!(self.stopped(change, each), Some(Stopped::Needs(_)));
        let of = |change: &&Change| change.each().filter(|each| needs(change, each)).count();
        of_copies + self.of.iter().map(of).sum::<usize>()
    }
}

/// The game's files that the changes to `target` need, by name.
pub fn names(target: &str) -> Vec<String> {
    let target = target.to_ascii_lowercase().replace('\\', "/");
    let name = target.rsplit('/').next().unwrap_or_default();
    match name.rsplit_once('.') {
        Some((table, "pabgb" | "staticinfobody" | "staticinfoheader")) => {
            // (a change to any table may name a condition; what a shop sells may be a DLC's)
            let table = of_dlc(table).0;
            let items = (table == SHOPS).then_some(ITEMS);
            [table, CONDITIONS]
                .into_iter()
                .chain(items)
                .flat_map(|table| ["header", "body"].map(|part| pattern(table, part)))
                .collect()
        }
        Some((_, "paloc")) => vec![ALL_TEXTS.to_owned()],
        _ => vec![name.to_owned()],
    }
}

/// Whether mods' whole copies of the game's `path` come together field by field ([`copies`]).
pub fn merges(path: &str) -> bool {
    let end = path.rsplit('.').next().unwrap_or_default();
    ["staticinfoheader", "staticinfobody", "paloc"].iter().any(|known| end.eq_ignore_ascii_case(known))
}

/// Whether it is a file of texts by its name.
fn is_texts(path: &str) -> bool {
    path.rsplit('.').next().is_some_and(|end| end.eq_ignore_ascii_case("paloc"))
}

/// Puts `copies` in the order they are made in: mod by mod, each one's of the game's own part before those of the DLCs', and the
/// file with the records before its header (it is the one to name).
pub fn sort(copies: &mut [Copy]) {
    copies.sort_by_cached_key(|copy| {
        let name = file_name(&copy.path);
        let (stem, end) = name.rsplit_once('.').unwrap_or((&name, ""));
        (copy.rank, stem.len(), stem.to_owned(), end == "staticinfoheader")
    });
}

/// A path's name without its folder, lower case.
fn file_name(path: &str) -> String {
    name_of_path(path).to_ascii_lowercase()
}

/// The files of the data table whose body is `target`, by name; none when it is something else.
pub fn parts(target: &str) -> Vec<String> {
    let target = target.to_ascii_lowercase();
    match name_of_path(&target).rsplit_once('.') {
        Some((table, "staticinfobody")) => ["header", "body"].map(|part| pattern(of_dlc(table).0, part)).into(),
        _ => Vec::new(),
    }
}

/// The table of the game's conditions.
const CONDITIONS: &str = "conditioninfo";

/// The table of its items.
const ITEMS: &str = "iteminfo";

/// The table of the shops.
const SHOPS: &str = "storeinfo";

/// The files of a data table, its DLCs' too, as [`crate::packs::find`] is asked for them.
fn pattern(table: &str, part: &str) -> String {
    format!("{table}*.staticinfo{part}")
}

/// A packed file's name without its folder.
fn name_of(file: &Packed) -> &str {
    name_of_path(&file.path)
}

fn name_of_path(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// The game, for [`make`].
pub struct Game<'a, 'n> {
    /// Its exe.
    pub exe: &'a Path,
    /// Its packed files by name.
    pub named: &'a dyn Fn(&str) -> &'a [Packed],
    /// A packed file as the mods have it so far.
    pub now: &'n dyn Fn(&Packed) -> Result<Vec<u8>>,
}

/// The files that `changes` and `copies` (both in the order they are made in) change, by path. What can't be changed is said
/// in `notes`. (A file mods have copies of and that isn't among them: it can't be told what they change in it.)
///
/// # Errors
/// The game's files can't be read.
pub fn make(
    changes: &[Change],
    copies: &[Copy],
    game: &Game,
    notes: &mut Vec<String>,
    progress: Progress,
) -> Result<Vec<(String, Vec<u8>)>> {
    let mut targets: BTreeMap<String, (Vec<&Change>, Vec<&Copy>)> = BTreeMap::new();
    for change in changes {
        // (a table is changed in one go, however mods name it, its DLCs' parts too: in the order of the list)
        let target = change.target.to_ascii_lowercase();
        let target = match (of_dlc(&change.table()), target.rsplit_once('.')) {
            ((base, _), Some((_, "pabgb" | "staticinfobody"))) => format!("{base}.pabgb"),
            (_, Some((_, "paloc"))) => file_of(&target),
            _ => target,
        };
        targets.entry(target).or_default().0.push(change);
    }
    for copy in copies {
        let target = if is_texts(&copy.path) { file_of(&copy.path) } else { format!("{}.pabgb", whole(&copy.path)) };
        targets.entry(target).or_default().1.push(copy);
    }
    let missing = Missing::default();
    let of_items = || targets.iter().filter(|(target, _)| whole(target) == ITEMS).map(|(_, of)| of);
    let mut items: HashSet<u64> =
        of_items().flat_map(|of| &of.0).flat_map(|change| change.each().filter_map(added)).collect();
    if of_items().any(|of| !of.1.is_empty()) {
        if let Ok(opened) = open(ITEMS, game)? {
            let copies: Vec<&Copy> = of_items().flat_map(|of| of.1.iter().copied()).collect();
            let wholes = copies::wholes(&copies, &opened.pairs, &opened.parts);
            let keys = wholes.iter().filter_map(|whole| whole.table.as_ref()).flat_map(Table::each).map(|r| r.0);
            items.extend(keys.filter(|key| opened.parts.iter().all(|part| part.record(*key).is_none())));
        }
    }
    let targets: Vec<(String, Changes)> = targets
        .into_iter()
        .map(|(target, (of, copies))| {
            let short = target.rsplit(['/', '\\']).next().unwrap_or(&target).to_owned();
            let name = short.rsplit_once('.').map_or(&*short, |(name, _)| name).to_owned();
            (short, Changes { of, copies, name, missing: &missing, items: &items })
        })
        .collect();
    // (those that add records first, as the others may name them; and once more, each that had a change made which names
    // one that turned out to be missing)
    let adds = |changes: &Changes| {
        !changes.copies.is_empty() || changes.of.iter().any(|change| change.each().any(|each| added(each).is_some()))
    };
    let (mut next, others): (Vec<usize>, Vec<usize>) = (0..targets.len()).partition(|&at| adds(&targets[at].1));
    next.extend(others);
    // (and the conditions before all, as any other may name one of those mods add)
    next.sort_by_key(|&at| targets[at].1.name != CONDITIONS);
    let conditions: RefCell<HashMap<String, Vec<u8>>> = RefCell::default();
    let now = |file: &Packed| match conditions.borrow().get(&file.path) {
        Some(made) => Ok(made.clone()),
        None => (game.now)(file),
    };
    let game = &Game { exe: game.exe, named: game.named, now: &now };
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
            // (made again, it is made of the game's own once more)
            if changes.name == CONDITIONS {
                conditions.borrow_mut().clear();
            }
            let files = table(short, changes, game, (&mut exe, &mut kinds), &mut said, progress)?;
            if changes.name == CONDITIONS {
                conditions.borrow_mut().extend(files.iter().cloned());
            }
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
        "paloc" => texts(name.strip_prefix(TEXTS).unwrap_or(name), changes, game, kinds, notes),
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

/// A data table as the mods have it so far: the game's own part, then the DLCs'.
struct Opened {
    parts: Vec<Table>,
    /// What each is called: `iteminfo`, `iteminfo.dlc_01`.
    named: Vec<String>,
    /// The paths of its header and body.
    pairs: Vec<[String; 2]>,
}

/// Reads the parts of `table`, or says why they can't be.
fn open(table: &str, game: &Game) -> Result<std::result::Result<Opened, &'static str>> {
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
    let mut named: Vec<String> = Vec::new();
    for body in bodies {
        let of_it = body.path.strip_suffix("body").map(|p| format!("{p}header"));
        let Some(header) = headers.iter().find(|h| Some(&h.path) == of_it.as_ref()) else { continue };
        let part = Table::read(&(game.now)(header)?, &(game.now)(body)?);
        let of = name_of(body).rsplit_once('.').map_or("", |(name, _)| name).to_ascii_lowercase();
        let own = of_dlc(&of).1.is_none();
        let fits = |part: &Table| parts.first().map_or(!own || part.counts(), |first| first.like(part));
        let Some(part) = part.filter(fits) else {
            return Ok(Err("the table isn't laid out as this version of Stroma knows"));
        };
        parts.push(part);
        named.push(of);
        pairs.push([header.path.clone(), body.path.clone()]);
    }
    if parts.is_empty() {
        return Ok(Err("the game has no such table"));
    }
    Ok(Ok(Opened { parts, named, pairs }))
}

/// A data table's two files with the changes.
fn info(
    table: &str,
    changes: &Changes,
    game: &Game,
    code: &mut Code,
    notes: &mut Vec<String>,
    progress: Progress,
) -> Result<Files> {
    let opened = match open(table, game)? {
        Ok(opened) => opened,
        Err(why) => {
            changes.refuse(notes, why);
            return Ok(Vec::new());
        }
    };
    let Opened { parts, named: dlcs, pairs } = opened;
    let own = if changes.copies.is_empty() && table != SHOPS { Vec::new() } else { parts.clone() };
    let mut wholes = VecDeque::from(copies::wholes(&changes.copies, &pairs, &own));
    let code = code.get_or_insert_with(|| {
        let exe = Exe::read(game.exe).map_err(|why| notes.push(why.to_string())).ok()?;
        let readers = exe.record_readers();
        Some((exe, run::Known::default(), readers))
    });
    let unknown = "how the game reads the table isn't known";
    let Some((exe, known, readers)) = code else {
        changes.refuse(notes, unknown);
        return Ok(Vec::new());
    };
    let (exe, readers) = (&*exe, &readers[..]);
    let reader = reader_of(table, readers, |at| {
        parts.iter().flat_map(Table::samples).all(|r| run::read(exe, known, at, r).is_ok())
    });
    let Some(reader) = reader else {
        changes.refuse(notes, unknown);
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
    let known = Conditions {
        game,
        exe,
        readers,
        open: OnceCell::new(),
        own: OnceCell::new(),
        learned: RefCell::default(),
        found: RefCell::default(),
    };
    let condition = |key| known.in_place(key);
    let mut editor = Editor::new(parts, &read);
    editor.conditions = Some(&condition);
    editor.items = Some(changes.items);
    let unknown_items = RefCell::default();
    let only_there = |part: usize| only_in(&dlcs[part], game, &unknown_items);
    editor.goods = (table == SHOPS).then_some(Goods { own: &own, of_dlc: &only_there });
    let mut said = Vec::new();
    changes.make_runs(notes, Editor::go_together, |by, run| {
        // (a mod's copy first, then what it changes besides)
        while let Some(whole) = wholes.pop_front_if(|whole| whole.by.after.contains(&by.order)) {
            lay(&mut editor, &whole, &own, &dlcs, changes.missing, &mut said);
        }
        let named = by.table();
        let only = of_dlc(&named).1.map(|_| dlcs.iter().position(|of| *of == named));
        let made = match only {
            Some(None) => vec![Err(format!("the game has no {named} here")); run.len()],
            only => {
                editor.only = only.flatten();
                editor.edit_all(by.from, run)
            }
        };
        for (each, why) in run.iter().zip(&made).filter_map(|(each, made)| Some((each, made.as_ref().err()?))) {
            // (the game may have one of that key: then that is what the others name)
            if !added(each).is_some_and(|key| editor.has(key)) {
                changes.missing.note(by.from, &named, each, why);
            }
        }
        made
    });
    for whole in wholes {
        lay(&mut editor, &whole, &own, &dlcs, changes.missing, &mut said);
    }
    progress(0.0, "")?;
    notes.append(&mut said);
    let parts = match editor.done() {
        Ok(parts) => parts,
        Err(why) => {
            changes.refuse(notes, &why);
            return Ok(Vec::new());
        }
    };
    notes.append(&mut unknown_items.borrow_mut());
    let written: Option<Vec<_>> = parts.iter().map(Table::write).collect();
    let Some(written) = written else {
        changes.refuse(notes, "the table would get too big");
        return Ok(Vec::new());
    };
    Ok(pairs.into_iter().zip(written).flat_map(|(paths, files)| paths.into_iter().zip(files)).collect())
}

/// The items that only the DLC has which the part called `named` of the shops' table is of. (When the items can't be made out,
/// the shops are changed all the same: only who has the DLC misses its goods there, which goes to `notes`.)
fn only_in(named: &str, game: &Game, notes: &RefCell<Vec<String>>) -> std::result::Result<HashSet<u64>, String> {
    let opened = match open(ITEMS, game).map_err(|why| why.to_string())? {
        Ok(opened) => opened,
        Err(why) => {
            let missed = "goods of a DLC may be missing in shops the DLC has none in";
            notes.borrow_mut().push(format!("{named}: {missed} ({ITEMS}: {why})"));
            return Ok(HashSet::new());
        }
    };
    let dlc = of_dlc(named).1;
    let Some(at) = (1..opened.parts.len()).find(|at| of_dlc(&opened.named[*at]).1 == dlc) else {
        return Ok(HashSet::new());
    };
    let keys = opened.parts[at].each().map(|(key, ..)| key);
    Ok(keys.filter(|key| opened.parts[0].record(*key).is_none()).collect())
}

/// Makes what a mod's copy has otherwise than the game's own parts (`own`, called `dlcs`).
fn lay(editor: &mut Editor, whole: &Whole, own: &[Table], dlcs: &[String], missing: &Missing, notes: &mut Vec<String>) {
    let (by, table) = (whole.by, &dlcs[whole.part]);
    let known: Vec<u64> = missing.0.borrow().get(by.from).map_or_else(Vec::new, |keys| keys.keys().copied().collect());
    let laid = whole.table.as_ref().and_then(|copy| editor.lay(by.from, own, whole.part, copy, &known));
    let Some(laid) = laid else {
        notes.push(older(by, table));
        return;
    };
    for (key, why) in &laid.failed {
        if let Some(key) = key.filter(|key| !editor.has(*key) || why.contains("already")) {
            missing.note(by.from, table, &serde_json::json!({"op": "new_record", "new_key": key}), why);
        }
    }
    if let Some((_, first)) = laid.failed.first() {
        let many = match laid.all {
            1 => format!("the one entry it changes in {table}"),
            all => format!("{} of the {all} entries it changes in {table}", laid.failed.len()),
        };
        let first = if laid.failed.len() == 1 { first.clone() } else { format!("the first: {first}") };
        notes.push(format!("{}: {}: {many} can't be used whole ({first})", by.from, by.file));
    }
}

/// Said of a copy that isn't used.
fn older(by: &Copy, table: &str) -> String {
    format!(
        "{}: {}: its copy of {table} is made for another version of the game, so it isn't used (its author has to update it)",
        by.from, by.file
    )
}

/// The game's conditions, read when the first is asked for.
struct Conditions<'c, 'a, 'n> {
    game: &'c Game<'a, 'n>,
    exe: &'c Exe,
    readers: &'c [(String, u64)],
    /// The table's parts and its reader.
    open: OnceCell<std::result::Result<(Vec<Table>, u64), String>>,
    /// The parts without what the mods do to them.
    own: OnceCell<Vec<Table>>,
    /// What is known of the exe's code by now, and the conditions asked for so far: one shop asks for the same ones often.
    learned: RefCell<run::Known>,
    found: RefCell<HashMap<u64, std::result::Result<Vec<u8>, String>>>,
}

impl Conditions<'_, '_, '_> {
    /// The condition `key` as the game has one in place, where before 2.06 it had the number ([`record::Elsewhere`]).
    fn in_place(&self, key: u64) -> std::result::Result<Vec<u8>, String> {
        if let Some(found) = self.found.borrow().get(&key) {
            return found.clone();
        }
        let found = self.read(key);
        self.found.borrow_mut().insert(key, found.clone());
        found
    }

    fn read(&self, key: u64) -> std::result::Result<Vec<u8>, String> {
        let known = self.open.get_or_init(|| {
            let opened = open(CONDITIONS, self.game).map_err(|why| why.to_string())??;
            let reader = reader_of(CONDITIONS, self.readers, |at| {
                let mut samples = opened.parts.iter().flat_map(Table::samples);
                samples.all(|record| run::read(self.exe, &mut self.learned.borrow_mut(), at, record).is_ok())
            });
            Ok((opened.parts, reader.ok_or("how the game reads its conditions isn't known")?))
        });
        let (parts, reader) = known.as_ref().map_err(Clone::clone)?;
        let asks = |record: &[u8]| {
            let nodes = run::read(self.exe, &mut self.learned.borrow_mut(), *reader, record)?;
            let place = record::parts(&nodes);
            Ok::<_, String>(record[record::find("game_condition", &place, record)?.range()].to_vec())
        };
        let bytes = if let Some(record) = parts.iter().rev().find_map(|part| part.record(key)) {
            asks(record)?
        } else {
            // (one a mod changed may ask something else than its text says)
            let own = self.own.get_or_init(|| {
                let game = Game { exe: self.game.exe, named: self.game.named, now: &|file| file.read() };
                let opened = open(CONDITIONS, &game).ok().and_then(std::result::Result::ok);
                opened.map_or_else(Vec::new, |opened| opened.parts)
            });
            let records = own.iter().flat_map(Table::each).map(|(.., record)| record);
            gone::condition(key, records, |record| asks(record).ok())
                .ok_or_else(|| format!("the game has no condition {key} any more"))?
        };
        Ok(match &bytes[..] {
            // (one that asks nothing, `CheckNone()`, is none there, as DMM has it)
            [0] | [1, 3, 2, 0, ..] => vec![0],
            bytes => [&[1], bytes].concat(),
        })
    }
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

/// A file of texts, as it is in the game, and read: as the mods have it so far, and as it was.
type OpenTexts<'f> = (&'f Packed, Vec<u8>, Vec<texts::Text>, Vec<texts::Text>);

/// The texts of a language.
struct Texts<'f> {
    /// Its files, the game's own first.
    files: &'f [&'f Packed],
    kinds: &'f Kinds,
    /// A packed file as the mods have it so far.
    now: &'f dyn Fn(&Packed) -> Result<Vec<u8>>,
    /// By kind, the files changed so far: as they were, and their texts.
    open: BTreeMap<u64, Vec<OpenTexts<'f>>>,
    /// A file couldn't be read.
    failed: Option<stroma_game_api::Error>,
}

impl Texts<'_> {
    /// Opens the files of `kind`.
    fn read(&mut self, kind: u64) -> Made {
        if self.open.contains_key(&kind) {
            return Ok(());
        }
        let mut of_kind = Vec::new();
        for name in self.kinds.get(&kind).into_iter().flatten() {
            let Some(&file) = self.files.iter().find(|f| name_of(f) == name) else { continue };
            let bytes = match (self.now)(file) {
                Ok(bytes) => bytes,
                Err(why) => {
                    let said = why.to_string();
                    self.failed.get_or_insert(why);
                    return Err(said);
                }
            };
            let texts = texts::read(&bytes).ok_or("the texts aren't laid out as this version of Stroma knows")?;
            of_kind.push((file, bytes, texts.clone(), texts));
        }
        self.open.insert(kind, of_kind);
        Ok(())
    }

    /// Makes what a mod's copy of one of them has otherwise; what can't be made. (One of the game's that can't be read isn't
    /// opened: the mods' copies of it stay as they are.)
    fn lay(&mut self, by: &Copy) -> Option<String> {
        let is = |file: &Packed| file.path.eq_ignore_ascii_case(&by.path);
        let own = texts::read(&self.files.iter().find(|file| is(file))?.read().ok()?)?;
        let kind = own.first()?.kind;
        self.read(kind).ok()?;
        let of_kind = self.open.get_mut(&kind).into_iter().flatten();
        let mut now: Vec<(bool, &mut Vec<texts::Text>, &[texts::Text])> =
            of_kind.map(|(file, _, texts, was)| (is(file), texts, &was[..])).collect();
        let Some(copy) = texts::read(&by.bytes).filter(|copy| copy.iter().all(|text| text.kind == kind)) else {
            return Some(older(by, name_of_path(&by.path)));
        };
        let wrong = texts::lay(&mut now, &own, copy);
        let first = wrong.first()?;
        Some(format!("{}: {}: {} of its texts can't be added (the first: {first})", by.from, by.file, wrong.len()))
    }
}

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
    let mut open = Texts { files: &files, kinds, now: game.now, open: BTreeMap::new(), failed: None };
    let mut copies = changes.copies.clone();
    let mut said = Vec::new();
    changes.make(notes, |by, change| {
        // (each file has an order of its own)
        for copy in copies.extract_if(.., |copy| copy.after.contains(&by.order)) {
            said.extend(open.lay(copy));
        }
        let op = change["op"].as_str().unwrap_or("set");
        if op != "set" && op != "new_record" {
            return Err(format!("{op} isn't a change this version of Stroma knows"));
        }
        let kind = change["key"].as_u64().ok_or("it doesn't say what kind of text it is")?;
        let entry = change["entry"].as_str().ok_or("it doesn't say which text")?;
        let text = change["new"].as_str().or_else(|| change["value"].as_str()).ok_or("it has no text")?;
        open.read(kind)?;
        let of_kind = open.open.get_mut(&kind).into_iter().flatten();
        let mut none = true;
        for (i, (_, _, texts, _)) in of_kind.enumerate() {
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
    for copy in copies {
        said.extend(open.lay(copy));
    }
    if let Some(why) = open.failed {
        return Err(why);
    }
    notes.append(&mut said);
    let files = open.open.into_values().flatten();
    Ok(files.filter_map(|(file, bytes, texts, _)| Some((file.path.clone(), texts::write(&bytes, &texts)?))).collect())
}

/// Who has a copy of a table, or changes for it, in the order those are made in.
struct Mods<'m, 'a> {
    copies: &'m [Copy<'a>],
    changes: &'m [&'m Change<'a>],
    each: Vec<One>,
}

/// One of them: its first copy, or the first of its changes (a mod with both is there twice).
struct One {
    /// Its place in the load order.
    order: usize,
    /// Counted through the copies, then the changes.
    at: usize,
    is_change: bool,
}

/// What each says, by the keys of the records.
type Says = Vec<HashMap<u64, Said>>;

impl<'m, 'a> Mods<'m, 'a> {
    fn new(copies: &'m [Copy<'a>], changes: &'m [&'m Change<'a>]) -> Self {
        let mut each: Vec<One> = Vec::new();
        for (at, copy) in copies.iter().enumerate() {
            if !each.iter().any(|one| one.order == copy.order) {
                each.push(One { order: copy.order, at, is_change: false });
            }
        }
        for (at, change) in changes.iter().enumerate() {
            if !each.iter().any(|one| one.is_change && one.order == change.order) {
                let later = |one: &One| !one.is_change && !copies[one.at].after.contains(&change.order);
                let place = each.iter().position(later).unwrap_or(each.len());
                each.insert(place, One { order: change.order, at: copies.len() + at, is_change: true });
            }
        }
        Self { copies, changes, each }
    }

    /// The changes of `one`.
    fn changes_of(&self, one: &One) -> impl Iterator<Item = &'m Change<'a>> {
        let order = one.order;
        self.changes.iter().copied().filter(move |change| change.order == order)
    }

    /// What they say of the texts. None: the game's can't be read.
    fn of_texts(&self, game: &Game) -> Result<Option<Says>> {
        let mut own: HashMap<String, Vec<texts::Text>> = HashMap::new();
        let copied = |file: &&Packed| self.copies.iter().any(|copy| copy.path.eq_ignore_ascii_case(&file.path));
        for file in (game.named)(ALL_TEXTS).iter().filter(copied) {
            let Some(texts) = texts::read(&file.read()?) else { return Ok(None) };
            own.insert(file.path.to_ascii_lowercase(), texts);
        }
        let each = self.each.iter().map(|one| {
            let mut said = HashMap::new();
            if one.is_change {
                for change in self.changes_of(one).flat_map(Change::each) {
                    let text = change["new"].as_str().or_else(|| change["value"].as_str());
                    if let (Some(kind), Some(entry), Some(text)) =
                        (change["key"].as_u64(), change["entry"].as_str(), text)
                    {
                        said.insert(texts::id(kind, entry.as_bytes()), texts::says(one.at, entry, text));
                    }
                }
            } else {
                for (at, copy) in self.copies.iter().enumerate().filter(|(_, copy)| copy.order == one.order) {
                    let own = own.get(&copy.path.to_ascii_lowercase()).map_or(&[][..], Vec::as_slice);
                    texts::said(own, at, &texts::read(&copy.bytes).unwrap_or_default(), &mut said);
                }
            }
            said
        });
        Ok(Some(each.collect()))
    }

    /// What they say of the data table `table`. None: how the game reads it isn't known.
    fn of_table(&self, table: &str, game: &Game) -> Result<Option<Says>> {
        let Ok(Opened { parts, pairs, .. }) = open(table, game)? else { return Ok(None) };
        // (what a mod's changes make of the game's own, as if they were a copy)
        let (missing, items) = (Missing::default(), HashSet::new());
        let (mut code, mut made): (Code, HashMap<usize, Files>) = (None, HashMap::new());
        for one in self.each.iter().filter(|one| one.is_change) {
            let (of, name) = (self.changes_of(one).collect(), table.to_owned());
            let alone = Changes { of, copies: Vec::new(), name, missing: &missing, items: &items };
            made.insert(one.at, info(table, &alone, game, &mut code, &mut Vec::new(), &|_, _| Ok(()))?);
        }
        let (exe, mut known, readers) = match code {
            Some(Some(code)) => code,
            Some(None) => return Ok(None),
            None => {
                let Ok(exe) = Exe::read(game.exe) else { return Ok(None) };
                let readers = exe.record_readers();
                (exe, run::Known::default(), readers)
            }
        };
        let reader = reader_of(table, &readers, |at| {
            parts.iter().flat_map(Table::samples).all(|r| run::read(&exe, &mut known, at, r).is_ok())
        });
        let Some(reader) = reader else { return Ok(None) };
        let learned = Mutex::new(vec![known]);
        let of_exe = || learned.lock().unwrap_or_else(PoisonError::into_inner);
        let read = |record: &[u8]| {
            let mut known = of_exe().pop().unwrap_or_default();
            let read = run::read(&exe, &mut known, reader, record);
            of_exe().push(known);
            read
        };
        let all: Vec<&Copy> = self.copies.iter().collect();
        let wholes = copies::wholes(&all, &pairs, &parts);
        let each = self.each.iter().map(|one| {
            let mut said = HashMap::new();
            if let Some(made) = made.get(&one.at) {
                for (part, pair) in pairs.iter().enumerate() {
                    let of = |path: &String| made.iter().find(|m| m.0 == *path).map(|m| &m.1[..]);
                    let [header, body] = pair.each_ref().map(of);
                    if let Some(copy) = header.zip(body).and_then(|(header, body)| Table::read(header, body)) {
                        copies::said(&parts, (one.at, part), &copy, &read, &mut said);
                    }
                }
            } else {
                for whole in wholes.iter().filter(|whole| whole.by.order == one.order) {
                    let at = self.copies.iter().position(|copy| std::ptr::eq(copy, whole.by));
                    if let Some((copy, at)) = whole.table.as_ref().zip(at) {
                        copies::said(&parts, (at, whole.part), copy, &read, &mut said);
                    }
                }
            }
            said
        });
        Ok(Some(each.collect()))
    }

    /// Whether what `one` changes in the `field` of a record only adds to what is there.
    fn adds(&self, one: &One, table: &str, (key, name): (u64, &str), field: &str) -> bool {
        let field = record::plain(field);
        one.is_change
            && self.changes_of(one).flat_map(Change::each).any(|change| {
                let (entry, number) = info::record_of(change);
                let path = record::path_in(table, change["field"].as_str().unwrap_or_default());
                let sets = matches!(change["op"].as_str().unwrap_or("set"), "set" | "clone_record" | "new_record");
                !sets && (entry == name || number == Some(key)) && path.split(['.', '[']).next() == Some(&field)
            })
    }
}

/// Where the mods contradict each other in one table, or in one file of texts and its DLCs', as far as their whole copies go.
/// `copies` and `changes`: all of them for it, in the order they are made in; the sides of what is found are counted through
/// the copies, then the changes. None: it can't be told, as the game's own can't be read.
///
/// # Errors
/// The game's files can't be read.
pub fn contrary(copies: &[Copy], changes: &[&Change], game: &Game) -> Result<Option<Vec<Contrary>>> {
    let Some(first) = copies.first() else { return Ok(Some(Vec::new())) };
    let mods = Mods::new(copies, changes);
    let (table, texts) = (whole(&first.path), is_texts(&first.path));
    let says = if texts { mods.of_texts(game)? } else { mods.of_table(&table, game)? };
    let Some(says) = says else { return Ok(None) };
    // (the changes among themselves are compared as they are written)
    let compared = |one: usize, other: usize| {
        let (one, other) = (&mods.each[one], &mods.each[other]);
        one.order != other.order && !(one.is_change && other.is_change)
    };
    let adds = |at: usize, record: (u64, &str), field: &str| mods.adds(&mods.each[at], &table, record, field);
    let show = |value: &[u8]| {
        if texts {
            Some(crate::clashes::quoted(&String::from_utf8_lossy(value)))
        } else {
            copies::number(value)
        }
    };
    Ok(Some(copies::contrary(&says, compared, adds, show)))
}

/// The part prefab table with the changes.
fn prefabs(table: &[u8], changes: &Changes, notes: &mut Vec<String>) -> Option<Vec<u8>> {
    let mut entries = Vec::new();
    changes.make(notes, |_, change| {
        if !["list_append", "list_union"].iter().any(|op| change["op"] == **op) || change["field"] != "primary" {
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
        let change = |from| Change {
            order: 0,
            over: &[],
            from,
            file: "a.json",
            source: Path::new(""),
            target: "shops".into(),
            json: Rc::new(json.clone()),
        };
        let (one, two, missing) = (change("One"), change("Two"), Missing::default());
        let changes = Changes {
            of: vec![&one, &two],
            copies: Vec::new(),
            name: "shops".into(),
            missing: &missing,
            items: &HashSet::new(),
        };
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
    fn the_texts_of_a_language_are_one_however_named() {
        for named in
            ["localizationstring_spa-es.paloc", "gamedata/stringtable/binary__/spa-es/item.paloc", "SPA-ES\\Item.paloc"]
        {
            assert_eq!(whole(named), "localizationstring_spa-es.paloc", "{named}");
        }
        assert_eq!(whole("gamedata/binarystaticinfo__/bin/iteminfo.dlc_01.staticinfobody"), "iteminfo");
    }

    #[test]
    fn a_record_added_in_another_way_isnt_missing() {
        let clone = |source: u64| serde_json::json!({"op": "clone_record", "source_key": source, "new_key": 5000});
        let json = serde_json::json!({"targets": [{"file": "items", "intents": [
            clone(1), {"op": "set", "key": 3, "field": "gives", "new": 5000}, clone(2),
            {"op": "set", "key": 4, "field": "gives", "new": 5000}]}]});
        let change = Change {
            order: 0,
            over: &[],
            from: "One",
            file: "a.json",
            source: Path::new(""),
            target: "items".into(),
            json: Rc::new(json),
        };
        let missing = Missing::default();
        let changes = Changes {
            of: vec![&change],
            copies: Vec::new(),
            name: "items".into(),
            missing: &missing,
            items: &HashSet::new(),
        };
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
            let bad = table.each().filter(|(.., record)| run::read(&exe, &mut known, reader, record).is_err());
            let failed: Vec<_> = bad.map(|(_, record, _)| String::from_utf8_lossy(record).into_owned()).collect();
            println!("{name}: {} records, {} not read", table.each().count(), failed.len());
            wrong.extend(failed);
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }
}
