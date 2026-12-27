//! The game's texts: `gamedata\stringtable\binary__\<language>\<kind>.paloc`, a file for each kind of text (items,
//! quests ...). DMM's mods name a language only (`localizationstring_eng.paloc`); the kind is each change's `key`, a
//! number every text of a file has.
//!
//! ```text
//! 512 bytes   "paloc", 4 zeros, u32 bytes stored, u32 bytes unpacked, zeros; then one LZ4 block:
//! texts       u64 kind, u32 bytes, the text's number (digits), u32 bytes, the text; by number
//! u32         how many
//! ```

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::copies::Said;

/// The bytes before the texts.
const HEADER: usize = 512;

/// A text in the game.
#[derive(Clone)]
pub struct Text {
    /// What kind of text it is, the same for all in a file.
    pub kind: u64,
    number: Vec<u8>,
    words: Vec<u8>,
}

impl Text {
    /// Its number; the files are in this order.
    fn order(&self) -> u64 {
        std::str::from_utf8(&self.number).ok().and_then(|n| n.parse().ok()).unwrap_or(u64::MAX)
    }
}

/// The texts of a file; None when it isn't laid out as known.
pub fn read(file: &[u8]) -> Option<Vec<Text>> {
    let word = |bytes: &[u8], at: usize| {
        Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
    };
    let (stored, size) = (word(file, 9)?, word(file, 13)?);
    let block = file.get(HEADER..).filter(|b| file.starts_with(b"paloc") && b.len() == stored)?;
    let bytes = lz4_flex::block::decompress(block, size).ok()?;
    let end = bytes.len().checked_sub(4)?;
    let (mut at, mut texts) = (0, Vec::new());
    while at < end {
        let kind = u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?);
        let part = |at: &mut usize| {
            let start = *at + 4;
            *at = start.checked_add(word(&bytes, *at)?)?;
            bytes.get(start..*at).map(<[u8]>::to_vec)
        };
        at += 8;
        texts.push(Text { kind, number: part(&mut at)?, words: part(&mut at)? });
    }
    (at == end && word(&bytes, end)? == texts.len()).then_some(texts)
}

/// The file with `texts` in it; `file` is what it was.
pub fn write(file: &[u8], texts: &[Text]) -> Option<Vec<u8>> {
    let len = |len: usize| u32::try_from(len).ok().map(u32::to_le_bytes);
    let mut bytes = Vec::new();
    for text in texts {
        bytes.extend(text.kind.to_le_bytes());
        for part in [&text.number, &text.words] {
            bytes.extend(len(part.len())?);
            bytes.extend(part);
        }
    }
    bytes.extend(len(texts.len())?);
    let block = lz4_flex::block::compress(&bytes);
    let mut out = file.get(..HEADER)?.to_vec();
    out[9..13].copy_from_slice(&len(block.len())?);
    out[13..17].copy_from_slice(&len(bytes.len())?);
    out.extend(block);
    Some(out)
}

/// Whether `texts` have one with this number.
pub fn has(texts: &[Text], number: &str) -> bool {
    texts.iter().any(|t| t.number == number.as_bytes())
}

/// Gives the text with this number another wording, or adds it in its place.
///
/// # Errors
/// It is a new one and not a number. (A few kinds have names instead, in an order of their own.)
pub fn set(texts: &mut Vec<Text>, kind: u64, number: &str, text: &str) -> Result<(), String> {
    set_words(texts, kind, number, text.into())
}

fn set_words(texts: &mut Vec<Text>, kind: u64, number: &str, words: Vec<u8>) -> Result<(), String> {
    let new = Text { kind, number: number.into(), words };
    if let Some(there) = texts.iter_mut().find(|t| t.number == new.number) {
        *there = new;
        return Ok(());
    }
    let order: u64 = number.parse().map_err(|_| format!("{number:?} isn't a text's number"))?;
    let at = texts.iter().position(|t| t.order() > order).unwrap_or(texts.len());
    texts.insert(at, new);
    Ok(())
}

