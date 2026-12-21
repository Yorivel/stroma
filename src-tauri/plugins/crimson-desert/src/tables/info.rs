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

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::Value;

use super::record::{self, Like, Part, Why};
use crate::exe::run::Node;
use crate::exe::Field;

/// How many records are looked at for what an item of a list looks like.
const LOOKED_AT: usize = 500;

struct Record {
    key: u64,
    name: Vec<u8>,
    bytes: Vec<u8>,
}

/// A table's records, and how wide its counts and keys are.
pub struct Table {
    count: usize,
    key: usize,
    records: Vec<Record>,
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
        (at == header.len() && next == body.len()).then_some(Self { count, key, records })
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
        let by_name = self.records.iter().position(|r| !name.is_empty() && r.name == name.as_bytes());
        by_name.or_else(|| self.records.iter().position(|r| Some(r.key) == key))
    }

    /// Some of its records, to try a reader on.
    pub fn samples(&self) -> impl Iterator<Item = &[u8]> {
        let last = self.records.len().saturating_sub(1);
        [0, last / 2, last].into_iter().filter_map(|i| self.records.get(i)).map(|r| &r.bytes[..])
    }

    /// Every record: its name and its bytes.
    #[cfg(test)]
    pub fn all(&self) -> impl Iterator<Item = (&[u8], &[u8])> {
        self.records.iter().map(|r| (&r.name[..], &r.bytes[..]))
    }
}

/// The game's reader of a table's records.
pub type Reader<'a> = dyn FnMut(&[u8]) -> Result<Vec<Node>, String> + 'a;

/// What an empty list's items look like, by field: the shape and record of one that has some.
type Seen = HashMap<Field, Option<(Vec<Part>, Vec<u8>)>>;

/// A table being changed: the game's, then what each DLC has over it.
pub struct Editor<'a> {
    parts: Vec<Table>,
    reader: RefCell<&'a mut Reader<'a>>,
    seen: RefCell<Seen>,
    /// The record read last: most are read again for the next change.
    last: RefCell<(Vec<u8>, Vec<Part>)>,
    /// The records mods added, by key, and the mod.
    added: HashMap<u64, String>,
    /// The shops whose rows changed.
    shops: BTreeSet<(usize, usize)>,
}

/// A shop's rows, and what numbers them.
const ROWS: &str = "stockdatalist";

