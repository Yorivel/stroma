//! The game's data tables (items, characters, shops ...): a pair of files, `<table>.staticinfoheader` and
//! `<table>.staticinfobody`.
//!
//! ```text
//! header   u16 or u32 count, then each: u16 or u32 key, u32 bytes, the record's name, u32 where, u32 bytes in the body
//! body     the records one after the other; each starts with its key and, in a u32, its number in the header
//! ```
//!
//! A DLC has a pair of its own for most (`<table>.dlc_01.staticinfo...`): the records it adds, and its own copies of the
//! game's that changed. The game lays them over its own by key; the numbers in them count through what that makes.
//!
//! What the rest of a record is differs per table and only the game's own code knows: it is asked ([`crate::exe`]), for
//! each record that is changed, before and after. A change the game wouldn't read back exactly isn't made.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::ops::Range;

use serde_json::Value;

use super::forms;
use super::record::{self, Elsewhere, Finder, Like, Part, Why};
use crate::exe::run::Node;
use crate::exe::Field;

/// How many of the records read last are kept: one for each part of a table, and one more.
const KEPT: usize = 4;

/// How many of the records that fitted a new one, given field by field, are tried first for the next; and how many of
/// all, when none fitted one of the same mod that was wrong in the same way.
const BASES: usize = 64;

/// How far apart the records are that are looked at first for one that has something in a field.
const SPREAD: usize = 97;

/// How many records are read side by side when a change is for all that are alike, and on how many threads.
pub(super) const AT_ONCE: usize = 256;
pub(super) const READERS: usize = 4;

/// What a change does to a field of a record.
#[derive(Clone, Copy)]
struct Deed<'c> {
    /// The field.
    path: &'c str,
    /// What is done to it, and with what.
    op: &'c str,
    value: &'c Value,
    /// Which items of the list it is for (`where`), and what makes two of them the same (`merge_key`).
    asked: &'c Value,
    by: &'c Value,
}

impl<'c> Deed<'c> {
    fn new(op: &'c str, path: &'c str, value: &'c Value) -> Self {
        Self { path, op, value, asked: &Value::Null, by: &Value::Null }
    }

    /// What `change` says.
    fn read(change: &'c Value) -> Result<Self, Why> {
        let op = change["op"].as_str().unwrap_or("set");
        let path = change["field"].as_str().ok_or("it doesn't say which field")?;
        let value = match op {
            REMOVE => &Value::Null,
            _ => new_value(change).or_else(|| change.get("factor")).ok_or("it doesn't say the new value")?,
        };
        Ok(Self { path, op, value, asked: &change["where"], by: &change["merge_key"] })
    }
}

/// A change for all records that are alike: which, and what is done to them.
struct Alike<'c> {
    matching: Asked,
    deed: Deed<'c>,
}

impl<'c> Alike<'c> {
    fn read(change: &'c Value) -> Result<Self, Why> {
        let deed = Deed::read(change)?;
        // (what it asks of the items is looked at now: later it would pass for a record without any)
        Asked::read(deed.asked)?;
        Ok(Self { matching: Asked::read(&change["match"])?, deed })
    }
}

/// The changes made in one go, and for each those before it that what it asks may depend on.
type Together<'c> = (&'c [Result<Alike<'c>, Why>], &'c [Vec<usize>]);

/// What came of a record that was read for changes to all that are alike.
enum Read {
    /// None of them is for it.
    NotForIt,
    /// It with them made, and which those are.
    Made(Vec<u8>, Vec<usize>),
    /// Its layout: they are made one after the other ([`Editor::alike`]).
    Other(Vec<Part>),
}

#[derive(Clone)]
pub(super) struct Record {
    pub(super) key: u64,
    pub(super) name: Vec<u8>,
    pub(super) bytes: Vec<u8>,
}

/// A table's records, and how wide its counts and keys are.
#[derive(Clone)]
pub struct Table {
    count: usize,
    key: usize,
    pub(super) records: Vec<Record>,
    /// Where a name's and a key's first record is.
    names: HashMap<Vec<u8>, usize>,
    pub(super) keys: HashMap<u64, usize>,
}

impl Record {
    /// Its number in the table; its key has `key` bytes.
    fn number(&self, key: usize) -> Option<u32> {
        number(&self.bytes, key, 4).and_then(|n| u32::try_from(n).ok())
    }
}

fn number(bytes: &[u8], at: usize, size: usize) -> Option<u64> {
    let bytes = bytes.get(at..at.checked_add(size)?)?;
    Some(bytes.iter().rev().fold(0, |all, byte| all << 8 | u64::from(*byte)))
}

impl Table {
    /// The table in these two files; None when they aren't laid out as known.
    pub fn read(header: &[u8], body: &[u8]) -> Option<Self> {
        let widths = [(2, 4), (2, 2), (4, 4), (4, 2), (2, 1), (4, 8), (2, 8), (1, 1)];
        widths.into_iter().find_map(|(count, key)| Self::read_as(header, body, count, key))
    }

    fn read_as(header: &[u8], body: &[u8], count: usize, key: usize) -> Option<Self> {
        let size = |at: usize| usize::try_from(number(header, at, 4)?).ok();
        let (mut at, mut next, mut records) = (count, 0, Vec::new());
        for _ in 0..number(header, 0, count)? {
            let name_at = at + key + 4;
            let name = header.get(name_at..name_at.checked_add(size(at + key)?)?)?;
            let after = name_at + name.len();
            let end = size(after)?.checked_add(size(after + 4)?)?;
            let bytes = body.get(size(after)?..end).filter(|_| size(after) == Some(next))?;
            let own = number(header, at, key)?;
            let record = Record { key: own, name: name.to_vec(), bytes: bytes.to_vec() };
            if number(bytes, 0, key)? != own || record.number(key).is_none() {
                return None;
            }
            records.push(record);
            (at, next) = (after + 8, end);
        }
        (at == header.len() && next == body.len()).then(|| Self::of(count, key, records))
    }

    pub(super) fn of(count: usize, key: usize, records: Vec<Record>) -> Self {
        let mut table = Self { count, key, records, names: HashMap::new(), keys: HashMap::new() };
        table.index();
        table
    }

    fn index(&mut self) {
        (self.names, self.keys) = (HashMap::new(), HashMap::new());
        for (at, record) in self.records.iter().enumerate() {
            self.names.entry(record.name.clone()).or_insert(at);
            self.keys.entry(record.key).or_insert(at);
        }
    }

    /// Puts `record` at `at`, or after the others.
    fn put(&mut self, at: Option<usize>, record: Record) {
        if let Some(at) = at {
            let renamed = self.records[at].name != record.name;
            self.records[at] = record;
            if renamed {
                self.index();
            }
        } else {
            // (a name another record had before it was renamed is free)
            if self.names.get(&record.name).is_none_or(|at| self.records[*at].name != record.name) {
                self.names.insert(record.name.clone(), self.records.len());
            }
            self.keys.entry(record.key).or_insert(self.records.len());
            self.records.push(record);
        }
    }

    /// Takes the records at `gone` out. Those of the game's own part count from 0 up again; a DLC's keep their numbers, as
    /// they count on from the game's.
    fn take(&mut self, gone: &BTreeSet<usize>) -> Result<(), Why> {
        let counts = self.counts();
        let mut at = 0..;
        self.records.retain(|_| at.next().is_none_or(|at| !gone.contains(&at)));
        self.names.retain(|_, at| !gone.contains(at));
        self.names.values_mut().for_each(|at| *at -= gone.range(..*at).count());
        self.keys.retain(|_, at| !gone.contains(at));
        self.keys.values_mut().for_each(|at| *at -= gone.range(..*at).count());
        if counts {
            for (number, record) in self.records.iter_mut().enumerate() {
                let number = u32::try_from(number).map_err(|_| "the table is full")?;
                record.bytes[self.key..self.key + 4].copy_from_slice(&number.to_le_bytes());
            }
        }
        Ok(())
    }

    /// Its two files; None when it has grown over what they can hold.
    pub fn write(&self) -> Option<[Vec<u8>; 2]> {
        let sized = |n: usize, size: usize| {
            let bytes = u64::try_from(n).ok()?.to_le_bytes();
            bytes[size..].iter().all(|b| *b == 0).then(|| bytes[..size].to_vec())
        };
        let (mut header, mut body) = (sized(self.records.len(), self.count)?, Vec::new());
        for record in &self.records {
            header.extend(&record.key.to_le_bytes()[..self.key]);
            header.extend(sized(record.name.len(), 4)?);
            header.extend(&record.name);
            header.extend(sized(body.len(), 4)?);
            header.extend(sized(record.bytes.len(), 4)?);
            body.extend(&record.bytes);
        }
        Some([header, body])
    }

    /// Whether its records count from 0 up, as those of the game's own part do.
    pub fn counts(&self) -> bool {
        self.records.iter().zip(0..).all(|(record, i)| record.number(self.key) == Some(i))
    }

    /// Whether `other` is laid out the same.
    pub fn like(&self, other: &Self) -> bool {
        (self.count, self.key) == (other.count, other.key)
    }

    /// The record called `name`, else the one with this key.
    fn find(&self, name: &str, key: Option<u64>) -> Option<usize> {
        let by_name = self.names.get(name.as_bytes()).filter(|_| !name.is_empty());
        by_name.or_else(|| self.keys.get(&key?)).copied()
    }

    /// The bytes of the record with this key.
    pub fn record(&self, key: u64) -> Option<&[u8]> {
        self.keys.get(&key).map(|at| &self.records[*at].bytes[..])
    }

    /// How wide its keys are.
    pub fn width(&self) -> usize {
        self.key
    }

    /// Every record: its key, its name and its bytes.
    pub fn each(&self) -> impl Iterator<Item = (u64, &[u8], &[u8])> {
        self.records.iter().map(|r| (r.key, &r.name[..], &r.bytes[..]))
    }

    /// Some of its records, to try a reader on.
    pub fn samples(&self) -> impl Iterator<Item = &[u8]> {
        let last = self.records.len().saturating_sub(1);
        [0, last / 2, last].into_iter().filter_map(|i| self.records.get(i)).map(|r| &r.bytes[..])
    }
}

/// The game's reader of a table's records.
pub type Reader<'a> = dyn Fn(&[u8]) -> Result<Vec<Node>, String> + Sync + 'a;

/// What an empty list's items look like, by field: the shape and record of one that has some.
type Seen = HashMap<Field, Option<(Vec<Part>, Vec<u8>)>>;

