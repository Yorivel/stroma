//! Mods' whole copies of the game's tables and texts: what each changes in the game's own is made there, field by field, so
//! that several mods' copies of one table, and the changes other mods have for it, come together. As DMM does it:
//!
//! - a record only one mod changes, or adds, is as that mod has it;
//! - of one several change, each field is as the last that changes it has it; a list is one field;
//! - a record a copy doesn't have stays the game's;
//! - what a copy of the game's own part changes, it changes in a DLC's copy of the record too;
//! - a copy the game as it is now couldn't read (it was made for an older version) isn't used, and that is said.
//!
//! Two mods that add different records under one key: the first one's stays, the other's is said and left out, with what
//! names it. (DMM leaves out the whole mod.)

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use super::info::{Editor, Reader, Record, Table, AT_ONCE, READERS};
use super::record::{self, Part, Why};
use super::TELLING;

/// A mod's own copy of one of the game's files.
pub struct Copy<'a> {
    /// The mod's place in the load order.
    pub order: usize,
    /// Its place among the mods that have something for the table, the user's rules in it.
    pub rank: usize,
    /// The mods (their `order`s) whose changes to single values are made after it.
    pub after: Vec<usize>,
    /// The mod.
    pub from: &'a str,
    /// Its file.
    pub file: &'a str,
    /// The game's, as the packs name it.
    pub path: String,
    /// What is in it.
    pub bytes: Vec<u8>,
}

/// A mod's copy of one part of a data table.
pub struct Whole<'c> {
    /// The file to name.
    pub by: &'c Copy<'c>,
    /// Which part: the game's own, then the DLCs'.
    pub part: usize,
    /// None: it isn't laid out as the game's.
    pub table: Option<Table>,
}

/// The parts of a data table that `copies` (in the order they are made in) have, their headers and bodies together. `pairs`:
/// the paths of each part's two files; `game`: the parts as the game has them. (Who brings only one of the two leaves the
/// other as it is.)
pub fn wholes<'c>(copies: &[&'c Copy<'c>], pairs: &[[String; 2]], game: &[Table]) -> Vec<Whole<'c>> {
    let mut found: Vec<(&Copy, usize, [Option<&Copy>; 2])> = Vec::new();
    for &copy in copies {
        let is = |path: &String| path.eq_ignore_ascii_case(&copy.path);
        let Some((part, which)) =
            pairs.iter().enumerate().find_map(|(part, pair)| Some((part, pair.iter().position(is)?)))
        else {
            continue;
        };
        if let Some((by, _, files)) = found.iter_mut().find(|f| f.0.order == copy.order && f.1 == part) {
            files[which] = Some(copy);
            if which == 1 {
                *by = copy; // (the body is the file with the records: the one to name)
            }
        } else {
            let mut files = [None; 2];
            files[which] = Some(copy);
            found.push((copy, part, files));
        }
    }
    let each = found.into_iter().map(|(by, part, [header, body])| {
        let table = match (header, body) {
            (Some(header), Some(body)) => Table::read(&header.bytes, &body.bytes),
            (header, body) => game[part].write().and_then(|[own_header, own_body]| {
                Table::read(header.map_or(&own_header, |h| &h.bytes), body.map_or(&own_body, |b| &b.bytes))
            }),
        };
        Whole { by, part, table: table.filter(|table| table.like(&game[part])) }
    });
    each.collect()
}

/// What came of the records of a mod's copy that aren't as the game's.
#[derive(Debug, Default)]
pub struct Laid {
    /// How many it changes or adds.
    pub all: usize,
    /// Those that can't be made: the key of a new one, and why.
    pub failed: Vec<(Option<u64>, Why)>,
}

/// A field a copy has otherwise than the game.
struct Differs {
    /// The way to it: which part, which part of that ...
    steps: Vec<usize>,
    /// The same, by name.
    names: Vec<String>,
    was: Range<usize>,
    new: Range<usize>,
}

/// Whether both have the same fields, one after the other.
fn same_fields(one: &[Part], other: &[Part]) -> bool {
    one.len() == other.len() && one.iter().zip(other).all(|(a, b)| a.field == b.field)
}

