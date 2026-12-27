//! Byte patches for the data tables, by where they are.
//!
//! The tables' bodies were laid out otherwise once, and mods still name places as they were in that layout, also those
//! made for the game as it is now:
//!
//! ```text
//! once     u32 bytes, the record's name, its key, the rest
//! now      its key, u32 its number in the header, the rest
//! ```
//!
//! A DLC has copies of its own of many of the game's records, and those are what the game uses: a patch of one of the
//! game's records is made in the copy too, where that is the same up to and with the bytes it is for.

use std::collections::HashMap;

use stroma_game_api::Result;

use super::info::Table;
use super::{name_of_path, of_dlc, open, Game, Opened};
use crate::partial::{Hunk, Patches};

/// A record, and where it starts.
struct Row<'a> {
    key: u64,
    once: usize,
    now: usize,
    /// What came before the rest, and how long what does now is.
    lead: Vec<u8>,
    skip: usize,
    bytes: &'a [u8],
}

fn rows(table: &Table) -> Vec<Row<'_>> {
    let (mut once, mut now, width) = (0, 0, table.width());
    let each = table.each().map(|(key, name, bytes)| {
        let len = u32::try_from(name.len()).unwrap_or(u32::MAX).to_le_bytes();
        let lead = [&len[..], name, &key.to_le_bytes()[..width]].concat();
        let (start, skip) = (once, width + 4);
        once += lead.len() + bytes.len().saturating_sub(skip);
        let row = Row { key, once: start, now, lead, skip, bytes };
        now += bytes.len();
        row
    });
    each.collect()
}

/// A patch in a record as it is now: which, where in it, and what is left of it there.
type Found = (usize, usize, Hunk);

/// Where `hunk` is; `once`: in the older layout. (What it has of a record's name and key there has to stay.)
fn within(rows: &[Row], hunk: &Hunk, once: bool) -> Option<Found> {
    let at = usize::try_from(hunk.offset).ok()?;
    let start = |row: &Row| if once { row.once } else { row.now };
    let which = rows.partition_point(|row| start(row) <= at).checked_sub(1)?;
    let (row, mut hunk) = (&rows[which], hunk.clone());
    let mut within = at - start(row);
    if once {
        if let Some(lead) = row.lead.get(within..).filter(|lead| !lead.is_empty()) {
            hunk.original = hunk.original.strip_prefix(lead)?.to_vec();
            hunk.patched = hunk.patched.strip_prefix(lead)?.to_vec();
            within = row.lead.len();
        }
        within = within - row.lead.len() + row.skip;
    }
    let bytes = row.bytes.get(within..)?;
    let fits = bytes.starts_with(&hunk.original) || bytes.starts_with(&hunk.patched);
    (fits && hunk.original.len() == hunk.patched.len()).then_some((which, within, hunk))
}

/// The tables opened so far, by name; None: one that isn't as Stroma knows it.
#[derive(Default)]
pub struct Seen(HashMap<String, Option<Opened>>);

/// The patches for the packed file `path` where they belong, by file, when that is elsewhere or more than they say.
/// `game`: as it is without mods.
///
/// # Errors
/// The game's files can't be read.
pub fn placed(path: &str, patches: &Patches, game: &Game, seen: &mut Seen) -> Result<Vec<(String, Patches)>> {
    let Some((table, "staticinfobody")) = name_of_path(path).rsplit_once('.') else { return Ok(Vec::new()) };
    let table = of_dlc(table).0;
    if !seen.0.contains_key(table) {
        seen.0.insert(table.to_owned(), open(table, game)?.ok());
    }
    let Some(Some(opened)) = seen.0.get(table) else { return Ok(Vec::new()) };
    let Some(part) = opened.pairs.iter().position(|[_, body]| body.eq_ignore_ascii_case(path)) else {
        return Ok(Vec::new());
    };
    Ok(in_parts(&opened.parts, part, patches).into_iter().map(|(at, of)| (opened.pairs[at][1].clone(), of)).collect())
}