/// Makes what a mod's `copy` of the game's file `own` has otherwise, in the files as they are by now: the one it is of
/// (`true`), and those of the DLCs where the game has the same wording in both (each with its texts as the game has them). A
/// text the copy doesn't have stays. The texts that can't be added.
pub fn lay(now: &mut [(bool, &mut Vec<Text>, &[Text])], own: &[Text], copy: Vec<Text>) -> Vec<String> {
    let was = by_number(own);
    let there: Vec<HashMap<Vec<u8>, usize>> = now
        .iter()
        .map(|(_, texts, _)| by_number(texts).into_iter().map(|(number, (at, _))| (number.to_vec(), at)).collect())
        .collect();
    let before: Vec<_> = now.iter().map(|(.., game)| by_number(game)).collect();
    let (mut new, mut wrong) = (Vec::new(), Vec::new());
    for text in copy {
        let own = was.get(&text.number[..]).map(|(_, text)| *text);
        if own.is_some_and(|own| own.words == text.words) {
            continue;
        }
        for (((is, texts, _), there), before) in now.iter_mut().zip(&there).zip(&before) {
            let alike = || own.zip(before.get(&text.number[..])).is_some_and(|(own, (_, its))| own.words == its.words);
            match there.get(&text.number) {
                Some(&at) if *is || alike() => {
                    texts[at].words.clone_from(&text.words);
                }
                None if *is => new.push((String::from_utf8_lossy(&text.number).into_owned(), text.words.clone())),
                _ => {}
            }
        }
    }
    let Some((_, texts, _)) = now.iter_mut().find(|(is, ..)| *is) else { return wrong };
    let Some(kind) = own.first().map(|text| text.kind) else { return wrong };
    for (number, words) in new {
        wrong.extend(set_words(texts, kind, &number, words).err());
    }
    wrong
}

/// The first text of each number, and where it is.
fn by_number(texts: &[Text]) -> HashMap<&[u8], (usize, &Text)> {
    let mut all = HashMap::with_capacity(texts.len());
    for (at, text) in texts.iter().enumerate() {
        all.entry(&text.number[..]).or_insert((at, text));
    }
    all
}

/// One number for a text of a kind.
pub fn id(kind: u64, number: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    (kind, number).hash(&mut hasher);
    hasher.finish()
}

/// A mod's wording of a text, in its file `at`.
pub fn says(at: usize, number: &str, words: &str) -> Said {
    Said { at, name: number.to_owned(), new: false, fields: vec![(Vec::new(), words.into())] }
}

/// What a mod's `copy` of the game's file `own`, the file `at`, says, by [`id`].
pub(super) fn said(own: &[Text], at: usize, copy: &[Text], said: &mut HashMap<u64, Said>) {
    let was = by_number(own);
    for text in copy {
        if was.get(&text.number[..]).is_none_or(|(_, own)| own.words != text.words) {
            let of = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            said.entry(id(text.kind, &text.number)).or_insert_with(|| says(at, &of(&text.number), &of(&text.words)));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn file(kind: u64, texts: &[(&str, &str)]) -> Vec<u8> {
        let texts: Vec<Text> =
            texts.iter().map(|(n, t)| Text { kind, number: (*n).into(), words: (*t).into() }).collect();
        let mut header = vec![0; HEADER];
        header[..5].copy_from_slice(b"paloc");
        write(&header, &texts).unwrap()
    }

    pub(crate) fn list(file: &[u8]) -> Vec<(String, String)> {
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
        read(file).unwrap().into_iter().map(|t| (text(t.number), text(t.words))).collect()
    }

    #[test]
    fn a_dlcs_wording_that_was_the_games_changes_with_it() {
        let own = read(&file(7, &[("5", "five"), ("6", "six"), ("7", "seven")])).unwrap();
        let (mut now, mut dlc) = (read(&file(7, &[("5", "five"), ("6", "six"), ("7", "seven")])).unwrap(), Vec::new());
        dlc.extend(read(&file(7, &[("5", "five"), ("6", "its own")])).unwrap());
        let of_dlc = dlc.clone();
        let first = read(&file(7, &[("5", "cinq")])).unwrap();
        assert_eq!(lay(&mut [(true, &mut now, &own), (false, &mut dlc, &of_dlc)], &own, first), [""; 0]);
        let copy = read(&file(7, &[("5", "V"), ("6", "VI"), ("8", "VIII")])).unwrap();
        assert_eq!(lay(&mut [(true, &mut now, &own), (false, &mut dlc, &of_dlc)], &own, copy), [""; 0]);
        let words =
            |texts: &[Text]| texts.iter().map(|t| String::from_utf8_lossy(&t.words).into_owned()).collect::<Vec<_>>();
        assert_eq!(words(&now), ["V", "VI", "seven", "VIII"]);
        assert_eq!(words(&dlc), ["V", "its own"]);
    }

    #[test]
    fn texts_are_changed_and_added_in_their_order() {
        let before = file(7, &[("5", "five"), ("40", "forty"), ("100", "hundred")]);
        let mut texts = read(&before).unwrap();
        set(&mut texts, 7, "40", "vierzig").unwrap();
        set(&mut texts, 7, "41", "neu").unwrap();
        assert!(set(&mut texts, 7, "x", "").is_err());
        let after = write(&before, &texts).unwrap();
        let of = |n: &str, t: &str| (n.to_owned(), t.to_owned());
        assert_eq!(list(&after), [of("5", "five"), of("40", "vierzig"), of("41", "neu"), of("100", "hundred")]);
        assert!(read(&after[..after.len() - 1]).is_none() && read(b"paloc").is_none());
    }
}