/// The fields in `part`, when it is a group of them (and there, if it may be missing).
fn inner<'p>(part: &'p Part, record: &[u8]) -> Option<&'p [Part]> {
    let named = |parts: &&[Part]| !parts.is_empty() && parts.iter().all(|part| part.field.is_some());
    Some(&part.parts[..]).filter(named).or_else(|| record::optional(part.inside(), record).filter(named))
}

/// The fields of both, when they are the same groups.
fn both<'p>(one: (&'p Part, &[u8]), other: (&'p Part, &[u8])) -> Option<[&'p [Part]; 2]> {
    let (one, other) = (inner(one.0, one.1)?, inner(other.0, other.1)?);
    same_fields(one, other).then_some([one, other])
}

/// The fields that differ between two records of the same fields, from byte `from` on.
fn differing(was: (&[Part], &[u8]), new: (&[Part], &[u8]), from: usize) -> Vec<Differs> {
    fn walk(
        (was, was_bytes): (&[Part], &[u8]),
        (new, new_bytes): (&[Part], &[u8]),
        from: usize,
        at: &mut (Vec<usize>, Vec<String>),
        out: &mut Vec<Differs>,
    ) {
        for (i, (w, n)) in was.iter().zip(new).enumerate() {
            if w.end <= from || was_bytes[w.start..w.end] == new_bytes[n.start..n.end] {
                continue;
            }
            at.0.push(i);
            at.1.push(record::shown(w.field.as_ref()).to_owned());
            if let Some([was, new]) = both((w, was_bytes), (n, new_bytes)) {
                walk((was, was_bytes), (new, new_bytes), from, at, out);
            } else {
                let (steps, names) = at.clone();
                out.push(Differs { steps, names, was: w.start..w.end, new: n.start..n.end });
            }
            at.0.pop();
            at.1.pop();
        }
    }
    let mut out = Vec::new();
    walk(was, new, from, &mut Default::default(), &mut out);
    out
}

/// Where the field at `steps` is in `there` and in `new`; where they part on the way (another mod took a group out), what they
/// part in.
fn place(
    (mut there, there_bytes): (&[Part], &[u8]),
    (mut new, new_bytes): (&[Part], &[u8]),
    steps: &[usize],
) -> [Range<usize>; 2] {
    let mut found = [0..0, 0..0];
    for &step in steps {
        let (a, b) = (&there[step], &new[step]);
        found = [a.start..a.end, b.start..b.end];
        let Some([a, b]) = both((a, there_bytes), (b, new_bytes)) else { break };
        (there, new) = (a, b);
    }
    found
}

/// The first of `missing` that is a value in `parts`.
fn named_in(parts: &[Part], record: &[u8], missing: &[u64]) -> Option<u64> {
    parts.iter().find_map(|part| {
        if !part.parts.is_empty() {
            return named_in(&part.parts, record, missing);
        }
        let bytes = record.get(part.start..part.end).filter(|b| b.len() == 4 || b.len() == 8)?;
        let number = bytes.iter().rev().fold(0, |all, byte| all << 8 | u64::from(*byte));
        missing.contains(&number).then_some(number)
    })
}

/// Why something that names the record `key` isn't made.
pub fn needs(key: u64) -> Why {
    format!("it needs {key}, which can't be added")
}

/// Reads `records` on several threads.
fn read_all(records: &[&Record], reader: &Reader) -> Vec<Result<Vec<Part>, Why>> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(READERS);
    let read = |some: &[&Record]| -> Vec<_> {
        some.iter().map(|record| reader(&record.bytes).map(|nodes| record::parts(&nodes))).collect()
    };
    std::thread::scope(|scope| {
        let some = records.chunks(records.len().div_ceil(threads).max(1));
        let each: Vec<_> = some.map(|some| scope.spawn(move || read(some))).collect();
        let done = each.into_iter().map(|t| t.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)));
        done.flatten().collect()
    })
}

fn name_of(record: &Record) -> String {
    let name = String::from_utf8_lossy(&record.name);
    if name.is_empty() {
        record.key.to_string()
    } else {
        name.into_owned()
    }
}

fn record_in(table: &Table, key: u64) -> Option<&Record> {
    table.keys.get(&key).map(|at| &table.records[*at])
}