/// A table being changed: the game's, then what each DLC has over it.
pub struct Editor<'a> {
    pub(super) parts: Vec<Table>,
    pub(super) reader: &'a Reader<'a>,
    seen: RefCell<Seen>,
    /// The keys of the records that had the form of what a new one had, the last first.
    fitted: Vec<u64>,
    /// What was wrong with a mod's new records that fit none, all tried: the mod, and why.
    fitless: HashSet<(String, Why)>,
    /// The records read last, the newest first: most are read again for the next change.
    last: RefCell<VecDeque<(Vec<u8>, Vec<Part>)>>,
    /// The records mods added, by key, and the mod.
    added: HashMap<u64, String>,
    /// Those mods took out: key, name, and the mod.
    gone: Vec<(u64, Vec<u8>, String)>,
    /// The number the next record gets that a mod adds, once one has.
    next: Option<u32>,
    /// The shops whose rows changed.
    pub(super) shops: BTreeSet<(usize, usize)>,
    /// The records added to one part alone, by part and key: there they stand over one for all parts.
    alone: HashSet<(usize, u64)>,
    /// The only part the next changes are for; None: they are for all.
    pub only: Option<usize>,
    /// The game's conditions by number ([`Elsewhere::condition`]).
    pub conditions: Option<&'a Conditions<'a>>,
    /// The keys of the items the mods add.
    pub items: Option<&'a HashSet<u64>>,
}

/// The game's conditions, by number, as it has them in place.
pub type Conditions<'a> = dyn Fn(u64) -> Result<Vec<u8>, Why> + 'a;

/// What a record alone says: what needs more is left to [`Editor::alike`].
struct Here;

impl Elsewhere for Here {
    fn like(&self, _: &Field) -> Option<(Vec<Part>, Vec<u8>)> {
        None
    }

    fn condition(&self, key: u64) -> Result<Vec<u8>, Why> {
        Err(format!("the condition {key} is elsewhere"))
    }
}

/// What adds to a list, as mods call it.
const APPENDS: &[&str] = &["list_append", "array_append", "append", "list_extend"];

/// What takes the items that are as its `where` asks out of a list, and what puts another in the place of the first of them.
const REMOVE: &str = "list_remove";
const REPLACE: &str = "list_set";

/// What takes a record out of the table.
pub const DELETE: &str = "delete_record";

/// In a field's path: each item of the list before it.
const EACH: &str = "[*]";

/// DMM's name for all of a record at once: its name, its key, and what comes after its number.
const WHOLE: &str = "_blob_b64";

/// A shop's rows, and what numbers them.
const ROWS: &str = "stockdatalist";

impl<'a> Editor<'a> {
    /// To change the table in `parts`, whose records `reader` reads.
    pub fn new(parts: Vec<Table>, reader: &'a Reader<'a>) -> Self {
        Self {
            parts,
            reader,
            seen: RefCell::default(),
            fitted: Vec::new(),
            fitless: HashSet::new(),
            last: RefCell::default(),
            added: HashMap::new(),
            gone: Vec::new(),
            next: None,
            shops: BTreeSet::new(),
            alone: HashSet::new(),
            only: None,
            conditions: None,
            items: None,
        }
    }

    /// The parts the changes are for.
    fn wanted(&self) -> Range<usize> {
        self.only.map_or(0..self.parts.len(), |only| only..only + 1)
    }

    /// Whether there is a record with this key.
    pub fn has(&self, key: u64) -> bool {
        self.parts.iter().any(|part| part.keys.contains_key(&key))
    }

    /// The changed parts.
    ///
    /// # Errors
    /// A shop's rows can't be numbered.
    pub fn done(mut self) -> Result<Vec<Table>, Why> {
        for (part, at) in std::mem::take(&mut self.shops) {
            self.parts[part].records[at].bytes = self.numbered(&self.parts[part].records[at].bytes)?;
        }
        Ok(self.parts)
    }

    pub(super) fn read(&self, record: &[u8]) -> Result<Vec<Part>, Why> {
        if let Some((_, parts)) = self.last.borrow().iter().find(|last| last.0 == record) {
            return Ok(parts.clone());
        }
        let parts = (self.reader)(record).map(|nodes| record::parts(&nodes))?;
        self.remember(record, &parts);
        Ok(parts)
    }

    /// Keeps what was read of `record` for the next who asks.
    fn remember(&self, record: &[u8], parts: &[Part]) {
        let mut last = self.last.borrow_mut();
        if !last.iter().any(|last| last.0 == record) {
            last.push_front((record.to_vec(), parts.to_vec()));
            last.truncate(KEPT);
        }
    }

