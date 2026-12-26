//! Where the mods' changes to the packed files still contradict each other once they are merged ([`make`](mod@crate::make)):
//! what one of them says and the game doesn't get, as another says otherwise.
//!
//! - **XML and style sheets**: every change a mod's file makes to the game's own is looked for in what the mods' files
//!   become together. One that isn't in it is lost, to the mod whose change of the same place is.
//! - **Other files**, and copies that aren't XML: the last mod's is the game's, the others' are lost as a whole.
//! - **Byte patches**: one that would fit the game's file and doesn't fit it any more after another mod's.
//! - **Changes to the game's tables** are compared as the mods write them, without the tables: a value a later mod sets, a
//!   record an earlier one added. (Whether one can be made at all is told when the game starts.)

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use serde_json::Value;
use stroma_game_api::{Clash, ClashSide, Content, Making, ModCopy, ModFile, Result};

use crate::make::{self, Does, Places, Target};
use crate::merge::{keys, Key};
use crate::packs::Packed;
use crate::partial;
use crate::tables::Change;
use crate::xml::{plain, Doc, Id, TOP};

/// The longest value that is shown whole.
const LONGEST: usize = 60;

/// What the clashes of a packed file were found from: they stay as long as it does.
type Stamp = Vec<(PathBuf, usize, Option<(SystemTime, u64)>)>;

/// What was found the last time, by packed file.
type Known = HashMap<String, (Stamp, Vec<Clash>)>;

/// The clashes among `files` over the game in `game`.
///
/// # Errors
/// A file that can't be read, or packs laid out in a way this version doesn't know.
pub fn find(game: &Path, files: &[ModFile]) -> Result<Vec<Clash>> {
    // (kept from one asking to the next: every change in the mod list asks, and most files stay as they are)
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let (given, changes) = make::given(files, &mut Making::default())?;
    let packs = game.join(crate::packs::GROUPS);
    let places =
        if packs.is_file() { Places::find(game, &given, &changes, &|_, _| Ok(()))? } else { Places::default() };
    let targets = make::targets(given, &places, &mut Making::default());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut before = known.take().unwrap_or_default();
    let (mut now, mut all) = (HashMap::new(), Vec::new());
    for (key, mut target) in targets {
        if target.files.iter().map(|f| f.0.order).collect::<BTreeSet<_>>().len() < 2 {
            continue;
        }
        target.arrange(&key);
        let of = |path: &Path, order| (path.to_owned(), order, written(path));
        let files = target.files.iter().map(|f| of(&f.0.source, f.0.order));
        let stamp: Stamp = files.chain([of(&packs, 0)]).collect();
        let found = match before.remove(&key) {
            Some((same, found)) if same == stamp => found,
            _ => of_target(&key, &target, places.own(&key))?,
        };
        all.extend(found.iter().cloned());
        now.insert(key, (stamp, found));
    }
    *known = Some(now);
    all.extend(of_tables(&changes));
    Ok(all)
}

fn written(path: &Path) -> Option<(SystemTime, u64)> {
    let of = std::fs::metadata(path).ok()?;
    Some((of.modified().ok()?, of.len()))
}

/// A mod's file for the packed one.
type File<'a> = (&'a ModCopy<'a>, &'a str, Does);

fn side((copy, path, _): &File) -> ClashSide {
    ClashSide { order: copy.order, path: (*path).to_owned() }
}