impl<'a> Editor<'a> {
    /// To change the table in `parts`, whose records `reader` reads.
    pub fn new(parts: Vec<Table>, reader: &'a mut Reader<'a>) -> Self {
        Self {
            parts,
            reader: RefCell::new(reader),
            seen: RefCell::default(),
            last: RefCell::default(),
            added: HashMap::new(),
            shops: BTreeSet::new(),
        }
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

    fn read(&self, record: &[u8]) -> Result<Vec<Part>, Why> {
        if self.last.borrow().0 == record {
            return Ok(self.last.borrow().1.clone());
        }
        let parts = (self.reader.borrow_mut())(record).map(|nodes| record::parts(&nodes))?;
        self.last.replace((record.to_vec(), parts.clone()));
        Ok(parts)
    }

    /// A shop with its rows numbered as in every shop of the game, whatever the mods that added some say: a row's
    /// stock index is its place, the index saves know it by is its own, and the shop knows how many can be bought and
    /// sold.
    fn numbered(&self, shop: &[u8]) -> Result<Vec<u8>, Why> {
        let (mut bytes, parts) = (shop.to_vec(), self.read(shop)?);
        let at = |path: &str| record::find(path, &parts, shop).map(|place| place.range());
        let mut put = |path: &str, value: u64| {
            let range = at(path)?;
            let value = value.to_le_bytes();
            let len = range.len().min(value.len());
            bytes[range].copy_from_slice(&value[..len]);
            Ok::<_, Why>(())
        };
        let rows = record::length(ROWS, &parts, shop);
        let get = |path: &str| Ok::<_, Why>(number(shop, at(path)?.start, at(path)?.len()).unwrap_or_default());
        let row = |row: usize, field: &str| format!("{ROWS}[{row}].{field}");
        let saves = (0..rows).map(|i| get(&row(i, "important_save_index"))).collect::<Result<Vec<_>, _>>()?;
        let (mut taken, mut next) = (HashSet::new(), saves.iter().max().map_or(0, |max| max + 1));
        let (mut bought, mut sold) = (0, 0);
        for (i, save) in saves.into_iter().enumerate() {
            put(&row(i, "stock_index"), i as u64)?;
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

    /// Makes one of the changes (DMM's "intents") of the mod `from`.
    ///
    /// # Errors
    /// Why it can't be made; the table stays as it was.
    pub fn edit(&mut self, from: &str, change: &Value) -> Result<(), Why> {
        let op = change["op"].as_str().unwrap_or("set");
        if op == "clone_record" || op == "new_record" {
            return self.copy(from, change);
        }
        let path = change["field"].as_str().ok_or("it doesn't say which field")?;
        let value = change.get("new").or_else(|| change.get("value")).or_else(|| change.get("factor"));
        let value = value.ok_or("it doesn't say the new value")?;
        let entry = change["entry"].as_str().unwrap_or_default();
        let key = change["key"].as_u64().or_else(|| entry.parse().ok());
        // (a DLC's copy of the record is the one the game takes; its own is changed too, for who plays without)
        let mut winner = true;
        for part in (0..self.parts.len()).rev() {
            let Some(at) = self.parts[part].find(entry, key) else { continue };
            let record = &self.parts[part].records[at];
            match self.changed(&record.bytes, path, op, value) {
                Ok(bytes) => {
                    self.parts[part].records[at].bytes = bytes;
                    if path.to_ascii_lowercase().replace('_', "").starts_with(ROWS) {
                        self.shops.insert((part, at));
                    }
                }
                Err(why) if winner => return Err(format!("{}: {why}", String::from_utf8_lossy(&record.name))),
                Err(_) => {}
            }
            winner = false;
        }
        if winner {
            let name = if entry.is_empty() { key.unwrap_or_default().to_string() } else { entry.to_owned() };
            return Err(format!("the game has no {name}"));
        }
        Ok(())
    }

    /// `record` with `op` done to the field at `path`.
    fn changed(&self, record: &[u8], path: &str, op: &str, value: &Value) -> Result<Vec<u8>, Why> {
        let parts = self.read(record)?;
        let place = record::find(path, &parts, record)?;
        let like: Like = &|field| self.like(field);
        let values = value.as_array().map_or(std::slice::from_ref(value), Vec::as_slice);
        let new = match op {
            "set" => record::write(value, place.shape, record, place.field, like),
            "list_append" | "array_append" | "append" => {
                record::add(values, false, place.shape, record, place.field, like)
            }
            "list_union" => record::add(values, true, place.shape, record, place.field, like),
            "scale" => {
                let factor = value.as_f64().ok_or("it doesn't say by how much")?;
                record::scale(factor, place.shape, record, place.field)
            }
            _ => Err(format!("{op} isn't a change this version of Stroma knows")),
        }?;
        let mut bytes = record.to_vec();
        bytes.splice(place.range(), new);
        match self.read(&bytes) {
            Ok(_) => Ok(bytes),
            Err(why) => Err(format!("the game couldn't read {path} so ({why})")),
        }
    }

    /// Adds a record: one of the game's under a new key, with some fields changed.
    fn copy(&mut self, from: &str, change: &Value) -> Result<(), Why> {
        let source = change["source_key"].as_u64().or_else(|| change["template_key"].as_u64());
        let source = source.ok_or("it doesn't say which record it is a copy of")?;
        let key = change["new_key"].as_u64().ok_or("it has no new_key")?;
        let own = self.parts.first().map_or(0, |p| p.key);
        if own < 8 && key >> (own * 8) != 0 {
            return Err(format!("{key} is too high for a key"));
        }
        let copied = self.parts.iter().rev().find_map(|part| part.records.iter().find(|r| r.key == source));
        let copied = copied.ok_or_else(|| format!("the game has no {source} to copy"))?;
        let (mut name, mut bytes) = (copied.name.clone(), copied.bytes.clone());
        bytes[..own].copy_from_slice(&key.to_le_bytes()[..own]);
        for patch in change["patches"].as_array().into_iter().flatten() {
            let path =
                patch["path"].as_str().or_else(|| patch["field"].as_str()).ok_or("it doesn't say which field")?;
            let value = patch.get("new").or_else(|| patch.get("value")).ok_or("it doesn't say the new value")?;
            if path == "string_key" {
                name = value.as_str().ok_or("its string_key isn't a text")?.into();
            } else {
                bytes = self.changed(&bytes, path, "set", value).map_err(|why| format!("{key}: {why}"))?;
            }
        }
        if let Some(other) = self.added.get(&key).filter(|other| *other != from) {
            let there = self.parts.last().and_then(|p| p.records.iter().find(|r| r.key == key));
            let same = there.is_some_and(|r| r.name == name && r.bytes[own + 4..] == bytes[own + 4..]);
            return if same { Ok(()) } else { Err(format!("{other} adds another {key} already")) };
        }
        self.added.insert(key, from.to_owned());
        // (in every part, as the game has its own: the last one's is what counts)
        let next = self.next_number();
        for (i, part) in self.parts.iter_mut().enumerate() {
            // (one there already, another mod's or the game's by now: this one takes its place)
            let there = part.records.iter().position(|r| r.key == key);
            let number = match there {
                Some(at) => part.records[at].number(own),
                None if i == 0 => u32::try_from(part.records.len()).ok(),
                None => next,
            };
            let mut record = Record { key, name: name.clone(), bytes: bytes.clone() };
            record.bytes[own..own + 4].copy_from_slice(&number.ok_or("the table is full")?.to_le_bytes());
            match there {
                Some(at) => part.records[at] = record,
                None => part.records.push(record),
            }
        }
        Ok(())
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

    /// A record that has something in `field`.
    fn like(&self, field: &Field) -> Option<(Vec<Part>, Vec<u8>)> {
        if let Some(seen) = self.seen.borrow().get(field) {
            return seen.clone();
        }
        let mut records = self.parts.iter().flat_map(|part| part.records.iter().take(LOOKED_AT));
        let found = records.find_map(|record| {
            let parts = self.read(&record.bytes).ok()?;
            let part = with(&parts, field, &record.bytes)?;
            Some((part.inside().to_vec(), record.bytes.clone()))
        });
        self.seen.borrow_mut().insert(field.clone(), found.clone());
        found
    }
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
        Table { count: 2, key: 4, records: records.collect() }.write().unwrap()
    }

    #[test]
    fn a_table_is_changed_and_grows() {
        let [header, body] = table();
        let table = Table::read(&header, &body).unwrap();
        assert_eq!(table.write().unwrap(), [header.clone(), body.clone()]);
        assert!(Table::read(&header, &body[..body.len() - 1]).is_none());
        assert_eq!(table.samples().count(), 3);

        let mut reader = read;
        // (a DLC with a copy of its own of `Full`, and a record more)
        let mut dlc = Table::read(&header, &body).unwrap();
        dlc.records.remove(0);
        dlc.records.push(Record { key: 3, name: "Dlc".into(), bytes: dlc.records[0].bytes.clone() });
        dlc.records[1].bytes[..8].copy_from_slice(&[3, 0, 0, 0, 2, 0, 0, 0]);
        let mut editor = Editor::new(vec![table, dlc], &mut reader);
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
        assert_eq!(names, ["Empty", "Full", "Mine", "Dlc"]);
        assert_eq!(after.records[0].bytes[8], 0);
        assert!(after.records[0].bytes[17..].starts_with(&[1, 1, 0, 0, 0, 4, 0, 0, 0]));
        assert!(after.records[1].bytes[31..].starts_with(&[1, 3, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0]));
        assert_eq!(after.records[2].bytes[..8], [0x70, 0x11, 1, 0, 2, 0, 0, 0]);
    }
}