    /// Reads `records` on several threads and makes the changes there, where they are simple ([`simply`]).
    fn read_alike(&self, records: &[&Record], changes: Together) -> Vec<Read> {
        let threads = std::thread::available_parallelism().map_or(1, usize::from).min(READERS);
        let reader = self.reader;
        let one = |record: &Record| {
            let Ok(nodes) = reader(&record.bytes) else { return Read::NotForIt };
            simply(record, record::parts(&nodes), changes, reader)
        };
        let read = |some: &[&Record]| some.iter().map(|record| one(record)).collect::<Vec<_>>();
        std::thread::scope(|scope| {
            let some = records.chunks(records.len().div_ceil(threads).max(1));
            let each: Vec<_> = some.map(|some| scope.spawn(move || read(some))).collect();
            let done = each.into_iter().map(|t| t.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)));
            done.flatten().collect()
        })
    }

    /// Whether the shop's `row` sells an item that a mod adds. (It can't be there to be bought back after it was lost, which
    /// is what `is_restore_item` is for: DMM takes that from it too, and leaves it to the game's own.)
    fn is_new(&self, shop: &[u8], parts: &[Part], row: &str) -> bool {
        let item = record::find(&format!("{row}.drop_info_data.key_raw"), parts, shop).ok();
        let item = item.and_then(|place| record::number_in(place.shape, shop));
        self.items.zip(item).is_some_and(|(items, item)| items.contains(&item))
    }

    /// A shop with its rows numbered as in every shop of the game, whatever the mods that added some say: a row's
    /// stock index is its place, the index saves know it by is its own, and the shop knows how many can be bought and
    /// sold. First come those that can be bought, as in all 441 shops of the game's 2.07.
    pub(super) fn numbered(&self, shop: &[u8]) -> Result<Vec<u8>, Why> {
        let parts = self.read(shop)?;
        let places = record::items(ROWS, &parts, shop);
        let is_bought = |row: &usize| {
            let place = record::find(&format!("{ROWS}[{row}].is_stock_buyable"), &parts, shop);
            place.is_ok_and(|place| shop[place.range()] != [0])
        };
        let (mut order, others): (Vec<usize>, Vec<usize>) = (0..places.len()).partition(is_bought);
        order.extend(others);
        let ordered = match (places.first(), places.last()) {
            (Some(first), Some(last)) => {
                let rows: Vec<&[u8]> = order.iter().map(|row| &shop[places[*row].clone()]).collect();
                [&shop[..first.start], &rows.concat(), &shop[last.end..]].concat()
            }
            _ => shop.to_vec(),
        };
        let shop = &ordered[..];
        let (mut bytes, parts) = (shop.to_vec(), self.read(shop)?);
        let at = |path: &str| record::find(path, &parts, shop).map(|place| place.range());
        let mut put = |path: &str, value: u64| {
            let range = at(path)?;
            let value = value.to_le_bytes();
            let len = range.len().min(value.len());
            bytes[range].copy_from_slice(&value[..len]);
            Ok::<_, Why>(())
        };
        let rows = places.len();
        let get = |path: &str| Ok::<_, Why>(number(shop, at(path)?.start, at(path)?.len()).unwrap_or_default());
        let row = |row: usize, field: &str| format!("{ROWS}[{row}].{field}");
        let saves = (0..rows).map(|i| get(&row(i, "important_save_index"))).collect::<Result<Vec<_>, _>>()?;
        let (mut taken, mut next) = (HashSet::new(), saves.iter().max().map_or(0, |max| max + 1));
        let (mut bought, mut sold) = (0, 0);
        for (i, save) in saves.into_iter().enumerate() {
            put(&row(i, "stock_index"), i as u64)?;
            if self.is_new(shop, &parts, &format!("{ROWS}[{i}]")) {
                put(&row(i, "is_restore_item"), 0)?;
            }
            if !taken.insert(save) {
                put(&row(i, "important_save_index"), next)?;
                next += 1;
            }
            bought += u64::from(get(&row(i, "is_stock_buyable"))? != 0);
            sold += u64::from(get(&row(i, "is_stock_sellable"))? != 0);
        }
        put("buyable_stock_count", bought)?;
        put("sellable_stock_count", sold)?;
        Ok(bytes)
    }

    /// Makes several of the changes of the mod `from`, all to the same record: whether each could be made, as
    /// [`Self::edit`] has it. (Reading a record takes the most time, and some mods have tens of thousands of changes.)
    pub fn edit_all(&mut self, from: &str, changes: &[&Value]) -> Vec<Result<(), Why>> {
        if changes[0]["op"] == DELETE {
            return changes.iter().map(|change| self.delete(from, change)).collect();
        }
        if changes[0]["match"].is_object() {
            return self.edit_alike(changes);
        }
        if changes.len() > 1 && self.make_together(changes).is_some() {
            return vec![Ok(()); changes.len()];
        }
        changes.iter().map(|change| self.edit(from, change)).collect()
    }

    /// Whether `one` and `other` can be tried together: both set a field of the same record, or add to the same list.
    pub fn go_together(one: &Value, other: &Value) -> bool {
        let same = |what: &str| one[what] == other[what];
        if one["op"] == DELETE || other["op"] == DELETE {
            return one["op"] == other["op"];
        }
        if one["match"].is_object() || other["match"].is_object() {
            return one["match"].is_object() && other["match"].is_object();
        }
        let op = |change: &'_ Value| change["op"].as_str().unwrap_or("set").to_owned();
        let alike = match (op(one).as_str(), op(other).as_str()) {
            ("set", "set") => true,
            (one, other) => APPENDS.contains(&one) && APPENDS.contains(&other) && same("field"),
        };
        let simple = |change: &Value| {
            change["where"].is_null()
                && change["field"].as_str().is_some_and(|path| !path.contains(EACH) && path != WHOLE)
        };
        alike && same("entry") && same("key") && simple(one) && simple(other)
    }

    /// Makes `changes`, which [`Self::go_together`]; None, and nothing changed, unless all could be made.
    fn make_together(&mut self, changes: &[&Value]) -> Option<()> {
        let (entry, key) = record_of(changes[0]);
        let sets: Option<Vec<_>> = changes.iter().map(|c| Some((c["field"].as_str()?, new_value(c)?))).collect();
        let sets = sets?;
        let op = changes[0]["op"].as_str().unwrap_or("set");
        let added = (op != "set").then(|| Value::Array(sets.iter().flat_map(|(_, new)| items(new)).cloned().collect()));
        let mut made = Vec::new();
        for (part, table) in self.parts.iter().enumerate().filter(|(part, _)| self.wanted().contains(part)) {
            let Some(at) = table.find(entry, key) else { continue };
            let record = &table.records[at].bytes;
            let bytes = match &added {
                Some(added) => self.changed(record, &Deed::new(op, sets[0].0, added)),
                None => self.set_all(record, &sets),
            };
            made.push((part, at, bytes.ok()?));
        }
        let rows = sets.iter().any(|(path, _)| is_rows(path));
        if made.is_empty() {
            return None;
        }
        for (part, at, bytes) in made {
            self.parts[part].records[at].bytes = bytes;
            if rows {
                self.shops.insert((part, at));
            }
        }
        Some(())
    }

    /// `record` with each field set to its value. Those in places of their own go in together, so that the record is read
    /// once or twice more only ([`Self::put_in`]), not after each.
    fn set_all(&self, record: &[u8], sets: &[(&str, &Value)]) -> Result<Vec<u8>, Why> {
        let (mut bytes, mut parts) = (record.to_vec(), self.read(record)?);
        let mut waiting: Vec<(Range<usize>, Vec<u8>)> = Vec::new();
        for (path, value) in sets {
            let like: Like = self;
            let mut place = record::find(path, &parts, &bytes);
            let touches = |range: &Range<usize>| waiting.iter().any(|w| w.0.start < range.end && range.start < w.0.end);
            if place.as_ref().map_or(!waiting.is_empty(), |place| touches(&place.range())) {
                // (it is in what one before it writes)
                bytes = self.put_in(&bytes, &parts, std::mem::take(&mut waiting))?;
                parts = self.read(&bytes)?;
                place = record::find(path, &parts, &bytes);
            }
            let place = place?;
            waiting.push((
                place.range(),
                record::write(&record::for_place(path, value), place.shape, &bytes, place.field, like)?,
            ));
        }
        self.put_in(&bytes, &parts, waiting)
    }

    /// `record`, laid out as `parts`, with `new` bytes in places that don't touch each other. What is as long as before
    /// must leave its layout as it was; after the rest, it must be one the game can read.
    fn put_in(&self, record: &[u8], parts: &[Part], new: Vec<(Range<usize>, Vec<u8>)>) -> Result<Vec<u8>, Why> {
        let mut bytes = record.to_vec();
        let (alike, mut other): (Vec<_>, Vec<_>) = new.into_iter().partition(|(range, new)| range.len() == new.len());
        let read = |bytes: &[u8]| self.read(bytes).map_err(|why| format!("the game couldn't read it so ({why})"));
        for (range, new) in &alike {
            bytes[range.clone()].copy_from_slice(new);
        }
        if !alike.is_empty() && read(&bytes)? != parts {
            return Err("it changes how the record is laid out".into());
        }
        if !other.is_empty() {
            other.sort_unstable_by_key(|(range, _)| std::cmp::Reverse(range.start));
            for (range, new) in other {
                bytes.splice(range, new);
            }
            read(&bytes)?;
        }
        Ok(bytes)
    }

    /// Makes changes that name no record but what those they are for have (`"match": {"item_type": [3]}`): whether each
    /// could be made. All in one go through the table, as every record of it has to be read.
    fn edit_alike(&mut self, changes: &[&Value]) -> Vec<Result<(), Why>> {
        let all: Vec<Result<Alike, Why>> = changes.iter().map(|change| Alike::read(change)).collect();
        let mut made: Vec<Result<(), Why>> =
            all.iter().map(|c| Err(c.as_ref().err().map_or("the game has none like that", |why| why).into())).collect();
        let sets = |asked: &Asked, of: &[Result<Alike, Why>]| {
            let is = |change: &Result<Alike, Why>| change.as_ref().is_ok_and(|c| asked.asks_of(c.deed.path));
            (0..of.len()).filter(|&i| is(&of[i])).collect::<Vec<_>>()
        };
        let before = |i: usize| all[i].as_ref().map_or_default(|c| sets(&c.matching, &all[..i]));
        let after: Vec<Vec<usize>> = (0..all.len()).map(before).collect();
        for part in self.wanted() {
            // (one whose name or key says enough isn't read)
            let may_fit = |at: &usize| {
                let record = &self.parts[part].records[*at];
                all.iter().flatten().any(|c| c.matching.fits(record, None) != Some(false))
            };
            let wanted: Vec<usize> = (0..self.parts[part].records.len()).filter(may_fit).collect();
            for block in wanted.chunks(AT_ONCE) {
                let records: Vec<&Record> = block.iter().map(|&at| &self.parts[part].records[at]).collect();
                for (&at, read) in block.iter().zip(self.read_alike(&records, (&all, &after))) {
                    let bytes = match read {
                        Read::NotForIt => None,
                        Read::Made(bytes, which) => {
                            for i in which {
                                made[i] = Ok(());
                            }
                            Some(bytes)
                        }
                        Read::Other(parts) => {
                            self.alike(&self.parts[part].records[at], parts, (&all, &after), &mut made)
                        }
                    };
                    let Some(bytes) = bytes else { continue };
                    self.parts[part].records[at].bytes = bytes;
                    if all.iter().flatten().any(|c| is_rows(c.deed.path)) {
                        self.shops.insert((part, at));
                    }
                }
            }
        }
        made
    }

    /// `record` (its layout: `parts`) with those of `changes` that are for it, what came of each in `made`; None when none
    /// was made. Values set one after the other are set together, but for those (`after`) that what a change asks may depend on.
    fn alike(
        &self,
        record: &Record,
        mut parts: Vec<Part>,
        (changes, after): Together,
        made: &mut [Result<(), Why>],
    ) -> Option<Vec<u8>> {
        let mut bytes = Cow::Borrowed(&*record.bytes);
        let mut waiting: Vec<(usize, &str, &Value)> = Vec::new();
        for (i, change) in changes.iter().enumerate() {
            let Ok(Alike { matching, deed }) = change else { continue };
            if waiting.iter().any(|(set, ..)| after[i].contains(set)) {
                self.set_waiting(record, &mut bytes, &mut parts, &mut waiting, made);
            }
            if matching.fits(record, Some(&Finder::new(&parts, &bytes))) != Some(true) {
                continue;
            }
            if deed.op == "set" && deed.asked.is_null() {
                waiting.push((i, deed.path, deed.value));
                continue;
            }
            self.set_waiting(record, &mut bytes, &mut parts, &mut waiting, made);
            // (one whose list has nothing it is for is none of those it is for)
            if deed.asked.is_null() || wanted_items(deed, &parts, &bytes).is_ok_and(|items| !items.is_empty()) {
                self.make_alike(record, &mut bytes, &mut parts, (i, deed), made);
            }
        }
        self.set_waiting(record, &mut bytes, &mut parts, &mut waiting, made);
        match bytes {
            Cow::Owned(bytes) => Some(bytes),
            Cow::Borrowed(_) => None,
        }
    }

    /// Sets the fields in `waiting`: together, or one by one when that can't be.
    fn set_waiting(
        &self,
        record: &Record,
        bytes: &mut Cow<[u8]>,
        parts: &mut Vec<Part>,
        waiting: &mut Vec<(usize, &str, &Value)>,
        made: &mut [Result<(), Why>],
    ) {
        let waiting = std::mem::take(waiting);
        if waiting.len() > 1 {
            self.remember(bytes, parts);
            let sets: Vec<_> = waiting.iter().map(|(_, path, value)| (*path, *value)).collect();
            if let Ok((new, now)) =
                self.set_all(bytes, &sets).and_then(|new| Ok((self.read(&new)?, new))).map(|(p, b)| (b, p))
            {
                (*bytes, *parts) = (Cow::Owned(new), now);
                for (i, ..) in waiting {
                    made[i] = Ok(());
                }
                return;
            }
        }
        for (i, path, value) in waiting {
            self.make_alike(record, bytes, parts, (i, &Deed::new("set", path, value)), made);
        }
    }

    /// Makes one change in `bytes`.
    fn make_alike(
        &self,
        record: &Record,
        bytes: &mut Cow<[u8]>,
        parts: &mut Vec<Part>,
        (i, deed): (usize, &Deed),
        made: &mut [Result<(), Why>],
    ) {
        self.remember(bytes, parts);
        match self.changed(bytes, deed).and_then(|new| Ok((self.read(&new)?, new))) {
            Ok((now, new)) => (*bytes, *parts, made[i]) = (Cow::Owned(new), now, Ok(())),
            Err(why) => made[i] = Err(format!("{}: {why}", String::from_utf8_lossy(&record.name))),
        }
    }

    /// Makes one of the changes (DMM's "intents") of the mod `from`.
    ///
    /// # Errors
    /// Why it can't be made; the table stays as it was.
    pub fn edit(&mut self, from: &str, change: &Value) -> Result<(), Why> {
        let op = change["op"].as_str().unwrap_or("set");
        if op == "clone_record" || op == "new_record" {
            return self.copy(from, change);
        }
        if op == DELETE {
            return self.delete(from, change);
        }
        let deed = Deed::read(change)?;
        let Deed { path, value, .. } = deed;
        let (entry, key) = record_of(change);
        if path == "string_key" && op == "set" {
            return self.rename(entry, key, value.as_str().ok_or("its string_key isn't a text")?);
        }
        // (a DLC's copy of the record is the one the game takes; its own is changed too, for who plays without)
        let (mut winner, mut made) = (true, Vec::new());
        for part in self.wanted().rev() {
            let Some(at) = self.parts[part].find(entry, key) else { continue };
            let record = &self.parts[part].records[at];
            match self.changed(&record.bytes, &deed) {
                Ok(bytes) => {
                    let has_rows =
                        path == WHOLE && self.read(&bytes).is_ok_and(|p| !record::items(ROWS, &p, &bytes).is_empty());
                    made.push((part, at, bytes, is_rows(path) || has_rows));
                }
                Err(why) if winner => return Err(format!("{}: {why}", String::from_utf8_lossy(&record.name))),
                Err(_) => {}
            }
            winner = false;
        }
        if winner {
            return Err(self.none(entry, key));
        }
        if path == WHOLE {
            // (its name is in it)
            let name = String::from_utf8(self.whole(&made[0].2, value)?.0).map_err(|_| "its name isn't a text")?;
            self.rename(entry, key, &name)?;
        }
        for (part, at, bytes, has_rows) in made {
            self.parts[part].records[at].bytes = bytes;
            if has_rows {
                self.shops.insert((part, at));
            }
        }
        Ok(())
    }

    /// Gives a record another name. (Other changes find it by the one it had too.)
    pub(super) fn rename(&mut self, entry: &str, key: Option<u64>, name: &str) -> Result<(), Why> {
        let wanted = self.wanted();
        let of_it = |part: &Table| part.find(entry, key);
        if self.parts[wanted.clone()].iter().all(|part| of_it(part).is_none()) {
            return Err(self.none(entry, key));
        }
        let named = |part: &Table, at: usize| part.records[at].name == name.as_bytes();
        let taken = |part: &Table| {
            part.names.get(name.as_bytes()).is_some_and(|&at| Some(at) != of_it(part) && named(part, at))
        };
        if self.parts[wanted.clone()].iter().any(taken) {
            return Err(format!("the game has another {name}"));
        }
        for part in &mut self.parts[wanted] {
            if let Some(at) = part.find(entry, key) {
                part.records[at].name = name.into();
                part.names.insert(name.into(), at);
            }
        }
        Ok(())
    }

    /// `record` with `op` done to the field at `path` in each item of the lists it goes through (`list[*].field`) that is
    /// as `asked`, a change's `where`.
    fn changed_each(&self, record: &[u8], deed: &Deed) -> Result<Vec<u8>, Why> {
        if [REMOVE, REPLACE].contains(&deed.op) {
            // (its `where` can only say one thing: which of the lists, or which items)
            return Err(format!("a {} in each item of another list isn't known to this version of Stroma", deed.op));
        }
        let parts = self.read(record)?;
        let paths = wanted_items(deed, &parts, record)?;
        if paths.is_empty() {
            return Err(format!("{} has none it is for", deed.path.split(EACH).next().unwrap_or_default()));
        }
        // (they are places of their own, so all go in at once: a list may have thousands)
        let made = paths.iter().map(|path| self.made(&Deed { path, ..*deed }, (&parts, record)));
        self.spliced(record, deed.path, made.collect::<Result<Vec<_>, _>>()?)
    }

    /// `record` with the items a [`REMOVE`] or [`REPLACE`] is for out of the list, or another in the place of the first.
    fn changed_items(&self, record: &[u8], deed: &Deed) -> Result<Vec<u8>, Why> {
        if deed.asked.is_null() {
            return Err(format!("its {} doesn't say for which items (where)", deed.op));
        }
        let parts = self.read(record)?;
        let wanted = wanted_items(deed, &parts, record)?;
        let first = wanted.first().ok_or_else(|| format!("{} has none it is for", deed.path))?;
        if deed.op == REPLACE {
            return self.changed(record, &Deed::new("set", first, deed.value));
        }
        let all = record::items(deed.path, &parts, record).into_iter().enumerate();
        let kept = all.filter(|(i, _)| !wanted.contains(&format!("{}[{i}]", deed.path))).map(|(_, at)| &record[at]);
        let place = record::find(deed.path, &parts, record)?;
        let new = record::keep(&kept.collect::<Vec<_>>(), place.shape, record, place.field, self)?;
        self.spliced(record, deed.path, vec![(place.range(), new)])
    }

    /// `record` with new bytes in places that don't touch each other, for the change at `path`.
    fn spliced(&self, record: &[u8], path: &str, mut new: Vec<(Range<usize>, Vec<u8>)>) -> Result<Vec<u8>, Why> {
        new.sort_unstable_by_key(|(range, _)| range.start);
        let (mut bytes, mut at) = (Vec::with_capacity(record.len()), 0);
        for (range, new) in new {
            bytes.extend(record.get(at..range.start).ok_or("it changes one place twice")?);
            bytes.extend(new);
            at = range.end;
        }
        bytes.extend(&record[at..]);
        match self.read(&bytes) {
            Ok(_) => Ok(bytes),
            Err(why) => Err(format!("the game couldn't read {path} so ({why})")),
        }
    }

    /// What `given`, DMM's bytes of a whole record ([`WHOLE`]), makes of `record`: its name, and its bytes. (Its number in the
    /// table is Stroma's to say.)
    fn whole(&self, record: &[u8], given: &Value) -> Result<(Vec<u8>, Vec<u8>), Why> {
        let own = self.parts.first().map_or(0, |part| part.key);
        let new = record::decoded(given.as_str().ok_or("it isn't given as text")?)?;
        let len = number(&new, 0, 4).and_then(|len| usize::try_from(len).ok()).and_then(|len| len.checked_add(4));
        let split = len.and_then(|len| new.split_at_checked(len));
        let split = split.and_then(|(name, rest)| Some((name[4..].to_vec(), rest.strip_prefix(&record[..own])?)));
        let (name, rest) = split.ok_or("it isn't this record")?;
        let bytes = [&record[..own + 4], rest].concat();
        match self.read(&bytes) {
            Ok(_) => Ok((name, bytes)),
            Err(why) => Err(format!("this version of the game couldn't read it so ({why})")),
        }
    }

    /// `record` with `deed` done to it.
    fn changed(&self, record: &[u8], deed: &Deed) -> Result<Vec<u8>, Why> {
        if deed.path.contains(EACH) {
            return self.changed_each(record, deed);
        }
        if [REMOVE, REPLACE].contains(&deed.op) {
            return self.changed_items(record, deed);
        }
        if !deed.asked.is_null() {
            return Err("a where for what isn't in a list isn't known to this version of Stroma".into());
        }
        if deed.path == WHOLE && deed.op == "set" {
            return self.whole(record, deed.value).map(|(_, bytes)| bytes);
        }
        let made = self.made(deed, (&self.read(record)?, record))?;
        self.spliced(record, deed.path, vec![made])
    }

    /// What `deed` makes of its field in `record`, laid out as `parts`: where it goes, and its bytes.
    fn made(&self, deed: &Deed, (parts, record): (&[Part], &[u8])) -> Result<(Range<usize>, Vec<u8>), Why> {
        let Deed { path, op, value, by, .. } = *deed;
        let place = record::find(path, parts, record)?;
        let like: Like = self;
        let new = match op {
            "set" => record::write(&record::for_place(path, value), place.shape, record, place.field, like),
            op if APPENDS.contains(&op) => record::add(items(value), false, place.shape, record, place.field, like),
            // (what makes two items the same; plain values are that themselves)
            "list_merge" if items(value).iter().any(Value::is_object) => {
                let by = by.as_str().ok_or("its list_merge doesn't say what makes two items the same (merge_key)")?;
                record::merge(items(value), by, place.shape, record, place.field, like)
            }
            "list_union" | "list_merge" => record::add(items(value), true, place.shape, record, place.field, like),
            "add" => record::plus(value, place.shape, record, place.field),
            "scale" => {
                let factor = value.as_f64().ok_or("it doesn't say by how much")?;
                record::scale(factor, place.shape, record, place.field)
            }
            _ => Err(format!("{op} isn't a change this version of Stroma knows")),
        }?;
        Ok((place.range(), new))
    }

    /// The record with this key that a copy is made of: of the part the change is for, else the one the game takes.
    fn source(&self, key: u64) -> Option<&Record> {
        let own = self.only.map(|only| &self.parts[only]);
        own.into_iter().chain(self.parts.iter().rev()).find_map(|part| Some(&part.records[*part.keys.get(&key)?]))
    }

    /// Adds a record: one of the game's under a new key, with some fields changed.
    fn copy(&mut self, from: &str, change: &Value) -> Result<(), Why> {
        let source = change["source_key"].as_u64().or_else(|| change["template_key"].as_u64());
        let whole = change["template"].as_object().map(forms::joined).transpose()?;
        let whole = whole.as_deref();
        let key = change["new_key"].as_u64().ok_or("it has no new_key")?;
        let own = self.parts.first().map_or(0, |p| p.key);
        if own < 8 && key >> (own * 8) != 0 {
            return Err(format!("{key} is too high for a key"));
        }
        // (a record given field by field: they all go into a copy of any whose lists have the form of what is in them)
        let mut bases: Box<dyn Iterator<Item = &Record>> = match (source, whole) {
            (Some(source), _) => {
                let copied = self.source(source);
                Box::new(std::iter::once(
                    copied.ok_or_else(|| format!("nothing to copy: {}", self.none("", Some(source))))?,
                ))
            }
            (None, Some(_)) => Box::new(self.bases()),
            (None, None) => return Err("it doesn't say which record it is a copy of".into()),
        };
        let first = bases.next().ok_or("the game has none to copy")?;
        let copy_of = |base: &Record| {
            let mut bytes = base.bytes.clone();
            bytes[..own].copy_from_slice(&key.to_le_bytes()[..own]);
            bytes
        };
        if let (None, Some(given)) = (source, whole.and_then(|whole| whole.get(WHOLE))) {
            let (name, bytes) = self.whole(&copy_of(first), given).map_err(|why| format!("{key}: {why}"))?;
            drop(bases);
            return self.put_new(from, key, &name, &bytes);
        }
        // (nothing of the record it is made from may stay in it)
        let whole_for = |copy: &[u8]| match (source, whole) {
            (None, Some(whole)) => record::says_all(&self.read(copy)?, whole),
            _ => Ok(()),
        };
        let class = self.read(&first.bytes)?;
        let class = record::class(&class).unwrap_or_default();
        let mut name = first.name.clone();
        let mut sets = Vec::new();
        for patch in change["patches"].as_array().into_iter().flatten() {
            let path =
                patch["path"].as_str().or_else(|| patch["field"].as_str()).ok_or("it doesn't say which field")?;
            let value = new_value(patch).ok_or("it doesn't say the new value")?;
            if path == "string_key" {
                name = value.as_str().ok_or("its string_key isn't a text")?.into();
            } else if !record::says_nothing(class, path, value) {
                sets.push((path, value));
            }
        }
        if source.is_some() {
            let own =
                record::not_copied(class).iter().filter(|name| !sets.iter().any(|(path, _)| path.starts_with(**name)));
            let own: Vec<_> = own.map(|name| (*name, &Value::Null)).collect();
            sets.extend(own);
        }
        for (path, value) in whole.into_iter().flatten() {
            match path.as_str() {
                "key" => {}
                path if record::says_nothing(class, path, value) => {}
                "string_key" => name = value.as_str().ok_or("its string_key isn't a text")?.into(),
                path if whole.is_some_and(|whole| record::says_there(path, value, whole)) => {}
                path => sets.push((path, value)),
            }
        }
        if source.is_some() && name == first.name && !name.is_empty() {
            // (it says no name of its own: that of another record would be both's)
            name.extend(format!("_{key}").bytes());
        }
        whole_for(&copy_of(first)).map_err(|why| format!("{key}: {why}"))?;
        // (one after the other when they don't go together, for what is wrong with which)
        let one_by_one = |_| {
            let set =
                |bytes: Vec<u8>, (path, value): &(&str, &Value)| self.changed(&bytes, &Deed::new("set", path, value));
            sets.iter().try_fold(copy_of(first), set)
        };
        let (mut fitted, mut fitless) = (first.key, None);
        let bytes = self.set_all(&copy_of(first), &sets).or_else(one_by_one).or_else(|why| {
            let known = (from.to_owned(), why);
            let most = if self.fitless.contains(&known) { self.fitted.len() + BASES } else { usize::MAX };
            // (whether it fits first: that takes one reading of it, which is kept for the other)
            let fits = |base: &Record| {
                let copy = copy_of(base);
                let made = self.set_all(&copy, &sets).ok()?;
                whole_for(&copy).ok().map(|()| made)
            };
            let found = bases.take(most).find_map(|base| Some((fits(base)?, base.key)));
            let Some((bytes, base)) = found else {
                let why = format!("{key}: {}", known.1);
                fitless = Some(known);
                return Err(why);
            };
            fitted = base;
            Ok(bytes)
        });
        self.fitless.extend(fitless);
        let bytes = bytes?;
        if whole.is_some() && source.is_none() {
            self.fitted.retain(|key| *key != fitted);
            self.fitted.insert(0, fitted);
            self.fitted.truncate(BASES);
        }
        self.put_new(from, key, &name, &bytes)
    }

    /// Adds the record of this key and name that `bytes` are to the parts the change is for.
    pub(super) fn put_new(&mut self, from: &str, key: u64, name: &[u8], bytes: &[u8]) -> Result<(), Why> {
        let own = self.parts.first().map_or(0, |part| part.key);
        if let Some(other) = self.added.get(&key).filter(|other| *other != from) {
            let there = self.parts.iter().rev().find_map(|p| Some(&p.records[*p.keys.get(&key)?]));
            let same = there.is_some_and(|r| r.name == name && r.bytes[own + 4..] == bytes[own + 4..]);
            return if same { Ok(()) } else { Err(format!("{other} adds another {key} already")) };
        }
        self.added.insert(key, from.to_owned());
        self.put(key, name, bytes)
    }

    /// The same for a record the game or a mod can have already: it takes its place, or stands over it in a DLC's part.
    pub(super) fn put(&mut self, key: u64, name: &[u8], bytes: &[u8]) -> Result<(), Why> {
        let own = self.parts.first().map_or(0, |part| part.key);
        // (in every part, as the game has its own: the last one's is what counts)
        let next = self.next.or_else(|| self.next_number());
        let last = self.only.unwrap_or(self.parts.len() - 1);
        if !self.parts[last].keys.contains_key(&key) {
            self.next = next.and_then(|next| next.checked_add(1));
        }
        let wanted = self.wanted();
        let is_shop =
            self.parts[last].samples().next().is_some_and(|other| self.has_rows(other)) && self.has_rows(bytes);
        for (i, part) in self.parts.iter_mut().enumerate().filter(|(i, _)| wanted.contains(i)) {
            if self.only.is_some() {
                self.alone.insert((i, key));
            } else if self.alone.contains(&(i, key)) {
                continue;
            }
            // (one there already, another mod's or the game's by now: this one takes its place)
            let there = part.keys.get(&key).copied();
            let number = match there {
                Some(at) => part.records[at].number(own),
                None if i == 0 && part.counts() => u32::try_from(part.records.len()).ok(),
                None => next,
            };
            let mut record = Record { key, name: name.to_vec(), bytes: bytes.to_vec() };
            record.bytes[own..own + 4].copy_from_slice(&number.ok_or("the table is full")?.to_le_bytes());
            part.put(there, record);
            if is_shop {
                self.shops.insert((i, there.unwrap_or(part.records.len() - 1)));
            }
        }
        Ok(())
    }

    /// Takes the record or the records `change` is for out of the parts it is for: by key, by name, or by its `match`.
    fn delete(&mut self, from: &str, change: &Value) -> Result<(), Why> {
        let asked = change["match"].is_object().then(|| Asked::read(&change["match"])).transpose()?;
        let (entry, key) = record_of(change);
        let mut found = false;
        for part in self.wanted() {
            let table = &self.parts[part];
            let gone: BTreeSet<usize> = match (&asked, key) {
                (Some(asked), _) => {
                    (0..table.records.len()).filter(|&at| self.is_like(&table.records[at], asked)).collect()
                }
                // (a key counts, whatever name it is given with)
                (None, Some(key)) => table.keys.get(&key).copied().into_iter().collect(),
                (None, None) => table.find(entry, None).into_iter().collect(),
            };
            if gone.is_empty() {
                continue;
            }
            found = true;
            for at in &gone {
                let Record { key, name, .. } = &self.parts[part].records[*at];
                self.alone.remove(&(part, *key));
                self.added.remove(key);
                self.gone.push((*key, name.clone(), from.to_owned()));
            }
            // (those after them move up)
            let now = |at: usize| at - gone.range(..at).count();
            self.shops = std::mem::take(&mut self.shops)
                .into_iter()
                .filter(|(of, at)| *of != part || !gone.contains(at))
                .map(|(of, at)| (of, if of == part { now(at) } else { at }))
                .collect();
            self.parts[part].take(&gone)?;
        }
        match (found, asked) {
            (true, _) => Ok(()),
            (_, Some(_)) => Err("the game has none like that".into()),
            _ => Err(self.none(entry, key)),
        }
    }

    /// Why there is no record of this name or key.
    fn none(&self, entry: &str, key: Option<u64>) -> Why {
        let shown = if entry.is_empty() { key.unwrap_or_default().to_string() } else { entry.to_owned() };
        let is =
            |gone: &&(u64, Vec<u8>, String)| Some(gone.0) == key || !entry.is_empty() && gone.1 == entry.as_bytes();
        match self.gone.iter().rev().find(is) {
            Some((.., by)) => format!("{by} takes {shown} out of the game"),
            None => format!("the game has no {shown}"),
        }
    }

    /// Whether `record` is as `asked`. (What its name and key say is asked first: reading it takes far longer.)
    fn is_like(&self, record: &Record, asked: &Asked) -> bool {
        asked.fits(record, None).unwrap_or_else(|| {
            let parts = self.read(&record.bytes);
            parts.is_ok_and(|parts| asked.fits(record, Some(&Finder::new(&parts, &record.bytes))) == Some(true))
        })
    }

    /// Whether `record` is one with goods, or could be.
    pub(super) fn has_rows(&self, record: &[u8]) -> bool {
        self.read(record).is_ok_and(|parts| record::find(ROWS, &parts, record).is_ok())
    }

    /// The number of the next record in the list the game makes of all parts: the DLC's records stand in for the
    /// game's of the same key, and have numbers after those that stay.
    fn next_number(&self) -> Option<u32> {
        let mut above = HashSet::new();
        let mut last = None;
        for part in self.parts.iter().rev() {
            last = last
                .max(part.records.iter().filter(|r| !above.contains(&r.key)).filter_map(|r| r.number(part.key)).max());
            above.extend(part.records.iter().map(|r| r.key));
        }
        last.map_or(Some(0), |last| last.checked_add(1))
    }

    /// The records of the game to make one given field by field from, those that fitted others first.
    fn bases(&self) -> impl Iterator<Item = &Record> {
        let fitted = self
            .fitted
            .iter()
            .filter_map(|key| self.parts.iter().rev().find_map(|part| part.keys.get(key).map(|at| &part.records[*at])));
        fitted.chain(self.spread())
    }

    /// All records: alike ones are beside each other in the game, so some of everywhere first, then those between them.
    fn spread(&self) -> impl Iterator<Item = &Record> {
        let every = |from| self.parts.iter().flat_map(move |part| part.records.iter().skip(from).step_by(SPREAD));
        (0..SPREAD).flat_map(every)
    }
}