/// The records of a mod's `copy` of the game's part number `part` that aren't as in `game`, each with the game's. (Their
/// numbers in the table don't count.)
fn changed<'t>(game: &'t [Table], part: usize, copy: &'t Table) -> Vec<(&'t Record, Option<&'t Record>)> {
    let rest = copy.width() + 4;
    let first = |(at, record): &(usize, &Record)| copy.keys.get(&record.key) == Some(at);
    let each = copy.records.iter().enumerate().filter(first).map(|(_, new)| {
        let was = record_in(&game[part], new.key);
        (new, was.or_else(|| game.iter().rev().find_map(|table| record_in(table, new.key))))
    });
    each.filter(|(new, was)| was.is_none_or(|was| was.name != new.name || was.bytes[rest..] != new.bytes[rest..]))
        .collect()
}

/// Whether the game as it is now can't read most of what a copy has: it was made for another version.
fn is_older(copy: &Table, changed: &[(&Record, Option<&Record>)], reader: &Reader) -> bool {
    let some = changed.iter().step_by((changed.len() / 5).max(1)).map(|(new, _)| &new.bytes[..]);
    let read: Vec<bool> = copy.samples().chain(some).map(|record| reader(record).is_ok()).collect();
    read.iter().filter(|read| !**read).count() * 2 > read.len()
}

