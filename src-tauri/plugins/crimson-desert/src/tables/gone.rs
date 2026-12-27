//! Conditions the game had by number and dropped after its version of November 2026: it writes them out where they are asked
//! for now. Mods made before still name the numbers, and nothing in today's game says what they meant.
//!
//! The list has only those that real mods name, in Stroma's own words. The condition itself is put together from the player's
//! game: one it has of the same kind, about another entry.

/// What a condition asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asks {
    /// The player knows this (an entry of `knowledgeinfo`): a recipe, a dye color.
    Knows(u32),
    /// The player doesn't know it.
    KnowsNot(u32),
    /// The player has finished this mission (an entry of `missioninfo`).
    Finished(u32),
}
use Asks::{Finished, Knows, KnowsNot};

/// By the number each had.
const GONE: &[(u64, Asks)] = &[
    // (recipes)
    (1_000_584, KnowsNot(1_002_854)),
    (1_000_682, KnowsNot(1_000_799)),
    (1_000_710, KnowsNot(1_002_874)),
    // (a boss)
    (1_000_867, Finished(1_000_108)),
    // (the first dye color of each region)
    (1_008_624, Knows(1_000_297)),
    (1_008_630, Knows(1_000_302)),
    (1_008_636, Knows(1_000_307)),
    (1_008_642, Knows(1_000_332)),
    (1_008_648, Knows(1_000_391)),
    (1_008_654, Knows(1_000_379)),
    (1_008_660, Knows(1_000_454)),
    (1_008_666, Knows(1_000_464)),
    (1_008_672, Knows(1_000_469)),
    (1_008_678, Knows(1_000_459)),
];

/// What a condition starts with that asks one thing: that there is one, and that a function comes; between them that its
/// answer is turned around. Then the function's number, and the entry's.
const ASKS: [u8; 2] = [1, 3];
const TURNED: [u8; 3] = [1, 2, 3];
/// Where the entry's number is in one that isn't turned around.
const ENTRY: std::ops::Range<usize> = 4..8;

/// What the game's own texts call the function that asks it.
fn function(asks: Asks) -> &'static [u8] {
    match asks {
        Knows(_) | KnowsNot(_) => b"CheckKnowledge(",
        Finished(_) => b"CompleteMission(",
    }
}

/// Whether the condition's `record` is one that asks only this function, and isn't turned around: it ends with its text.
fn is_like(record: &[u8], function: &[u8]) -> bool {
    let Some(at) = memchr::memmem::rfind(record, function) else { return false };
    let text = &record[at..];
    let len = u32::try_from(text.len()).unwrap_or(u32::MAX).to_le_bytes();
    record[..at].ends_with(&len) && memchr::memchr_iter(b'(', text).count() == 1 && text.ends_with(b")")
}

/// The condition that had the number `key`. `records`: the game's conditions; `condition`: the bytes of one of them that say
/// what it asks. None: it isn't known, or the game has none of its kind.
pub fn condition<'r>(
    key: u64,
    mut records: impl Iterator<Item = &'r [u8]>,
    condition: impl Fn(&'r [u8]) -> Option<Vec<u8>>,
) -> Option<Vec<u8>> {
    let asks = GONE.iter().find(|gone| gone.0 == key)?.1;
    let mut bytes = records.find_map(|record| {
        let bytes = is_like(record, function(asks)).then(|| condition(record))??;
        (bytes.starts_with(&ASKS) && bytes.len() >= ENTRY.end).then_some(bytes)
    })?;
    let (Knows(entry) | KnowsNot(entry) | Finished(entry)) = asks;
    bytes[ENTRY].copy_from_slice(&entry.to_le_bytes());
    if matches!(asks, KnowsNot(_)) {
        bytes.splice(..ASKS.len(), TURNED);
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_condition_is_made_like_one_the_game_has() {
        let record = |bytes: &[u8], text: &str| {
            [bytes, &[1], &u32::try_from(text.len()).unwrap().to_le_bytes(), text.as_bytes()].concat()
        };
        let knows = [1, 3, 36, 0, 9, 9, 9, 0, 0, 1, 0];
        let records = [
            record(&[1, 1, 3, 36, 0, 8, 8, 8, 0, 0, 3], "CheckKnowledge(A) && CheckKnowledge(B)"),
            record(&[1, 2, 3, 36, 0, 8, 8, 8, 0, 0, 1], "!CheckKnowledge(A)"),
            record(&knows, "CheckKnowledge(A)"),
        ];
        let made = |key, records: &[Vec<u8>]| {
            condition(key, records.iter().map(Vec::as_slice), |record| Some(record[..11].to_vec()))
        };
        assert_eq!(made(1_008_624, &records).unwrap(), [1, 3, 36, 0, 0x69, 0x43, 0x0F, 0, 0, 1, 0]);
        assert_eq!(made(1_000_682, &records).unwrap(), [1, 2, 3, 36, 0, 0x5F, 0x45, 0x0F, 0, 0, 1, 0]);
        assert_eq!(made(1_000_867, &records), None, "the game has none of that kind to go by");
        assert_eq!(made(1_000_683, &records), None, "not known");
        assert_eq!(made(1_008_624, &records[..2]), None);
        assert!(GONE.is_sorted_by_key(|gone| gone.0));
    }
}