impl Elsewhere for Editor<'_> {
    fn condition(&self, key: u64) -> Result<Vec<u8>, Why> {
        self.conditions.ok_or("the game's conditions aren't at hand")?(key)
    }

    fn like(&self, field: &Field) -> Option<(Vec<Part>, Vec<u8>)> {
        if let Some(seen) = self.seen.borrow().get(field) {
            return seen.clone();
        }
        let found = self.spread().find_map(|record| {
            let parts = self.read(&record.bytes).ok()?;
            let part = with(&parts, field, &record.bytes)?;
            Some((part.inside().to_vec(), record.bytes.clone()))
        });
        self.seen.borrow_mut().insert(field.clone(), found.clone());
        found
    }
}

/// Makes those of `changes` that are for `record` (its layout: `parts`) when they only set values as long as those before:
/// the record must be laid out the same once more after it, read by `reader`. (Mods have hundreds of these, for thousands
/// of records.) What isn't as simple is left to [`Editor::alike`].
fn simply(record: &Record, parts: Vec<Part>, (changes, after): Together, reader: &Reader) -> Read {
    let finder = Finder::new(&parts, &record.bytes);
    let fits = |asked: &Asked| asked.fits(record, Some(&finder)) == Some(true);
    let is_for_it = |i: &usize| changes[*i].as_ref().is_ok_and(|c| fits(&c.matching));
    let which: Vec<usize> = (0..changes.len()).filter(is_for_it).collect();
    if which.is_empty() {
        return Read::NotForIt;
    }
    let make = || {
        // (one that asks what another one sets has to be asked again after it, also when it wasn't for the record)
        if after.iter().any(|before| before.iter().any(|i| which.contains(i))) {
            return None;
        }
        let mut bytes = record.bytes.clone();
        for &i in &which {
            let deed = changes[i].as_ref().ok().map(|c| c.deed).filter(|deed| deed.op == "set" && deed.asked.is_null());
            let Deed { path, value, .. } = deed?;
            let place = record::find(path, &parts, &bytes).ok()?;
            let new = record::write(&record::for_place(path, value), place.shape, &bytes, place.field, &Here).ok()?;
            let range = place.range();
            if new.len() != range.len() {
                return None;
            }
            bytes[range].copy_from_slice(&new);
        }
        let now = record::parts(&reader(&bytes).ok()?);
        (now == parts).then_some(bytes)
    };
    match make() {
        Some(bytes) => Read::Made(bytes, which),
        None => Read::Other(parts),
    }
}