/// [`placed`] for the table in `parts` (the game's own, then the DLCs'), of which `part` is what is patched.
fn in_parts(parts: &[Table], part: usize, patches: &Patches) -> Vec<(usize, Patches)> {
    let own = rows(&parts[part]);
    let fit = |once| patches.hunks.iter().filter_map(|hunk| within(&own, hunk, once)).collect::<Vec<Found>>();
    let (now, once) = (fit(false), fit(true));
    // (the bytes a patch leaves, zeros mostly, are in many places)
    let sure = |found: &[Found]| {
        let is = |(row, at, hunk): &&Found| own[*row].bytes[*at..].starts_with(&hunk.original);
        found.iter().filter(is).count()
    };
    let is_once = sure(&once) > sure(&now);
    let found = if is_once { once } else { now };
    if sure(&found) * 2 <= patches.hunks.len() {
        return Vec::new(); // (made for another version of the game)
    }
    let of = |hunks: Vec<Hunk>| Patches { hunks, fixed: true, ..patches.clone() };
    let moved = |hunk: &Hunk, row: &Row, at: usize| {
        let offset = i64::try_from(row.now + at).ok()?;
        Some(Hunk { offset, ..hunk.clone() })
    };
    let mut made = Vec::new();
    if is_once {
        let hunks = found.iter().filter_map(|(row, at, hunk)| moved(hunk, &own[*row], *at)).collect();
        made.push((part, of(hunks)));
    }
    for (dlc, copies) in parts.iter().enumerate().skip(1).filter(|_| part == 0) {
        let copies = rows(copies);
        let by_key: HashMap<u64, &Row> = copies.iter().map(|row| (row.key, row)).collect();
        let mut hunks: Vec<Hunk> = Vec::new();
        for (row, at, hunk) in &found {
            let Some(copy) = by_key.get(&own[*row].key) else { continue };
            // (after a text of another length, say, the same place is another field's)
            let (own, end) = (&own[*row], at + hunk.original.len());
            let same =
                |from: usize| copy.bytes.get(from..end).is_some_and(|bytes| own.bytes.get(from..end) == Some(bytes));
            if same(own.skip) || same(*at) && copy.bytes.len() == own.bytes.len() {
                hunks.extend(moved(hunk, copy, *at));
            }
        }
        if !hunks.is_empty() {
            hunks.sort_by_key(|hunk| hunk.offset);
            let all = hunks.len();
            made.push((dlc, Patches { all, outdated: 0, others: 0, ..of(hunks) }));
        }
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table with these records: key, name, what comes after the number.
    fn table(records: &[(u32, &str, &[u8])]) -> Table {
        let size = |n: usize| u32::try_from(n).unwrap().to_le_bytes();
        let (mut header, mut body) = (vec![u8::try_from(records.len()).unwrap(), 0], Vec::new());
        for (number, (key, name, rest)) in records.iter().enumerate() {
            let bytes = [&key.to_le_bytes()[..], &size(number), rest].concat();
            let of_it =
                [&key.to_le_bytes()[..], &size(name.len()), name.as_bytes(), &size(body.len()), &size(bytes.len())];
            header.extend(of_it.concat());
            body.extend(bytes);
        }
        Table::read(&header, &body).unwrap()
    }

    fn patches(hunks: &[(i64, &[u8], &[u8])]) -> Patches {
        let hunk = |(offset, original, patched): &(i64, &[u8], &[u8])| Hunk {
            offset: *offset,
            original: original.to_vec(),
            patched: patched.to_vec(),
            label: None,
        };
        Patches { hunks: hunks.iter().map(hunk).collect(), all: hunks.len(), file: "a".into(), ..Patches::default() }
    }

    fn found(parts: &[Table], part: usize, of: &[(i64, &[u8], &[u8])]) -> Vec<(usize, Vec<i64>, usize)> {
        let offsets = |of: &Patches| of.hunks.iter().map(|hunk| hunk.offset).collect();
        in_parts(parts, part, &patches(of)).iter().map(|(at, of)| (*at, offsets(of), of.all)).collect()
    }

    #[test]
    fn patches_go_where_the_older_layout_had_them() {
        // once: 4 + 3 + 4 before the first's rest, which is at 11; 4 + 5 + 4 before the second's, at 14 + 13
        let own = || table(&[(7, "One", &[1, 2, 3]), (9, "Other", &[4, 5, 6, 7])]);
        let parts = [own(), table(&[(9, "Other", &[4, 5, 6, 7]), (11, "New", &[1, 2, 3])])];
        let once: &[(i64, &[u8], &[u8])] = &[(12, &[2], &[0]), (28, &[5, 6], &[0, 0])];
        assert_eq!(found(&parts, 0, once), [(0, vec![9, 20], 2), (1, vec![9], 1)], "in the DLC's copy too");
        assert_eq!(found(&parts[..1], 0, &[(9, &[2], &[0]), (20, &[5, 6], &[0, 0])]), [], "right as they are");
        let some: &[(i64, &[u8], &[u8])] = &[once[0], once[1], (12, &[9], &[0])];
        assert_eq!(found(&parts[..1], 0, some), [(0, vec![9, 20], 3)], "what doesn't fit is told");
        assert_eq!(found(&parts, 0, &[once[0], (13, &[9], &[0])]), [], "most have to fit");
        assert_eq!(found(&parts, 0, &[(4, b"One", b"Two")]), [], "a name isn't in the body any more");
        // (all of a record: its name and key stay, or it isn't for this)
        let whole = [&[5, 0, 0, 0][..], b"Other", &[9, 0, 0, 0, 4]].concat();
        let (with, renamed) = ([&whole[..13], &[8]].concat(), [&[5, 0, 0, 0][..], b"Older", &[9, 0, 0, 0, 4]].concat());
        assert_eq!(found(&parts, 0, &[(14, &whole, &with)]), [(0, vec![19], 1), (1, vec![8], 1)]);
        assert_eq!(found(&parts, 0, &[(14, &whole, &renamed)]), []);
        assert_eq!(found(&parts, 1, &[(14, &[5], &[0])]), [(1, vec![9], 1)], "a DLC's own patch is for it alone");
        // (a copy of another length has another field there, but for what is alike from its start)
        let other = |rest: &[u8]| [own(), table(&[(9, "Other", rest)])];
        assert_eq!(found(&other(&[4, 5, 6, 7, 8]), 0, &[(28, &[5], &[0])]), [(0, vec![20], 1), (1, vec![9], 1)]);
        assert_eq!(found(&other(&[9, 5, 6, 7, 8]), 0, &[(28, &[5, 6, 7], &[0; 3])]), [(0, vec![20], 1)]);
        assert_eq!(found(&other(&[9, 5, 6, 7]), 0, &[(28, &[5], &[0])]), [(0, vec![20], 1), (1, vec![9], 1)]);
    }
}