impl Editor<'_> {
    /// Makes what the mod `from` has otherwise in its `copy` of the part number `part`. `game`: the parts as the game has
    /// them; `missing`: the keys of the records the mod couldn't add. None: the copy is for another version of the game.
    pub fn lay(&mut self, from: &str, game: &[Table], part: usize, copy: &Table, missing: &[u64]) -> Option<Laid> {
        let changed = changed(game, part, copy);
        if is_older(copy, &changed, self.reader) {
            return None;
        }
        let mut laid = Laid { all: changed.len(), failed: Vec::new() };
        let mut missing = missing.to_vec();
        // (new records first: what the others name is known by then)
        let (new, there): (Vec<_>, Vec<_>) = changed.into_iter().partition(|(_, was)| was.is_none());
        for some in new.chunks(AT_ONCE).chain(there.chunks(AT_ONCE)) {
            let records: Vec<&Record> = some.iter().map(|(new, _)| *new).collect();
            for ((new, was), read) in some.iter().zip(read_all(&records, self.reader)) {
                let made = read.map_err(|why| format!("this version of the game couldn't read it so ({why})"));
                let made = made.and_then(|parts| {
                    if let Some(was) = was {
                        return self.put_over((game, part), was, (new, &parts), &missing);
                    }
                    let own = copy.width() + 4;
                    let after: Vec<Part> = parts.into_iter().filter(|part| part.end > own).collect();
                    if let Some(key) = named_in(&after, &new.bytes, &missing) {
                        return Err(needs(key));
                    }
                    self.only = (part > 0).then_some(part);
                    self.put_new(from, new.key, &new.name, &new.bytes)
                });
                if let Err(why) = made {
                    let key = was.is_none().then_some(new.key);
                    missing.extend(key.filter(|key| *key >= TELLING));
                    laid.failed.push((key, format!("{}: {why}", name_of(new))));
                }
            }
        }
        self.only = None;
        Some(laid)
    }

    /// Makes what `new` has otherwise than the game's `was` in the records of that key. What names something `missing` is left
    /// out, the rest made.
    fn put_over(
        &mut self,
        (game, part): (&[Table], usize),
        was: &Record,
        (new, parts): (&Record, &[Part]),
        missing: &[u64],
    ) -> Result<(), Why> {
        let rest = game[part].width() + 4;
        let is_there = |at: &usize| self.parts[*at].keys.contains_key(&new.key);
        let every: Vec<usize> = if part == 0 { (0..self.parts.len()).filter(is_there).collect() } else { vec![part] };
        // (a DLC's part gets a record of its own over the game's: made from that)
        let is_added = part > 0 && !is_there(&part);
        let (mut left, mut made) = (None, Vec::new());
        for at_part in every {
            let from_part = if is_added { (0..self.parts.len()).rev().find(is_there) } else { Some(at_part) };
            let Some(from_part) = from_part else { continue };
            let at = self.parts[from_part].keys[&new.key];
            let now = &self.parts[from_part].records[at];
            let whole = || [&now.bytes[..rest], &new.bytes[rest..]].concat();
            let bytes = if missing.is_empty() && now.bytes[rest..] == was.bytes[rest..] {
                Ok(whole())
            } else {
                match (self.read(&was.bytes), self.read(&now.bytes)) {
                    (Ok(own), Ok(there)) if same_fields(&own, parts) && same_fields(&there, parts) => {
                        let differs = differing((&own, &was.bytes), (parts, &new.bytes), rest);
                        self.spliced_in((now, &there), was, (new, parts), &differs, missing, &mut left)
                    }
                    // (another kind of the same thing: nothing of the one fits in the other)
                    _ => match named_in(parts, &new.bytes, missing).filter(|key| *key != new.key) {
                        Some(key) => Err(needs(key)),
                        None => Ok(whole()),
                    },
                }
            };
            match bytes {
                Ok(bytes) => made.push((from_part, at, bytes)),
                Err(why) if at_part == part => return Err(why),
                // (a DLC's record can be another kind)
                Err(_) => {}
            }
        }
        if is_added {
            for (from_part, at, bytes) in made {
                let now = &self.parts[from_part].records[at].name;
                let name = if new.name == was.name { now.clone() } else { new.name.clone() };
                self.only = Some(part);
                self.put(new.key, &name, &bytes)?;
            }
            return left.map_or(Ok(()), |key| Err(needs(key)));
        }
        // (a shop's rows can be of one mod and what counts them of another)
        let samples = self.parts[part].samples().next();
        if samples.is_some_and(|other| self.has_rows(other)) && made.iter().any(|(.., bytes)| self.has_rows(bytes)) {
            made.iter().try_for_each(|(.., bytes)| self.numbered(bytes).map(|_| ()))?;
            self.shops.extend(made.iter().map(|(at_part, at, _)| (*at_part, *at)));
        }
        for (at_part, at, bytes) in made {
            self.parts[at_part].records[at].bytes = bytes;
        }
        if new.name != was.name {
            let name = std::str::from_utf8(&new.name).map_err(|_| "its name isn't a text")?;
            self.only = (part > 0).then_some(part);
            self.rename("", Some(new.key), name)?;
        }
        left.map_or(Ok(()), |key| Err(needs(key)))
    }

    /// `now` with the fields of `new` that `differs` names. One that names something `missing` stays, and is told in `left`.
    fn spliced_in(
        &self,
        (now, there): (&Record, &[Part]),
        was: &Record,
        (new, parts): (&Record, &[Part]),
        differs: &[Differs],
        missing: &[u64],
        left: &mut Option<u64>,
    ) -> Result<Vec<u8>, Why> {
        let mut places: Vec<[Range<usize>; 2]> = Vec::new();
        for field in differs {
            // (a number the game's own has there is no record of the mod's)
            let new_there = |key: &u64| {
                let key = key.to_le_bytes();
                !was.bytes[field.was.clone()].windows(4).any(|four| four == &key[..4])
            };
            let its: Vec<u64> = missing.iter().copied().filter(new_there).collect();
            if let Some(key) = value_in(parts, &new.bytes, &field.new, &its) {
                left.get_or_insert(key);
                continue;
            }
            let found = place((there, &now.bytes), (parts, &new.bytes), &field.steps);
            if !places.contains(&found) {
                places.push(found);
            }
        }
        places.sort_unstable_by_key(|[at, _]| std::cmp::Reverse((at.start, at.end)));
        let mut bytes = now.bytes.clone();
        for [at, from] in places {
            bytes.splice(at, new.bytes[from].iter().copied());
        }
        self.read(&bytes).map_err(|why| format!("with other mods' changes the game couldn't read it ({why})"))?;
        Ok(bytes)
    }
}

/// The first of `missing` that is a value of the record in `range`.
fn value_in(parts: &[Part], record: &[u8], range: &Range<usize>, missing: &[u64]) -> Option<u64> {
    if missing.is_empty() {
        return None;
    }
    let within = |part: &&Part| part.start < range.end && range.start < part.end;
    parts.iter().filter(within).find_map(|part| {
        if range.start <= part.start && part.end <= range.end {
            named_in(std::slice::from_ref(part), record, missing)
        } else {
            value_in(&part.parts, record, range, missing)
        }
    })
}