/// The clashes over the packed file `key`; `own`: the game's.
fn of_target(key: &str, target: &Target, own: Option<&Packed>) -> Result<Vec<Clash>> {
    let whole: Vec<&File> = target.files.iter().filter(|f| matches!(f.2, Does::Replace)).collect();
    let made = make::content(key, target, own, &mut Vec::new())?;
    let last = match (made, whole.last(), own) {
        (Some((Content::Bytes(bytes), _)), _, _) => bytes,
        (Some((Content::Same(source), _)), _, _) => make::read(&source)?,
        (None, Some(winner), _) => make::read(&winner.0.source)?,
        (None, None, Some(own)) => own.read()?,
        (None, None, None) => return Ok(Vec::new()),
    };
    let game = own.map(Packed::read).transpose()?;
    let mut found = Vec::new();
    let copies = whole.iter().map(|f| make::read(&f.0.source)).collect::<Result<Vec<_>>>()?;
    let docs: Option<Vec<Doc>> = copies.iter().map(|c| doc(key, c)).collect();
    if let (Some((winner, others)), true) = (whole.split_last(), !make::is_xml(key) || docs.is_none()) {
        for (loser, copy) in others.iter().zip(&copies) {
            if loser.0.order != winner.0.order && Some(copy) != copies.last() {
                let says = |what: &str| (None, what.to_owned(), what.to_owned());
                found.push(clash(&target.path, says(""), side(loser), side(winner)));
            }
        }
    }
    found.extend(of_patches(target, game.as_deref().or(copies.last().map(Vec::as_slice)), whole.last().copied()));
    let (Some(docs), Some(last)) = (docs, doc(key, &last)) else { return Ok(found) };
    let game_doc = game.as_deref().and_then(|bytes| doc(key, bytes));
    let empty = Doc::default();
    let mut steps = Vec::new();
    for (at, (file, copy)) in whole.iter().zip(docs).enumerate() {
        // (of whole style sheets only the last is in the game, and the others were told above)
        if make::is_xml(key) || at + 1 == whole.len() && game_doc.is_some() {
            steps.push(Step::new(file, game_doc.as_ref().unwrap_or(&empty), copy));
        }
    }
    if let Some(base) = game.as_ref().or(copies.last()) {
        for file in target.files.iter().filter(|f| matches!(f.2, Does::Merge | Does::Patch)) {
            let change = make::read(&file.0.source)?;
            let patch = matches!(file.2, Does::Patch);
            // (one that fits nothing is told when the game starts)
            let changed = make::changed_text(key, base, &change, patch, &mut Vec::new());
            let docs = changed.ok().and_then(|text| Some((doc(key, base)?, doc(key, &text)?)));
            steps.extend(docs.map(|(base, changed)| Step::new(file, &base, changed)));
        }
    }
    found.extend(lost(&steps, &last, game_doc.is_none()).into_iter().map(|l| {
        let [loser, winner] = [l.loser, l.winner].map(|at| side(steps[at].file));
        clash(&target.path, (Some(l.at), l.gets, l.instead), loser, winner)
    }));
    Ok(found)
}

fn clash(file: &str, (at, gets, instead): (Option<String>, String, String), lost: ClashSide, won: ClashSide) -> Clash {
    Clash { file: file.to_owned(), at, gets, instead, lost, won }
}

/// The packed file `key` as a document: XML, or a style sheet's rules. None for others.
fn doc(key: &str, bytes: &[u8]) -> Option<Doc> {
    if make::is_xml(key) {
        Doc::parse(bytes).ok()
    } else if make::extension(key) == "css" {
        let text = bytes.strip_prefix(make::BOM).unwrap_or(bytes);
        Some(partial::css_doc(&String::from_utf8_lossy(text)))
    } else {
        None
    }
}

/// What a mod's file changes at one place.
#[derive(Debug, Clone, PartialEq)]
enum What {
    /// The attribute, to that value (None: taken away).
    Attribute(String, Option<String>),
    Text(String),
    /// The element is taken out.
    Gone,
    /// The element is added.
    New,
    /// Its elements are other ones (without names: they can't be told apart), as in the mod's element.
    List(Id),
    /// Its elements are in this order.
    Order(Vec<Key>),
}

/// A change, and the element it is made to.
#[derive(Debug)]
struct Edit {
    at: Vec<Key>,
    what: What,
}

/// One mod's file and what it alone changes in the game's.
struct Step<'a> {
    file: &'a File<'a>,
    doc: Doc,
    edits: Vec<Edit>,
}