/// The path of `rest` in each item of `list` that is as `asked`, and so on in the lists `rest` goes through. (One of those
/// may have none.)
fn each_item(
    list: &str,
    rest: &str,
    asked: &Asked,
    (parts, record): (&[Part], &[u8]),
    paths: &mut Vec<String>,
) -> Result<(), Why> {
    for item in 0..record::items(list, parts, record).len() {
        let path = format!("{list}[{item}]");
        if !asked.fits_item(&Finder::new(record::find(&path, parts, record)?.shape, record)) {
            continue;
        }
        let path = path + rest;
        match path.split_once(EACH) {
            Some((list, rest)) => each_item(list, rest, &Asked::All(Vec::new()), (parts, record), paths)?,
            None => paths.push(path),
        }
    }
    Ok(())
}

/// The paths of the items `deed` is for by its `where`: of a list it goes through, else of the list it changes.
fn wanted_items(deed: &Deed, parts: &[Part], record: &[u8]) -> Result<Vec<String>, Why> {
    let (list, rest) = deed.path.split_once(EACH).unwrap_or((deed.path, ""));
    let mut paths = Vec::new();
    each_item(list, rest, &Asked::read(deed.asked)?, (parts, record), &mut paths)?;
    Ok(paths)
}

/// The record a change is for: its name and its key.
pub fn record_of(change: &Value) -> (&str, Option<u64>) {
    let entry = change["entry"].as_str().unwrap_or_default();
    (entry, change["key"].as_u64().or_else(|| entry.parse().ok()))
}