/// What a mod has otherwise in one record.
pub struct Said {
    /// In which of the mods' files, as they are counted.
    pub at: usize,
    /// The record's name.
    pub name: String,
    /// Whether the game has none of that key.
    pub new: bool,
    /// The fields by name, the way to each, and what it is; the whole record where that can't be told by field: no way.
    pub fields: Vec<(Vec<String>, Vec<u8>)>,
}

/// What a mod's `copy` of the part number `part`, the file `at`, says, by the records' keys (into `said`, where those there stay).
pub(super) fn said(
    game: &[Table],
    (at, part): (usize, usize),
    copy: &Table,
    reader: &Reader,
    said: &mut HashMap<u64, Said>,
) {
    let changed = changed(game, part, copy);
    if is_older(copy, &changed, reader) {
        return;
    }
    let rest = copy.width() + 4;
    for some in changed.chunks(AT_ONCE) {
        let news: Vec<&Record> = some.iter().map(|(new, _)| *new).collect();
        let olds: Vec<&Record> = some.iter().filter_map(|(_, was)| *was).collect();
        let mut olds = read_all(&olds, reader).into_iter();
        for ((new, was), read) in some.iter().zip(read_all(&news, reader)) {
            let own = was.and_then(|was| Some((was, olds.next()?.ok()?)));
            let Ok(parts) = read else { continue };
            let whole = || vec![(Vec::new(), new.bytes[rest..].to_vec())];
            let fields = match &own {
                Some((was, own)) if same_fields(own, &parts) => {
                    let differs = differing((own, &was.bytes), (&parts, &new.bytes), rest);
                    let mut fields: Vec<_> =
                        differs.into_iter().map(|d| (d.names, new.bytes[d.new].to_vec())).collect();
                    if was.name != new.name {
                        fields.push((vec!["name".to_owned()], new.name.clone()));
                    }
                    fields
                }
                _ => whole(),
            };
            said.entry(new.key).or_insert(Said { at, name: name_of(new), new: was.is_none(), fields });
        }
    }
}

/// Two mods that have a place of a table otherwise, and each says something else.
pub struct Contrary {
    /// Whose isn't in the game: which of the mods' files ([`Said::at`]).
    pub loser: usize,
    /// Whose is.
    pub winner: usize,
    /// The record and its field.
    pub at: String,
    /// What the game gets.
    pub gets: String,
    /// What the loser says.
    pub instead: String,
    /// Whether the first mod's counts, not the last's.
    pub first: bool,
}

/// A value for the user, when it is a number that can be told from its bytes alone.
pub fn number(bytes: &[u8]) -> Option<String> {
    let number = bytes.iter().rev().fold(0_u64, |all, byte| all << 8 | u64::from(*byte));
    // (a higher one can as well be a decimal)
    (matches!(bytes.len(), 1 | 2 | 4 | 8) && number < 1 << 24).then(|| number.to_string())
}