impl<'a> Step<'a> {
    fn new(file: &'a File<'a>, base: &Doc, doc: Doc) -> Self {
        let mut edits = Vec::new();
        changes((base, Some(TOP)), (&doc, TOP), &mut Vec::new(), &mut edits);
        Self { file, doc, edits }
    }
}

/// The changes from the game's element `g` (None: it has none there) to the mod's `m`, as [`merge`](crate::merge) tells
/// them apart.
fn changes((game, g): (&Doc, Option<Id>), (copy, m): (&Doc, Id), at: &mut Vec<Key>, out: &mut Vec<Edit>) {
    let mut edit = |at: &[Key], what| out.push(Edit { at: at.to_vec(), what });
    let was = |name: &str| g.and_then(|g| game.attribute(g, name));
    for (name, value) in copy.attributes(m) {
        if was(name) != Some(value) {
            edit(at, What::Attribute(name.clone(), Some(value.clone())));
        }
    }
    for (name, _) in g.map_or(&[][..], |g| game.attributes(g)) {
        if copy.attribute(m, name).is_none() {
            edit(at, What::Attribute(name.clone(), None));
        }
    }
    if g.map_or("", |g| game.text(g)) != copy.text(m) {
        edit(at, What::Text(copy.text(m).to_owned()));
    }
    let (game_list, mod_list) = (g.map_or(&[][..], |g| game.children(g)), copy.children(m));
    let (game_keys, mod_keys) = (keys(game, game_list), keys(copy, mod_list));
    // (where the game has none, each can be told)
    if !game_keys.is_empty() && crate::merge::is_other_list(&game_keys, &mod_keys) {
        return edit(at, What::List(m));
    }
    let in_mod: HashSet<&Key> = mod_keys.iter().collect();
    let in_game: HashMap<&Key, Id> = game_keys.iter().zip(game_list.iter().copied()).collect();
    let kept =
        |keys: &[Key], other: &dyn Fn(&Key) -> bool| keys.iter().filter(|k| other(k)).cloned().collect::<Vec<_>>();
    let order = kept(&mod_keys, &|k| in_game.contains_key(k));
    if order != kept(&game_keys, &|k| in_mod.contains(k)) {
        edit(at, What::Order(order));
    }
    for key in game_keys.iter().filter(|k| !in_mod.contains(k)) {
        at.push(key.clone());
        edit(at, What::Gone);
        at.pop();
    }
    for (key, &is) in mod_keys.iter().zip(mod_list) {
        let was = in_game.get(key).copied();
        if was.is_some_and(|was| game.same(was, copy, is)) {
            continue;
        }
        at.push(key.clone());
        if was.is_none() {
            out.push(Edit { at: at.clone(), what: What::New });
        }
        changes((game, was), (copy, is), at, out);
        at.pop();
    }
}

/// What all files became, with its elements by their keys (looked up once: there can be thousands of changes).
struct Last<'a> {
    doc: &'a Doc,
    lists: HashMap<Id, HashMap<Key, Id>>,
}