/// What a change asks of the records it is for (its `match`).
enum Asked {
    All(Vec<Asked>),
    Of(String, Test),
}

/// What is asked of one field.
enum Test {
    OneOf(Vec<Value>),
    NoneOf(Vec<Value>),
    /// From the one up to the other.
    Within(u64, u64),
    /// How many items the list has.
    Count(u64),
    Contains(String),
    ContainsNot(String),
}

impl Asked {
    fn read(matching: &Value) -> Result<Self, Why> {
        let mut all = Vec::new();
        // (what can't be read may not pass for asking nothing: the change would be for everything)
        let fields = match matching {
            Value::Object(fields) => fields,
            Value::Null => return Ok(Self::All(all)),
            _ => return Err(format!("what it asks isn't known to this version of Stroma: {matching}")),
        };
        for (path, asked) in fields {
            let unknown = || format!("what it asks of {path} isn't known to this version of Stroma");
            if path == "$and" {
                let each = asked.as_array().ok_or_else(unknown)?;
                all.extend(each.iter().map(Self::read).collect::<Result<Vec<_>, _>>()?);
                continue;
            }
            if path.starts_with('$') {
                return Err(unknown());
            }
            let Value::Object(tests) = asked else {
                all.push(Self::Of(path.clone(), Test::OneOf(items(asked).to_vec())));
                continue;
            };
            for (op, value) in tests {
                let number = || value.as_u64().ok_or_else(unknown);
                let test = match (op.as_str(), value) {
                    ("$eq", value) => Test::OneOf(vec![value.clone()]),
                    ("$ne", value) => Test::NoneOf(vec![value.clone()]),
                    ("$in", Value::Array(values)) => Test::OneOf(values.clone()),
                    ("$nin", Value::Array(values)) => Test::NoneOf(values.clone()),
                    ("$gt", _) => {
                        number()?.checked_add(1).map_or(Test::OneOf(vec![]), |least| Test::Within(least, u64::MAX))
                    }
                    ("$gte", _) => Test::Within(number()?, u64::MAX),
                    ("$lt", _) => number()?.checked_sub(1).map_or(Test::OneOf(vec![]), |most| Test::Within(0, most)),
                    ("$lte", _) => Test::Within(0, number()?),
                    ("$count", _) => Test::Count(number()?),
                    ("$contains", Value::String(text)) => Test::Contains(text.clone()),
                    ("$ncontains", Value::String(text)) => Test::ContainsNot(text.clone()),
                    _ => return Err(unknown()),
                };
                all.push(Self::Of(path.clone(), test));
            }
        }
        Ok(Self::All(all))
    }

    /// Whether what it asks may be another answer once the field at `path` is set.
    fn asks_of(&self, path: &str) -> bool {
        let plain = |path: &str| path.replace('_', "").to_ascii_lowercase();
        match self {
            Self::All(all) => all.iter().any(|asked| asked.asks_of(path)),
            Self::Of(of, _) => {
                let (of, path) = (plain(of), plain(path));
                of.starts_with(&path) || path.starts_with(&of)
            }
        }
    }

    /// Whether `record` is so; None when that takes what is `read` of it.
    fn fits(&self, record: &Record, read: Option<&Finder>) -> Option<bool> {
        match self {
            Self::All(all) => {
                let each: Vec<Option<bool>> = all.iter().map(|asked| asked.fits(record, read)).collect();
                if each.contains(&Some(false)) {
                    Some(false)
                } else {
                    (!each.contains(&None)).then_some(true)
                }
            }
            Self::Of(path, test) if path == "key" => Some(test.of_number(record.key)),
            Self::Of(path, test) if path == "string_key" => Some(test.of_text(&String::from_utf8_lossy(&record.name))),
            Self::Of(path, test) => read.map(|finder| test.of_field(path, finder)),
        }
    }

    /// Whether the item of a list that `read` finds things in is so.
    fn fits_item(&self, read: &Finder) -> bool {
        match self {
            Self::All(all) => all.iter().all(|asked| asked.fits_item(read)),
            Self::Of(path, test) => test.of_field(path, read),
        }
    }
}

impl Test {
    /// Of what is at `path`: a number, a text, or a list when it asks how many.
    fn of_field(&self, path: &str, read: &Finder) -> bool {
        if let Self::Count(count) = self {
            return read.count(path) == Some(*count);
        }
        let number = read.number(path).map(|number| self.of_number(number));
        number.or_else(|| read.text(path).map(|text| self.of_text(&text))).unwrap_or_default()
    }

    fn of_number(&self, number: u64) -> bool {
        match self {
            Self::OneOf(values) => values.iter().any(|v| v.as_u64() == Some(number)),
            Self::NoneOf(values) => !values.iter().any(|v| v.as_u64() == Some(number)),
            Self::Within(least, most) => (*least..=*most).contains(&number),
            Self::Count(_) | Self::Contains(_) | Self::ContainsNot(_) => false,
        }
    }

    fn of_text(&self, text: &str) -> bool {
        match self {
            Self::OneOf(values) => values.iter().any(|v| v.as_str() == Some(text)),
            Self::NoneOf(values) => !values.iter().any(|v| v.as_str() == Some(text)),
            Self::Within(..) | Self::Count(_) => false,
            Self::Contains(part) => text.contains(&**part),
            Self::ContainsNot(part) => !text.contains(&**part),
        }
    }
}

/// What a change adds to a list: one item, or several.
fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(std::slice::from_ref(value), Vec::as_slice)
}

fn new_value(change: &Value) -> Option<&Value> {
    change.get("new").or_else(|| change.get("value"))
}

/// Whether `path` is in a shop's rows.
fn is_rows(path: &str) -> bool {
    path.to_ascii_lowercase().replace('_', "").starts_with(ROWS)
}