/// Where the mods contradict each other. `mods`: what each says, in the order of who counts, the last most; `compared`: which
/// two of them; `adds`: whether what the later mod says of the record's field only adds to what is there; `show`: a value for
/// the user, when it can be shown.
pub(super) fn contrary(
    mods: &[HashMap<u64, Said>],
    compared: impl Fn(usize, usize) -> bool,
    adds: impl Fn(usize, (u64, &str), &str) -> bool,
    show: impl Fn(&[u8]) -> Option<String>,
) -> Vec<Contrary> {
    let mut found = Vec::new();
    for (loser, says) in mods.iter().enumerate() {
        let mut keys: Vec<_> = says.iter().collect();
        keys.sort_unstable_by_key(|(key, _)| **key);
        for (key, own) in keys {
            if own.new {
                // (the first to add it does)
                let other = |at: &usize| mods[*at].get(key).filter(|other| other.new && other.fields != own.fields);
                let first = (0..loser).filter(|&at| compared(at, loser)).find(|at| other(at).is_some());
                found.extend(first.map(|winner| Contrary {
                    loser: own.at,
                    winner: mods[winner][key].at,
                    at: format!("new record {key} ({})", own.name),
                    gets: format!("the winner's {}", mods[winner][key].name),
                    instead: "left out".into(),
                    first: true,
                }));
                continue;
            }
            let mut told = HashSet::new();
            for (names, value) in &own.fields {
                let meets = |at: usize| {
                    let other = mods[at].get(key)?;
                    let of = |other: &&(Vec<String>, Vec<u8>)| other.0.iter().zip(names).all(|(a, b)| a == b);
                    let field = names.first().map_or("", String::as_str);
                    other.fields.iter().find(of).filter(|_| !adds(at, (*key, &own.name), field))
                };
                let mut later = (loser + 1..mods.len()).rev().filter(|&at| compared(loser, at));
                let Some((winner, (its, gets))) = later.find_map(|at| Some((at, meets(at)?))) else { continue };
                if its == names && gets == value || !told.insert(names) {
                    continue;
                }
                let place =
                    if names.is_empty() { own.name.clone() } else { format!("{}: {}", own.name, names.join(".")) };
                let numbers = show(gets).zip(show(value)).filter(|_| its == names);
                let (gets, instead) = numbers.unwrap_or_else(|| ("the winner's".into(), "the loser's".into()));
                let (loser, winner) = (own.at, mods[winner][key].at);
                found.push(Contrary { loser, winner, at: place, gets, instead, first: false });
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::info::tests::table;
    use crate::tables::record::tests::read;

    // (where the fields of `Full` are: whether it is on, its memo's letters, the only number in its use list, its size)
    const ON: usize = 8;
    const MEMO: usize = 13;
    const USE: usize = 36;
    const SIZE: usize = 40;

    fn game() -> Table {
        let [header, body] = table();
        Table::read(&header, &body).unwrap()
    }

    /// The game's table with these bytes of `Full` changed.
    fn with(changes: &[(usize, u8)]) -> Table {
        let mut copy = game();
        for &(at, byte) in changes {
            copy.records[1].bytes[at] = byte;
        }
        copy
    }

    /// A record more, a copy of `Empty` with the size `mark`.
    fn plus(mut copy: Table, key: u8, name: &str, mark: u8) -> Table {
        let mut bytes = copy.records[0].bytes.clone();
        (bytes[0], bytes[4], bytes[18]) = (key, 2, mark);
        copy.records.push(Record { key: key.into(), name: name.into(), bytes });
        Table::of(2, 4, copy.records)
    }

    /// The table the `copies` make of the game's, and what couldn't be made.
    fn made(copies: &[(&str, Table)], parts: Vec<Table>, missing: &[u64]) -> (Vec<Table>, Vec<String>) {
        let own = parts.clone();
        let mut editor = Editor::new(parts, &read);
        let mut wrong = Vec::new();
        for (from, copy) in copies {
            match editor.lay(from, &own, 0, copy, missing) {
                Some(laid) => wrong.extend(laid.failed.into_iter().map(|(_, why)| format!("{from}: {why}"))),
                None => wrong.push(format!("{from}: older")),
            }
        }
        (editor.done().unwrap(), wrong)
    }

    fn full(table: &Table) -> [u8; 4] {
        [ON, MEMO, USE, SIZE].map(|at| table.records[1].bytes[at])
    }

    #[test]
    fn each_field_is_the_last_mods_that_changes_it() {
        assert_eq!(full(&game()), [0, b'h', 3, 0], "(the places)");
        let one = || with(&[(ON, 1), (USE, 7)]);
        let two = || with(&[(MEMO, b'H'), (USE, 9), (SIZE, 5)]);
        let (after, wrong) = made(&[("One", one()), ("Two", two())], vec![game()], &[]);
        assert_eq!((full(&after[0]), wrong.len()), ([1, b'H', 9, 5], 0));
        let (after, _) = made(&[("Two", two()), ("One", one())], vec![game()], &[]);
        assert_eq!(full(&after[0]), [1, b'H', 7, 5]);

        // (a record a copy doesn't have, a list of another length, and a DLC's copy that is changed already)
        let mut short = game();
        short.records.remove(0);
        short.records[0].bytes.splice(USE - 4..USE + 4, [2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0]);
        let short = Table::of(2, 4, short.records);
        let (after, wrong) = made(&[("One", one()), ("Three", short)], vec![game(), with(&[(SIZE, 8)])], &[]);
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(after[0].records.len(), 2, "it stays");
        assert_eq!(after[0].records[1].bytes[USE - 4..][..12], [2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0]);
        let dlc = &after[1].records[1].bytes;
        assert_eq!([dlc[ON], dlc[USE - 4], dlc[SIZE + 4]], [1, 2, 8], "the same changes, its own size");
    }

    #[test]
    fn new_records_under_one_key_and_what_names_them() {
        let one = plus(game(), 9, "Mine", 1);
        let (after, wrong) = made(&[("One", one.clone()), ("Two", one.clone())], vec![game()], &[]);
        assert_eq!((after[0].records.len(), wrong.len()), (3, 0), "both the same");
        let two = plus(with(&[(ON, 1)]), 9, "Other", 2);
        let (after, wrong) = made(&[("One", one), ("Two", two)], vec![game()], &[]);
        assert_eq!(wrong, ["Two: Other: One adds another 9 already"]);
        assert_eq!((&after[0].records[2].name[..], full(&after[0])[0]), (&b"Mine"[..], 1), "the rest is made");

        let names = with(&[(ON, 1), (USE, 77)]);
        let (after, wrong) = made(&[("One", names)], vec![game()], &[77]);
        assert_eq!(wrong, ["One: Full: it needs 77, which can't be added"]);
        assert_eq!(full(&after[0]), [1, b'h', 3, 0], "only what names it stays the game's");
    }

    #[test]
    fn a_low_key_that_cant_be_added_is_also_an_amount() {
        let one = plus(game(), 9, "Mine", 1);
        let two = plus(with(&[(USE, 9)]), 9, "Other", 2);
        let (after, wrong) = made(&[("One", one), ("Two", two)], vec![game()], &[]);
        assert_eq!((full(&after[0])[2], wrong.len()), (9, 1), "{wrong:?}");
    }

    #[test]
    fn a_dlcs_copy_can_bring_a_record_over_the_games() {
        // (the DLC's part has only `Empty`; the mod's copy of it has `Full` too)
        let mut dlc = game();
        dlc.records.truncate(1);
        let own = vec![game(), Table::of(2, 4, dlc.records)];
        let mut editor = Editor::new(own.clone(), &read);
        assert_eq!(editor.lay("One", &own, 0, &with(&[(SIZE, 5)]), &[]).unwrap().failed.len(), 0);
        assert_eq!(editor.lay("Two", &own, 1, &with(&[(ON, 1)]), &[]).unwrap().failed.len(), 0);
        assert_eq!(editor.lay("Three", &own, 1, &with(&[(MEMO, b'H')]), &[]).unwrap().failed.len(), 0);
        let after = editor.done().unwrap();
        assert_eq!((full(&after[0]), after[1].records.len()), ([0, b'h', 3, 5], 2));
        assert_eq!(full(&after[1]), [1, b'H', 3, 5], "with what other mods changed in the game's");
    }

    #[test]
    fn two_dlcs_records_over_the_games_are_no_new_ones_and_keep_its_new_name() {
        let mut dlc = game();
        dlc.records.truncate(1);
        let dlc = Table::of(2, 4, dlc.records);
        let own = vec![game(), dlc.clone(), dlc];
        let mut editor = Editor::new(own.clone(), &read);
        let mut renamed = game();
        renamed.records[1].name = b"New".to_vec();
        for (from, part, copy) in [("One", 0, renamed), ("Two", 1, with(&[(ON, 1)])), ("Three", 2, with(&[(SIZE, 5)]))]
        {
            let laid = editor.lay(from, &own, part, &copy, &[]).unwrap();
            assert!(laid.failed.is_empty(), "{:?}", laid.failed);
        }
        let after = editor.done().unwrap();
        assert_eq!([full(&after[1]), full(&after[2])], [[1, b'h', 3, 0], [1, b'h', 3, 5]]);
        assert!(after.iter().all(|part| part.records[1].name == b"New"), "as the first mod calls it");
    }

    #[test]
    fn a_shop_of_two_mods_is_counted_again() {
        use crate::tables::info::tests::shop;
        // (number, save number, sold, bought, to be bought back, item)
        let shop_of = |bought: u8, rows: &[[u8; 6]]| {
            let count = u8::try_from(rows.len()).unwrap();
            let rows: Vec<u8> = rows.iter().flat_map(|row| [&row[..], &[0; 3]].concat()).collect();
            let bytes = [&[1, 0, 0, 0, 0, 0, 0, 0, bought, 0, count, 0, 0, 0][..], &rows].concat();
            Table::of(2, 4, vec![Record { key: 1, name: b"Shop".to_vec(), bytes }])
        };
        let row = |at: u8, item: u8| [at, at, 0, 1, 0, item];
        let own = vec![shop_of(1, &[row(0, 7)])];
        let mut editor = Editor::new(own.clone(), &shop);
        assert_eq!(editor.lay("One", &own, 0, &shop_of(2, &[row(0, 7), row(1, 8)]), &[]).unwrap().failed.len(), 0);
        assert_eq!(editor.lay("Two", &own, 0, &shop_of(1, &[row(0, 9)]), &[]).unwrap().failed.len(), 0);
        let after = editor.done().unwrap().remove(0);
        assert_eq!(
            after.records[0].bytes,
            shop_of(1, &[row(0, 9)]).records[0].bytes,
            "the last one's goods, and their count"
        );
    }

    #[test]
    fn a_copy_for_another_version_isnt_used() {
        let mut old = game();
        for record in &mut old.records {
            record.bytes.push(0);
        }
        let old = Table::of(2, 4, old.records);
        let (after, wrong) = made(&[("One", with(&[(ON, 1)])), ("Old", old)], vec![game()], &[]);
        assert_eq!((full(&after[0])[0], wrong), (1, vec!["Old: older".to_owned()]));
    }

    #[test]
    fn mods_contradict_each_other_by_the_field() {
        let says = |at: usize, copy: &Table| {
            let mut all = HashMap::new();
            said(&[game()], (at, 0), copy, &read, &mut all);
            all
        };
        let one = says(0, &plus(with(&[(ON, 1), (USE, 7), (MEMO, b'x')]), 9, "Mine", 1));
        let two = says(1, &plus(with(&[(ON, 2), (USE, 7), (SIZE, 5)]), 9, "Other", 2));
        let found = |mods: &[HashMap<u64, Said>], adds: bool| -> Vec<String> {
            let found = contrary(mods, |_, _| true, |_, _, _| adds, number);
            let each = found.into_iter();
            each.map(|c| format!("{}<{} {} {}/{} {}", c.loser, c.winner, c.at, c.gets, c.instead, c.first)).collect()
        };
        let mods = [one, two];
        let new = "1<0 new record 9 (Mine) the winner's Mine/left out true".replace("9 (Mine)", "9 (Other)");
        assert_eq!(found(&mods, false), ["0<1 Full: isOn 2/1 false".to_owned(), new.clone()]);
        assert_eq!(found(&mods, true), [new], "what adds to it takes nothing away");
    }

    #[test]
    fn who_brings_one_of_the_two_files_leaves_the_other() {
        let pairs = [["a.staticinfoheader".to_owned(), "a.staticinfobody".to_owned()]];
        let [header, body] = with(&[(ON, 1)]).write().unwrap();
        let copy = |order, path: &str, bytes: &[u8]| Copy {
            order,
            rank: order,
            after: Vec::new(),
            from: "",
            file: "",
            path: path.to_owned(),
            bytes: bytes.to_vec(),
        };
        let copies = [
            copy(0, "A.staticinfobody", &body),
            copy(1, &pairs[0][0], &header),
            copy(1, &pairs[0][1], &body[..body.len() - 1]),
            copy(2, "b.staticinfobody", &body),
        ];
        let found = wholes(&copies.iter().collect::<Vec<_>>(), &pairs, &[game()]);
        let told: Vec<_> = found.iter().map(|w| (w.by.order, w.table.as_ref().map(|t| full(t)[0]))).collect();
        assert_eq!(told, [(0, Some(1)), (1, None)]);
    }
}