impl Last<'_> {
    /// The element at `at`, or how many of its keys lead somewhere.
    fn spot(&mut self, at: &[Key]) -> std::result::Result<Id, usize> {
        let mut id = TOP;
        for (depth, key) in at.iter().enumerate() {
            let list = self.lists.entry(id).or_insert_with(|| {
                let children = self.doc.children(id);
                keys(self.doc, children).into_iter().zip(children.iter().copied()).collect()
            });
            id = *list.get(key).ok_or(depth)?;
        }
        Ok(id)
    }

    /// Whether the change `edit` of `of` is in it; if not, how much of its place is there.
    fn has(&mut self, edit: &Edit, of: &Doc) -> std::result::Result<(), Option<usize>> {
        let id = match (self.spot(&edit.at), &edit.what) {
            (Err(_), What::Gone) => return Ok(()),
            (Err(depth), _) => return Err(Some(depth)),
            (Ok(id), _) => id,
        };
        let doc = self.doc;
        let is = match &edit.what {
            What::Attribute(name, value) => {
                let now = doc.attribute(id, name);
                // (`False` is `false` to the game)
                let truth = |v: Option<&str>| v.map(str::to_ascii_lowercase).filter(|v| v == "true" || v == "false");
                now == value.as_deref() || truth(now).is_some() && truth(now) == truth(value.as_deref())
            }
            What::Text(text) => doc.text(id) == text,
            What::New => true,
            What::Gone => false,
            What::List(m) => {
                let (own, its) = (doc.children(id), of.children(*m));
                own.len() == its.len() && own.iter().zip(its).all(|(&a, &b)| doc.same(a, of, b))
            }
            What::Order(order) => {
                let now = keys(doc, doc.children(id));
                let there: HashSet<&Key> = now.iter().collect();
                let asked: HashSet<&Key> = order.iter().collect();
                now.iter().filter(|k| asked.contains(k)).eq(order.iter().filter(|k| there.contains(k)))
            }
        };
        if is {
            Ok(())
        } else {
            Err(None)
        }
    }
}

/// A change that isn't in what the files became: whose, whose is in its place, where, what the game gets and what the
/// loser says.
#[derive(Debug, PartialEq)]
struct Lost {
    loser: usize,
    winner: usize,
    at: String,
    gets: String,
    instead: String,
}

/// The changes of `steps` (in the order they are made in) that aren't in `last`. `alone`: the game has no such file.
fn lost(steps: &[Step], last: &Doc, alone: bool) -> Vec<Lost> {
    let mut last = Last { doc: last, lists: HashMap::new() };
    // (by place: the changes there, each with whether it is in the game)
    let mut there: HashMap<&[Key], Vec<(usize, &What, bool)>> = HashMap::new();
    let mut missing = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        for edit in &step.edits {
            let is = last.has(edit, &step.doc);
            there.entry(&edit.at).or_default().push((at, &edit.what, is.is_ok()));
            if let Err(depth) = is {
                missing.push((at, edit, depth));
            }
        }
    }
    let order = |step: usize| steps[step].file.0.order;
    let (mut found, mut told) = (Vec::new(), HashSet::new());
    for (loser, edit, depth) in missing {
        // (with an element that isn't there, all in it is lost: told once)
        let place = &edit.at[..depth.map_or(edit.at.len(), |depth| depth + 1)];
        let what = if depth.is_some() { &What::New } else { &edit.what };
        let others = |place: &[Key], fits: &dyn Fn(&What) -> bool| {
            let all = there.get(place).into_iter().flatten();
            all.filter(|(step, what, _)| order(*step) != order(loser) && fits(what))
                .map(|(step, _, is)| (*is, *step))
                .max()
        };
        let own = others(place, &|other| match (what, other) {
            (What::Attribute(name, _), What::Attribute(other, _)) => name == other,
            (What::Text(_), What::Text(_))
            | (What::Order(_), What::Order(_) | What::List(_))
            | (What::New | What::Gone | What::List(_), _)
            | (_, What::Gone | What::New) => true,
            _ => false,
        });
        let above = || {
            let whole = |other: &What| matches!(other, What::Gone | What::List(_) | What::New);
            (0..place.len()).rev().find_map(|len| others(&place[..len], &whole))
        };
        let below = || {
            let all = there.iter().filter(|(other, _)| other.len() > place.len() && other.starts_with(place));
            let inside = matches!(what, What::Gone | What::List(_));
            all.filter(|_| inside).filter_map(|(other, _)| others(other, &|_| true)).max()
        };
        let any = || (0..steps.len()).rev().find(|&at| alone && order(at) != order(loser)).map(|at| (true, at));
        let Some((_, winner)) = own.or_else(above).or_else(below).or_else(any) else { continue };
        let at = shown(place, what);
        if !told.insert((loser, at.clone())) {
            continue;
        }
        let id = last.spot(place);
        let is = |value: Option<&str>| value.map_or_else(|| "nothing".to_owned(), quoted);
        let (gets, instead) = match (what, id) {
            (What::Attribute(name, value), Ok(id)) => (is(last.doc.attribute(id, name)), is(value.as_deref())),
            (What::Text(text), Ok(id)) => (is(Some(last.doc.text(id))), is(Some(text))),
            (What::Gone, _) => ("kept".into(), "removed".into()),
            (What::List(_), _) => ("the winner's list".into(), "the loser's".into()),
            (What::Order(_), _) => ("the winner's order".into(), "the loser's".into()),
            _ => ("removed".into(), "kept".into()),
        };
        found.push(Lost { loser, winner, at, gets, instead });
    }
    found
}