/// The part for `field` with something in it, anywhere in `parts`.
fn with<'p>(parts: &'p [Part], field: &Field, record: &[u8]) -> Option<&'p Part> {
    parts.iter().find_map(|part| {
        let is = part.field.as_ref() == Some(field) && record::filled(part.inside(), record);
        if is {
            Some(part)
        } else {
            with(&part.parts, field, record)
        }
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::tables::record::tests::{read, records};
    use serde_json::json;

    /// A table of the records of [`records`], called `Empty` and `Full`.
    pub(crate) fn table() -> [Vec<u8>; 2] {
        let records = records().into_iter().zip([(1, "Empty"), (2, "Full")]).map(|(bytes, (key, name))| Record {
            key,
            name: name.into(),
            bytes,
        });
        Table::of(2, 4, records.collect()).write().unwrap()
    }

    /// Reads a shop: its key and number, how many can be bought and sold, and rows of what is in [`row`].
    #[allow(clippy::unnecessary_wraps)]
    pub(crate) fn shop(record: &[u8]) -> Result<Vec<Node>, String> {
        let field = |name: &str| {
            let (class, name) = name.split_once('.')?;
            Some(Field { class: class.into(), name: name.into() })
        };
        let one =
            |name: &str, start: usize, len: usize| Node { field: field(name), start, end: start + len, parts: None };
        let of = |name: &str, parts: Vec<Node>| {
            let (start, end) = (parts[0].start, parts[parts.len() - 1].end);
            Node { field: field(name), start, end, parts: Some(parts) }
        };
        let mut nodes = vec![one("S._key", 0, 4), one("S._staticInfoIndex", 4, 4)];
        nodes.extend([one("S._buyableStockCount", 8, 1), one("S._sellableStockCount", 9, 1)]);
        nodes.push(one("S._stockDataList", 10, 4));
        for at in (14..record.len()).step_by(6) {
            let names = ["stockIndex", "importantSaveIndex", "isStockSellable", "isStockBuyable", "isRestoreItem"];
            let mut row: Vec<Node> =
                names.iter().enumerate().map(|(i, name)| one(&format!("R._{name}"), at + i, 1)).collect();
            row.push(of("R._dropInfoData", vec![one("D._keyRaw", at + 5, 1), one("D._none", at + 6, 0)]));
            nodes.push(of("S._stockDataList", row));
        }
        Ok(nodes)
    }

    #[test]
    fn a_shops_rows_are_in_the_games_order() {
        // (number, save number, sold, bought, to be bought back, item)
        let rows = [[0, 0, 0, 1, 1, 7], [1, 1, 1, 0, 0, 8], [9, 1, 0, 1, 1, 9], [9, 4, 0, 1, 1, 7]];
        let shop_of = |head: [u8; 2], rows: &[[u8; 6]]| {
            [&[1, 0, 0, 0, 0, 0, 0, 0][..], &head, &[4, 0, 0, 0], &rows.concat()].concat()
        };
        let mut editor = Editor::new(Vec::new(), &shop);
        let new = HashSet::from([9]);
        editor.items = Some(&new);
        let after = [[0, 0, 0, 1, 1, 7], [1, 1, 0, 1, 0, 9], [2, 4, 0, 1, 1, 7], [3, 5, 1, 0, 0, 8]];
        assert_eq!(editor.numbered(&shop_of([1, 1], &rows)).unwrap(), shop_of([3, 1], &after));

        // (a shop mods add is one too)
        let record = Record { key: 1, name: b"Shop".to_vec(), bytes: shop_of([1, 1], &rows) };
        let mut editor = Editor::new(vec![Table::of(2, 4, vec![record])], &shop);
        editor.items = Some(&new);
        editor.edit("One", &json!({"op": "clone_record", "source_key": 1, "new_key": 2})).unwrap();
        let made = editor.done().unwrap().remove(0);
        assert_eq!(made.records[0].bytes, shop_of([1, 1], &rows), "the game's own stays");
        assert_eq!(made.records[1].bytes[8..], shop_of([3, 1], &after)[8..]);
    }

    #[test]
    fn items_and_records_are_taken_out() {
        let [header, body] = table();
        let own = Table::read(&header, &body).unwrap();
        // (a DLC with the last of the records, numbered on from the game's)
        let mut dlc = own.clone();
        dlc.records.remove(0);
        dlc.records[0].bytes[4] = 7;
        dlc.index();
        let (first, second) = (own.records[0].key, own.records[1].key);
        let mut editor = Editor::new(vec![own.clone(), dlc.clone()], &read);
        let lists = |editor: &Editor, of: &str| {
            let table = &editor.parts[0];
            let bytes = &table.records[table.find(of, None).unwrap()].bytes;
            let parts = editor.read(bytes).unwrap();
            record::items("icon_list", &parts, bytes).iter().map(|at| bytes[at.clone()].to_vec()).collect::<Vec<_>>()
        };
        let mut edit = |change: Value| editor.edit("One", &change);
        let list = |op: &str, more: Value| {
            let mut change = json!({"entry": "Full", "field": "icon_list", "op": op});
            change.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            change
        };
        let icon = |path: u64| json!({"icon_path": path, "state_list": []});
        edit(list("set", json!({"new": [icon(1), icon(2), icon(3)]}))).unwrap();
        edit(list("list_set", json!({"where": {"icon_path": {"$gte": 2}}, "new": icon(8)}))).unwrap();
        edit(list("list_merge", json!({"merge_key": "icon_path", "new": [icon(1), icon(9)]}))).unwrap();
        let all = lists(&editor, "Full");
        assert_eq!(
            all.iter().map(|icon| icon[0]).collect::<Vec<_>>(),
            [1, 8, 3, 9],
            "only the first is replaced, and what is there isn't added again"
        );
        let mut edit = |change: Value| editor.edit("One", &change);
        edit(list("list_remove", json!({"where": {"icon_path": {"$ne": 8}}}))).unwrap();
        for (change, why) in [
            (json!({"where": {"icon_path": 5}}), "none it is for"),
            (json!({}), "for which items (where)"),
            (json!({"where": {"$or": []}}), "what it asks of $or isn't known"),
        ] {
            let said = edit(list("list_remove", change)).unwrap_err();
            assert!(said.contains(why), "{said}");
        }
        let said = edit(list("list_merge", json!({"new": [icon(1)]}))).unwrap_err();
        assert!(said.contains("merge_key"), "{said}");
        assert_eq!(lists(&editor, "Full").len(), 1);

        editor.edit("Two", &json!({"op": "clone_record", "source_key": second, "new_key": 70})).unwrap();
        let matching = json!({"op": "delete_record", "match": {"key": [first]}});
        assert!(!Editor::go_together(&matching, &json!({"match": {"key": 1}, "field": "is_on", "new": 1})));
        assert_eq!(
            editor.edit_all("One", &[&matching, &json!({"op": "delete_record", "key": 999})]),
            [Ok(()), Err("the game has no 999".into())]
        );
        editor.edit("One", &json!({"op": "delete_record", "entry": "Another Name", "key": second})).unwrap();
        let said = editor.edit("Two", &json!({"key": second, "field": "is_on", "new": 1})).unwrap_err();
        assert_eq!(said, format!("One takes {second} out of the game"));
        let said = editor.edit("Two", &json!({"op": "clone_record", "source_key": second, "new_key": 71})).unwrap_err();
        assert_eq!(said, format!("nothing to copy: One takes {second} out of the game"));
        let made = editor.done().unwrap();
        assert!(made[0].counts(), "the game's own count from 0 up");
        assert!(made.iter().all(|part| part.records.iter().map(|r| r.key).eq([70])), "of the DLC's too");
        assert!(made[1].records[0].number(4) > Some(7), "a DLC's keep their numbers");
    }

    #[test]
    fn a_table_is_changed_and_grows() {
        let [header, body] = table();
        let table = Table::read(&header, &body).unwrap();
        assert_eq!(table.write().unwrap(), [header.clone(), body.clone()]);
        assert!(Table::read(&header, &body[..body.len() - 1]).is_none());
        assert_eq!(table.samples().count(), 3);

        let reader = read;
        // (a DLC with a copy of its own of `Full`, and a record more)
        let mut dlc = Table::read(&header, &body).unwrap();
        dlc.records.remove(0);
        dlc.records.push(Record { key: 3, name: "Dlc".into(), bytes: dlc.records[0].bytes.clone() });
        dlc.records[1].bytes[..8].copy_from_slice(&[3, 0, 0, 0, 2, 0, 0, 0]);
        dlc.index();
        let mut editor = Editor::new(vec![table, dlc], &reader);
        let mut edit = |change: Value| editor.edit("One", &change);
        edit(json!({"entry": "Empty", "key": 9, "op": "set", "field": "is_on", "new": 0})).unwrap();
        edit(json!({"entry": "1", "op": "list_append", "field": "use_list", "new": 4})).unwrap();
        edit(json!({"key": 2, "op": "array_append", "field": "use_list", "value": [4, 4]})).unwrap();
        edit(json!({"op": "clone_record", "source_key": 1, "new_key": 70000, "patches": [
            {"path": "string_key", "new": "Mine"}, {"path": "item_memo", "field": "item_memo", "new": "m"},
            {"path": "icon_list", "new": [{"icon_path": 1, "state_list": []}]}]}))
        .unwrap();
        let why = |change: Value, editor: &mut dyn FnMut(Value) -> Result<(), Why>| editor(change).unwrap_err();
        assert_eq!(why(json!({"entry": "Gone", "field": "is_on", "new": 0}), &mut edit), "the game has no Gone");
        assert!(why(json!({"entry": "Full", "op": "swap", "field": "is_on", "new": 0}), &mut edit).contains("swap"));
        assert!(why(json!({"op": "clone_record", "source_key": 5, "new_key": 6}), &mut edit).contains("no 5"));

        let copy = |source: u64, new: u64| json!({"op": "clone_record", "source_key": source, "new_key": new});
        assert_eq!(editor.edit("Two", &copy(1, 70000)).unwrap_err(), "One adds another 70000 already");
        editor.edit("Two", &copy(3, 80000)).unwrap();
        editor.edit("One", &copy(3, 80000)).unwrap();
        let mut edit = |change: Value| editor.edit("One", &change);
        edit(json!({"entry": "Dlc", "op": "scale", "field": "use_list[0]", "factor": 1.5})).unwrap();
        edit(json!({"entry": "Dlc", "op": "set", "field": "is_on", "new": 1})).unwrap();
        let mut after = editor.done().unwrap().into_iter().map(|t| {
            let [header, body] = t.write().unwrap();
            Table::read(&header, &body).unwrap()
        });
        let (after, dlc) = (after.next().unwrap(), after.next().unwrap());
        assert!(after.counts() && !dlc.counts() && after.like(&dlc));
        let numbers: Vec<_> = dlc.records.iter().map(|r| (r.key, r.number(4), r.bytes[8])).collect();
        assert_eq!(
            numbers,
            [(2, Some(1), 0), (3, Some(2), 1), (70000, Some(3), 0), (80000, Some(4), 0)],
            "counted through both"
        );
        assert_eq!(dlc.records[0].bytes, after.records[1].bytes, "the same change in both");
        let names: Vec<_> = after.records.iter().map(|r| String::from_utf8_lossy(&r.name).into_owned()).collect();
        assert_eq!(names, ["Empty", "Full", "Mine", "Dlc_80000"]);
        assert_eq!(after.records[0].bytes[8], 0);
        assert!(after.records[0].bytes[17..].starts_with(&[1, 1, 0, 0, 0, 4, 0, 0, 0]));
        assert!(after.records[1].bytes[31..].starts_with(&[1, 3, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0]));
        assert_eq!(after.records[2].bytes[..8], [0x70, 0x11, 1, 0, 2, 0, 0, 0]);
    }

    #[test]
    fn a_dlcs_part_alone_whole_records_and_items_that_are_so() {
        let [header, body] = table();
        let read_table = || Table::read(&header, &body).unwrap();
        let reader = read;
        let mut editor = Editor::new(vec![read_table(), read_table()], &reader);
        editor.only = Some(1);
        editor.edit("One", &json!({"key": 1, "field": "is_on", "new": 0})).unwrap();
        editor.edit("One", &json!({"op": "clone_record", "source_key": 1, "new_key": 9})).unwrap();
        let alike = json!({"match": {"key": 2}, "field": "is_on", "new": 1});
        assert_eq!(editor.edit_all("One", &[&alike]), [Ok(())]);
        editor.only = None;
        let known = [header.clone(), body.clone()];
        assert_eq!(editor.parts[0].write().unwrap(), known, "the game's own stays");
        editor.edit("One", &json!({"op": "clone_record", "source_key": 2, "new_key": 9})).unwrap();
        let parts = editor.done().unwrap();
        assert_eq!(parts[0].records[2].bytes[8..], parts[1].records[1].bytes[8..], "a copy of what the game takes");
        assert_eq!(parts[1].records.iter().map(|r| (r.key, r.bytes[8])).collect::<Vec<_>>(), [(1, 0), (2, 1), (9, 0)]);
        assert_eq!(parts[1].records[2].bytes[8..], parts[1].records[0].bytes[8..], "the one for it alone");

        // (a whole record: its name, its key, and what comes after its number)
        let whole = |key: u8, rest: &[u8]| {
            use base64::Engine as _;
            let bytes = [&[3, 0, 0, 0][..], b"New", &[key, 0, 0, 0], rest].concat();
            base64::engine::general_purpose::STANDARD.encode(bytes)
        };
        let full = records()[1].clone();
        let set = |text: String| json!({"key": 1, "field": WHOLE, "new": text});
        let new = json!({"op": "new_record", "new_key": 7, "template": {"key": 7, "string_key": "New", WHOLE: whole(7, &full[8..])}});
        let (made, after) = changed(&[set(whole(1, &full[8..])), set(whole(2, &full[8..])), set(whole(1, &[1])), new]);
        assert_eq!(made.iter().map(Result::is_ok).collect::<Vec<_>>(), [true, false, false, true]);
        assert_eq!(after.records[0].bytes, [&[1, 0, 0, 0, 0, 0, 0, 0], &full[8..]].concat());
        assert_eq!(
            (&*after.records[2].name, &after.records[2].bytes[..8]),
            (&b"New"[..], &[7, 0, 0, 0, 2, 0, 0, 0][..])
        );

        // (each item of a list, or those that are as asked)
        let icons = json!([{"icon_path": 1, "state_list": [5]}, {"icon_path": 2, "state_list": [6, 7]}]);
        let all = [
            json!({"key": 2, "field": "icon_list", "new": icons}),
            json!({"key": 2, "field": "icon_list[*].state_list[0]", "new": 8}),
            json!({"key": 2, "field": "icon_list[*].state_list[0]", "where": {"icon_path": 2}, "new": 9}),
            json!({"key": 2, "field": "icon_list[*].icon_path", "where": {"state_list": {"$count": 2}}, "new": 3}),
            json!({"key": 2, "field": "icon_list[*].icon_path", "where": {"icon_path": 77}, "new": 3}),
            json!({"key": 2, "field": "is_on", "where": {"icon_path": 77}, "new": 3}),
            json!({"match": {"item_memo": "hi", "icon_list": {"$count": 2}}, "field": "is_on", "new": 1}),
        ];
        let (made, after) = changed(&all);
        assert_eq!(made.iter().map(Result::is_ok).collect::<Vec<_>>(), [true, true, true, true, false, false, true]);
        let want = [
            json!({"key": 2, "field": "is_on", "new": 1}),
            json!({"key": 2, "field": "icon_list", "new":
            [{"icon_path": 1, "state_list": [8]}, {"icon_path": 3, "state_list": [9, 7]}]}),
        ];
        assert_eq!(after.write(), changed(&want).1.write());

        // (what can't be read isn't for everything; a list in the list may have nothing in it)
        let empty = json!([{"icon_path": 1, "state_list": [5, 6]}, {"icon_path": 2, "state_list": []}]);
        let all = [
            json!({"key": 2, "field": "icon_list", "new": empty}),
            json!({"key": 2, "field": "icon_list[*].state_list[*]", "new": 8}),
            json!({"key": 2, "field": "icon_list[*].state_list", "op": "list_append", "new": 9}),
            json!({"key": 2, "field": "icon_list[*].icon_path", "where": [{"icon_path": 1}], "new": 7}),
            json!({"key": 2, "field": "icon_list[*].icon_path", "where": "icon_path", "new": 7}),
            json!({"match": {"$and": {"key": 2}}, "field": "is_on", "new": 1}),
        ];
        let (made, after) = changed(&all);
        assert_eq!(made.iter().map(Result::is_ok).collect::<Vec<_>>(), [true, true, true, false, false, false]);
        let want = json!([{"icon_path": 1, "state_list": [8, 8, 9]}, {"icon_path": 2, "state_list": [9]}]);
        assert_eq!(after.write(), changed(&[json!({"key": 2, "field": "icon_list", "new": want})]).1.write());
    }

    #[test]
    fn a_renamed_record_is_found_by_either_name() {
        use base64::Engine as _;
        let full = &records()[1][8..];
        let whole = |key: u8, name: &str| {
            let bytes = [&[4, 0, 0, 0][..], name.as_bytes(), &[key, 0, 0, 0], full].concat();
            base64::engine::general_purpose::STANDARD.encode(bytes)
        };
        let (made, after) = changed(&[
            json!({"entry": "Empty", "field": "string_key", "new": "Mine"}),
            json!({"entry": "Empty", "field": "is_on", "new": 0}),
            json!({"entry": "Mine", "field": "item_memo", "new": "m"}),
            json!({"entry": "Full", "field": "string_key", "new": "Mine"}),
            json!({"key": 2, "field": WHOLE, "new": whole(2, "Mine")}),
            json!({"key": 2, "field": WHOLE, "new": whole(2, "Next")}),
            json!({"entry": "Full", "field": "string_key", "new": "Empty"}),
            json!({"entry": "Empty", "field": "is_on", "new": 1}),
        ]);
        assert_eq!(
            made.iter().map(Result::is_ok).collect::<Vec<_>>(),
            [true, true, true, false, false, true, true, true]
        );
        let names: Vec<_> = after.records.iter().map(|r| (&r.name[..], r.bytes[8])).collect();
        assert_eq!(names, [(&b"Mine"[..], 0), (b"Empty", 1)], "a name let go is another's to take");
    }

    /// The table with `changes` made in it, each as it went.
    fn changed(changes: &[Value]) -> (Vec<Result<(), Why>>, Table) {
        let [header, body] = table();
        let reader = read;
        let mut editor = Editor::new(vec![Table::read(&header, &body).unwrap()], &reader);
        let all: Vec<&Value> = changes.iter().collect();
        let runs = all.chunk_by(|one, other| Editor::go_together(one, other));
        let made = runs.flat_map(|run| editor.edit_all("One", run)).collect();
        (made, editor.done().unwrap().remove(0))
    }

    #[test]
    fn changes_together_are_as_those_one_by_one() {
        let changes = [
            json!({"entry": "Full", "field": "is_on", "new": 1}),
            json!({"entry": "Full", "op": "set", "field": "item_memo", "new": "longer"}),
            json!({"entry": "Full", "field": "use_list[0]", "new": 6}),
            json!({"entry": "Full", "op": "list_append", "field": "use_list", "new": 7}),
            json!({"entry": "Full", "op": "list_extend", "field": "use_list", "new": [8, 9]}),
            json!({"entry": "Empty", "field": "is_on", "new": 0}),
            json!({"entry": "Empty", "field": "gone", "new": 0}),
            json!({"entry": "Empty", "field": "is_on", "new": 1}),
        ];
        let (made, together) = changed(&changes);
        let failed: Vec<usize> = (0..made.len()).filter(|&i| made[i].is_err()).collect();
        assert_eq!(failed, [6], "the one with no such field, the others are made");
        let [header, body] = table();
        let reader = read;
        let mut editor = Editor::new(vec![Table::read(&header, &body).unwrap()], &reader);
        for change in &changes {
            drop(editor.edit("One", change));
        }
        assert_eq!(together.write(), editor.done().unwrap().remove(0).write());
        assert!(together.records[1].bytes.windows(5).any(|w| w == [4, 0, 0, 0, 6]), "6, 7, 8, 9");
    }

    /// Those made while the table is read come to the same as each made by itself.
    #[test]
    fn changes_for_all_alike_are_as_those_one_by_one() {
        let is = |on: u64| json!({"is_on": {"$in": [on]}});
        let all = json!({"key": {"$gt": 0}});
        let simple = [
            json!({"match": all, "field": "is_on", "new": 1}),
            json!({"match": all, "field": "gone", "new": 1}),
            json!({"match": {"string_key": "Full"}, "field": "use_list[0]", "new": 6}),
        ];
        // (the second asks what the first set; a longer text)
        let one_after_the_other = [
            json!({"match": is(1), "field": "is_on", "new": 0}),
            json!({"match": is(0), "field": "is_on", "new": 1}),
            json!({"match": all, "field": "item_memo", "new": "longer"}),
        ];
        for changes in [&simple[..], &one_after_the_other[..], &simple[..1]] {
            let (made, together) = changed(changes);
            let [header, body] = table();
            let reader = read;
            let mut editor = Editor::new(vec![Table::read(&header, &body).unwrap()], &reader);
            let singly: Vec<bool> = changes.iter().map(|change| editor.edit_all("One", &[change])[0].is_ok()).collect();
            assert_eq!(made.iter().map(Result::is_ok).collect::<Vec<_>>(), singly);
            assert!(singly[0], "{made:?}");
            let table = editor.done().unwrap().remove(0);
            assert_eq!(together.write(), table.write());
            assert_ne!(table.write(), Some([header, body]), "something is changed");
        }
    }

    #[test]
    fn the_forms_mods_use_are_made() {
        let (made, after) = changed(&[
            json!({"entry": "Full", "op": "add", "field": "use_list[0]", "new": -2}),
            json!({"entry": "Full", "op": "add", "field": "use_list[0]", "new": -2}),
            json!({"entry": "Full", "op": "list_merge", "merge_key": "key", "field": "use_list", "new": [1, 5]}),
            json!({"entry": "Full", "op": "list_merge", "merge_key": "key", "field": "icon_list", "new": [{"a": 1}]}),
        ]);
        assert!(made[0].is_ok() && made[2].is_ok(), "{made:?}");
        assert!(made[1].as_ref().is_err_and(|why| why.contains("doesn't fit")), "below nothing: {made:?}");
        assert!(made[3].is_err());
        assert!(after.records[1].bytes.windows(12).any(|w| w == [2, 0, 0, 0, 1, 0, 0, 0, 5, 0, 0, 0]), "1 was there");

        // (records by what they have)
        let (made, after) = changed(&[
            json!({"match": {"use_list[0]": {"$in": [2, 3]}}, "op": "set", "field": "is_on", "new": 1}),
            json!({"match": {"is_on": 1}, "op": "list_append", "field": "use_list", "new": 4}),
            json!({"match": {"is_on": [7]}, "field": "is_on", "new": 0}),
            json!({"match": {"is_on": {"$regex": 0}}, "field": "is_on", "new": 0}),
            json!({"match": {"string_key": {"$contains": "ul", "$ncontains": "Em"}}, "field": "is_on", "new": 1}),
            json!({"match": {"$and": [{"is_on": {"$gt": 1}}, {"key": {"$nin": [0]}}]}, "field": "is_on", "new": 0}),
        ]);
        assert!(made[4].is_ok());
        assert_eq!(made[5].as_ref().unwrap_err(), "the game has none like that");
        assert!(made[0].is_ok() && made[1].is_ok(), "{made:?}");
        assert_eq!(made[2].as_ref().unwrap_err(), "the game has none like that");
        assert!(made[3].as_ref().unwrap_err().contains("is_on isn't known"));
        assert_eq!((after.records[0].bytes[8], after.records[1].bytes[8]), (1, 1));
        assert!(after.records[1].bytes.windows(12).any(|w| w == [2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0]));

        // (a record given whole)
        let whole = json!({
            "key": 9, "string_key": "Whole", "is_on": 0, "item_memo": "all", "icon_list": [], "use_list": [1],
            "size": [1, 1, 1], "name": {"category": 0, "index": 0, "default": ""},
        });
        let mut part = whole.clone();
        part.as_object_mut().unwrap().remove("size");
        let (made, after) = changed(&[
            json!({"op": "new_record", "new_key": 9, "template": whole}),
            json!({"op": "new_record", "new_key": 10, "template": {"key": 10, "gone": 1}}),
            json!({"op": "new_record", "new_key": 11}),
            json!({"op": "new_record", "new_key": 12, "template": part}),
        ]);
        assert!(made[0].is_ok() && made[1].is_err() && made[2].is_err(), "{made:?}");
        assert_eq!(made[3].as_ref().unwrap_err(), "12: it doesn't say its size", "never what another record has there");
        let mut unnamed = whole.clone();
        unnamed.as_object_mut().unwrap().remove("string_key");
        let mut more = whole.clone();
        more["gone"] = json!(1);
        let (made, _) = changed(&[
            json!({"op": "new_record", "new_key": 13, "template": unnamed}),
            json!({"op": "new_record", "new_key": 14, "template": more}),
        ]);
        assert_eq!(made[0].as_ref().unwrap_err(), "13: it doesn't say its string_key");
        assert!(made[1].as_ref().unwrap_err().contains("gone"), "{made:?}");
        assert_eq!((after.records.len(), &after.records[2].name[..]), (3, &b"Whole"[..]));
        assert!(after.records[2].bytes.starts_with(&[9, 0, 0, 0, 2, 0, 0, 0, 0, 3, 0, 0, 0, b'a', b'l', b'l']));
    }
}