fn cut(text: &str) -> String {
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_owned(),
    }
}

fn quoted(value: &str) -> String {
    format!("\"{}\"", cut(&plain(value)))
}

/// A place in a file, as the user reads it: its elements from the first with a name on, and the attribute.
fn shown(at: &[Key], what: &What) -> String {
    let named = at.iter().position(|key| key.1.is_some()).unwrap_or_else(|| at.len().saturating_sub(1));
    let each = at[named..].iter().map(|(tag, name, number)| {
        let number = if *number > 1 { format!(" {number}") } else { String::new() };
        match name {
            // (a style sheet's rule is its selector)
            Some((_, name)) if tag == partial::RULE => format!("{}{number}", plain(name)),
            Some((_, name)) => format!("{tag} {}{number}", plain(name)),
            None => format!("{tag}{number}"),
        }
    });
    let place = each.collect::<Vec<_>>().join(" > ");
    match what {
        What::Attribute(name, _) if place.is_empty() => name.clone(),
        What::Attribute(name, _) => format!("{place}: {name}"),
        _ => place,
    }
}

/// The byte patches that don't fit any more after another mod's. `start`: what they are made in.
fn of_patches(target: &Target, start: Option<&[u8]>, whole: Option<&File>) -> Vec<Clash> {
    let patches = target.files.iter().filter_map(|f| match &f.2 {
        Does::Bytes(json, name) => Some((f, partial::hunks(json, name).0, json["autorelocate_disable"] == true)),
        _ => None,
    });
    let patches: Vec<(&File, Vec<partial::Hunk>, bool)> = patches.collect();
    let Some(start) = start else { return Vec::new() };
    let copy = whole.and_then(|w| make::read(&w.0.source).ok());
    let mut now = copy.unwrap_or_else(|| start.to_vec());
    let mut found = Vec::new();
    for (at, (file, hunks, fixed)) in patches.iter().enumerate() {
        let alone = partial::patch(&mut start.to_vec(), hunks, *fixed);
        for lost in partial::patch(&mut now, hunks, *fixed).into_iter().filter(|lost| !alone.contains(lost)) {
            let hunk = &hunks[lost];
            let before = patches[..at].iter().rev().filter(|(other, ..)| other.0.order != file.0.order);
            let over = before.clone().find(|(_, others, _)| others.iter().any(|other| other.meets(hunk)));
            let of_whole = whole.filter(|w| w.0.order != file.0.order);
            let Some(winner) = over.map(|o| o.0).or(of_whole).or_else(|| before.clone().next().map(|b| b.0)) else {
                continue;
            };
            let what = hunk.label.clone().unwrap_or_else(|| format!("the bytes at {:#x}", hunk.offset));
            let says = (Some(what), "the winner's change".into(), "the loser's".into());
            found.push(clash(&target.path, says, side(file), side(winner)));
        }
    }
    found
}

/// One change to a table, as far as it can be compared.
struct Told<'a> {
    by: &'a Change<'a>,
    op: &'a str,
    entry: &'a str,
    key: Option<u64>,
    field: String,
    value: &'a Value,
}

/// The clashes among the changes to the game's tables.
fn of_tables(changes: &[Change]) -> Vec<Clash> {
    let mut records: HashMap<(String, String), Vec<Told>> = HashMap::new();
    let mut added: HashMap<(String, u64), (&Change, [&Value; 5])> = HashMap::new();
    let mut found = Vec::new();
    let of = |by: &Change| ClashSide { order: by.order, path: by.file.to_owned() };
    for by in changes {
        let table = by.target.to_ascii_lowercase();
        let texts = make::extension(&table) == "paloc";
        for change in by.each() {
            let op = change["op"].as_str().unwrap_or("set");
            let key = change["key"].as_u64();
            let entry = change["entry"].as_str().unwrap_or_default();
            if matches!(op, "clone_record" | "new_record") && !texts {
                let Some(key) = change["new_key"].as_u64() else { continue };
                let says = ["source_key", "template_key", "patches", "template", "string_key"].map(|n| &change[n]);
                let (first, its) = added.entry((table.clone(), key)).or_insert((by, says));
                if first.order != by.order && *its != says {
                    let what = (Some(format!("new record {key}")), "the winner's record".into(), "the loser's".into());
                    found.push(clash(&by.target, what, of(by), of(first)));
                }
                continue;
            }
            let value = ["new", "value", "factor"].iter().find_map(|name| change.get(*name)).unwrap_or(&Value::Null);
            let field = if texts { String::new() } else { change["field"].as_str().unwrap_or_default().to_owned() };
            let record = if texts {
                format!("{} {entry}", key.unwrap_or_default())
            } else if let Some(asked) = change.get("match").filter(|asked| asked.is_object()) {
                asked.to_string()
            } else {
                String::new()
            };
            let told = || Told { by, op, entry, key, field: field.clone(), value };
            if !record.is_empty() {
                records.entry((table.clone(), record)).or_default().push(told());
                continue;
            }
            // (a record is named by its name, its key or both: found by either)
            let names = [(!entry.is_empty()).then(|| format!("entry {entry}")), key.map(|key| format!("key {key}"))];
            for name in names.into_iter().flatten() {
                records.entry((table.clone(), name)).or_default().push(told());
            }
        }
    }
    let mut told = HashSet::new();
    let mut each: Vec<_> = records.into_iter().collect();
    each.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, changes) in &each {
        for (at, one) in changes.iter().enumerate() {
            let same_record = |other: &Told| one.entry.is_empty() || other.entry.is_empty() || one.entry == other.entry;
            let mut later = changes[at + 1..].iter().rev().filter(|l| matches!(l.op, "set" | "new_record"));
            let Some(last) = later.find(|l| same_record(l) && meet(&l.field, &one.field)) else { continue };
            let same = last.op == one.op && last.field == one.field && last.value == one.value;
            if last.by.order == one.by.order || same {
                continue;
            }
            let record =
                if one.entry.is_empty() { one.key.unwrap_or_default().to_string() } else { one.entry.to_owned() };
            let place = if one.field.is_empty() { record } else { format!("{record}: {}", one.field) };
            let says = |of: &Told| {
                let value = cut(&of.value.to_string());
                if matches!(of.op, "set" | "new_record") {
                    value
                } else {
                    format!("{} {value}", of.op)
                }
            };
            if told.insert((one.by.order, one.by.file, one.by.target.to_ascii_lowercase(), place.clone())) {
                found.push(clash(&one.by.target, (Some(place), says(last), says(one)), of(one.by), of(last.by)));
            }
        }
    }
    found
}

/// Whether one of the fields is the other, or is in it.
fn meet(one: &str, other: &str) -> bool {
    let plain = |path: &str| path.replace('_', "").to_ascii_lowercase();
    let (one, other) = (plain(one), plain(other));
    let (short, long) = if one.len() <= other.len() { (&one, &other) } else { (&other, &one) };
    long.strip_prefix(&**short).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is left of `mods`' whole copies of `game`: `loser<winner at gets/instead`.
    fn left(game: Option<&str>, mods: &[&str]) -> Vec<String> {
        let doc = |text: &str| Doc::parse(text.as_bytes()).unwrap();
        let copies: Vec<ModCopy> =
            (0..mods.len()).map(|order| ModCopy { order, from: "", source: PathBuf::new(), over: &[] }).collect();
        let files: Vec<File> = copies.iter().map(|copy| (copy, "x.xml", Does::Replace)).collect();
        let docs: Vec<Doc> = mods.iter().map(|m| doc(m)).collect();
        let own = game.map(doc);
        let last = crate::merge::merge(own.as_ref().unwrap_or(&docs[0]), &docs);
        let empty = Doc::default();
        let steps: Vec<Step> =
            files.iter().zip(docs).map(|(f, d)| Step::new(f, own.as_ref().unwrap_or(&empty), d)).collect();
        let told = lost(&steps, &last, own.is_none());
        told.into_iter().map(|l| format!("{}<{} {} {}/{}", l.loser, l.winner, l.at, l.gets, l.instead)).collect()
    }

    #[test]
    fn only_what_merging_leaves_out_is_a_clash() {
        let game = Some("<L><i Name='a' v='1' w='1'/><i Name='b'/><i Name='c'/></L>");
        let of = |mods: &[&str]| left(game, mods);
        let (v2, w3) = (
            "<L><i Name='a' v='2' w='1'/><i Name='b'/><i Name='c'/></L>",
            "<L><i Name='a' v='1' w='3'/><i Name='b'/><i Name='c'/><i Name='d'/></L>",
        );
        assert!(of(&[v2, w3]).is_empty(), "each changes something else");
        assert!(of(&[v2, v2]).is_empty(), "both say the same");
        let v5 = "<L><i Name='a' v='5' w='1'/><i Name='b'/><i Name='c'/></L>";
        assert_eq!(of(&[v2, w3, v5]), [r#"0<2 i a: v "5"/"2""#]);
        let on = |v| format!("<L><i Name='a' v='{v}' w='1'/><i Name='b'/><i Name='c'/></L>");
        assert_eq!(of(&[&on("False"), &on("false")]), [""; 0], "one value in two spellings");
        let without = "<L><i Name='b'/><i Name='c'/></L>";
        assert_eq!(of(&[v2, without]), ["0<1 i a removed/kept"]);
        assert_eq!(of(&[without, v2]), ["1<0 i a removed/kept"], "merging doesn't bring it back");
        let (turned, other) = (
            "<L><i Name='c'/><i Name='b'/><i Name='a' v='1' w='1'/></L>",
            "<L><i Name='b'/><i Name='a' v='1' w='1'/><i Name='c'/></L>",
        );
        assert_eq!(of(&[turned, other]), ["0<1 L the winner's order/the loser's"]);
        // (both add one of that name: the first one's stays)
        let new = |v| format!("<L><i Name='a' v='1' w='1'/><i Name='b'/><i Name='c'/><i Name='n' v='{v}'/></L>");
        assert_eq!(of(&[&new(1), &new(2)]), [r#"1<0 i n: v "1"/"2""#]);
    }

    #[test]
    fn lists_without_names_and_files_the_game_doesnt_have() {
        let game = Some("<L><p v='1'/><p v='2'/></L>");
        let lists = ["<L><p v='9'/></L>", "<L><p v='7'/><p v='8'/><p/></L>"];
        assert_eq!(left(game, &lists), ["0<1 L the winner's list/the loser's"]);
        let fit = ["<L><p v='3'/><p v='2'/></L>", "<L><p v='1'/><p v='4'/></L>"];
        assert_eq!(left(game, &fit), [""; 0]);
        let own = |v| format!("<L><i Name='a' v='{v}'/></L>");
        assert_eq!(left(None, &[&own(1), &own(2)]), [r#"0<1 i a: v "2"/"1""#]);
    }

    fn table(changes: &[(usize, &str)]) -> Vec<String> {
        let read = |(order, intents): &(usize, &str)| {
            let json = format!(r#"{{"targets":[{{"file":"iteminfo.pabgb","intents":[{intents}]}}]}}"#);
            let json = std::rc::Rc::new(serde_json::from_str(&json).unwrap());
            Change { order: *order, from: "", file: "a.json", target: "iteminfo.pabgb".into(), json }
        };
        let changes: Vec<Change> = changes.iter().map(read).collect();
        let told = |c: Clash| {
            format!("{}<{} {} {}/{}", c.lost.order, c.won.order, c.at.unwrap_or_default(), c.gets, c.instead)
        };
        of_tables(&changes).into_iter().map(told).collect()
    }

    #[test]
    fn a_tables_value_goes_to_the_last_that_sets_it() {
        let set = r#"{"op":"set","entry":"Helm","key":5,"field":"max_count","new":5}"#;
        assert!(table(&[(0, set), (1, set)]).is_empty(), "the same");
        let by_key = r#"{"key":5,"field":"maxCount","new":9}"#;
        assert_eq!(table(&[(0, set), (1, by_key)]), ["0<1 Helm: max_count 9/5"], "by its key, a set");
        let other = r#"{"op":"set","entry":"Boots","key":6,"field":"max_count","new":9}"#;
        assert!(table(&[(0, set), (1, other)]).is_empty(), "another record");
        let add = r#"{"op":"add","entry":"Helm","field":"max_count","new":1}"#;
        assert!(table(&[(0, set), (1, add)]).is_empty(), "both count");
        assert_eq!(table(&[(0, add), (1, set)]), ["0<1 Helm: max_count 5/add 1"]);
        let new = |to| format!(r#"{{"op":"clone_record","source_key":{to},"new_key":7000}}"#);
        assert_eq!(table(&[(0, &new(1)), (1, &new(2))]), ["1<0 new record 7000 the winner's record/the loser's"]);
        assert_eq!(table(&[(0, &new(1)), (1, &new(1))]), [""; 0]);
    }

    #[test]
    fn partial_files_and_byte_patches_are_compared_as_the_game_gets_them() {
        let tmp = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &[u8]| {
            let path = tmp.path().join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        let copy = |order, source| ModCopy { order, from: "", source, over: &[] };
        let whole = write("a.css", b".x { color: red; width: 1px; }\n.y { top: 0; }");
        let blue = write("b.merge", b".x { color: blue; }");
        let green = write("c.merge", b".x { color: green; }\n.z { top: 1; }");
        let patch = |name: &str, patched: &str| {
            let change = format!(r#"{{"offset":2,"original":"0202","patched":"{patched}","label":"Speed"}}"#);
            write(name, format!(r#"{{"patches":[{{"game_file":"x/y.bin","changes":[{change}]}}]}}"#).as_bytes())
        };
        let files = [
            ModFile { path: r"ui\h.css", copies: vec![copy(0, whole)] },
            ModFile { path: r"ui\h.css.merge", copies: vec![copy(1, blue), copy(2, green)] },
            ModFile { path: r"x\y.bin", copies: vec![copy(0, write("y.bin", &[1, 1, 2, 2, 3]))] },
            ModFile { path: "one.json", copies: vec![copy(1, patch("one.json", "0909"))] },
            ModFile { path: "two.json", copies: vec![copy(2, patch("two.json", "0808"))] },
        ];
        let told = |c: Clash| {
            let at = c.at.unwrap_or_default();
            format!("{} {}<{} {at} {}/{}", c.file, c.lost.path, c.won.path, c.gets, c.instead)
        };
        let expected = [
            r#"ui\h.css ui\h.css.merge<ui\h.css.merge .x: color "green"/"blue""#,
            r"x\y.bin two.json<one.json Speed the winner's change/the loser's",
        ];
        for _ in 0..2 {
            // (the second time from what is known)
            let found: Vec<String> = find(tmp.path(), &files).unwrap().into_iter().map(told).collect();
            assert_eq!(found, expected);
        }
    }
}
