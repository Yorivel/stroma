//! What the game keeps beside its bundles: the textures (`texture.cache`), all of the interface's pictures among them, and the
//! texts (`<language>.w3strings`).
//!
//! A texture cache ends with a table: 0x20 bytes with the number of its rows and the length of the paths before them, the rows
//! of 0x34 bytes, the paths. A row says where its texture is (in pages of 0x1000 bytes), how long, and how large the picture.
//!
//! A file of texts has rows of a text's number, place and length (in characters of two bytes, or in bytes, as the tool
//! that made it did it), then the keys, then the texts. Numbers and texts are scrambled with a number for the language.

use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom};
use std::path::Path;

use crate::bundles::Packed;

const FOOTER: usize = 0x20;
const ROW: usize = 0x34;
const PAGE: u64 = 0x1000;
/// The largest table there can be, against a broken file.
const MOST: u64 = 256 << 20;
/// What English is scrambled with, by the number at the file's start; some tools don't scramble (0).
const ENGLISH: (u16, u32) = (0x4397, 0x7932_1793);
/// How much of a text is shown.
const SHOWN: usize = 60;

fn broken() -> Error {
    Error::new(ErrorKind::InvalidData, "it isn't laid out as those this version of Stroma knows")
}

fn number(bytes: &[u8], at: usize) -> Result<u32> {
    let four = bytes.get(at..at + 4).and_then(|four| four.try_into().ok()).ok_or_else(broken)?;
    Ok(u32::from_le_bytes(four))
}

fn sum(bytes: &[u8]) -> u32 {
    let sum = bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3));
    u32::try_from(sum >> 32 ^ sum & 0xffff_ffff).unwrap_or_default()
}

/// The textures in the cache at `path`.
///
/// # Errors
/// It can't be read, or isn't laid out as those known.
pub fn textures(path: &Path) -> Result<Vec<Packed>> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    if size == 0 {
        return Ok(Vec::new()); // (some mods have an empty one)
    }
    let table = size.checked_sub(FOOTER as u64).ok_or_else(broken)?;
    file.seek(SeekFrom::Start(table))?;
    let mut footer = [0; FOOTER];
    file.read_exact(&mut footer)?;
    if &footer[0x18..0x1c] != b"HCXT" {
        return Err(broken());
    }
    let rows = u64::from(number(&footer, 12)?) * ROW as u64;
    let paths = u64::from(number(&footer, 16)?);
    let start = table.checked_sub(rows + paths).filter(|_| rows + paths <= MOST).ok_or_else(broken)?;
    file.seek(SeekFrom::Start(start))?;
    let mut all = vec![0; usize::try_from(rows + paths).map_err(|_| broken())?];
    file.read_exact(&mut all)?;
    let (paths, rows) = all.split_at(usize::try_from(paths).map_err(|_| broken())?);
    let mut found = Vec::new();
    for row in rows.as_chunks::<ROW>().0 {
        let path = paths.get(number(row, 4)? as usize..).ok_or_else(broken)?;
        let path = path.split(|byte| *byte == 0).next().unwrap_or_default();
        let (at, length) = (u64::from(number(row, 8)?) * PAGE, number(row, 12)?);
        // (its start and all its sizes tell it from another)
        let mut first = Vec::new();
        file.seek(SeekFrom::Start(at))?;
        (&mut file).take(PAGE.min(u64::from(length))).read_to_end(&mut first)?;
        first.extend(&row[16..32]);
        let path = String::from_utf8_lossy(path).to_lowercase().replace('/', "\\");
        found.push(Packed { path, version: (length, sum(&first)), shown: None, stored: None });
    }
    Ok(found)
}

/// The texts in the English file at `path`.
///
/// # Errors
/// It can't be read, or isn't laid out as those known.
pub fn texts(path: &Path) -> Result<Vec<Packed>> {
    let all = std::fs::read(path)?;
    let language = all.get(8..10).and_then(|two| two.try_into().ok()).map(u16::from_le_bytes).ok_or_else(broken)?;
    let magic = match language {
        0 => 0,
        its if its == ENGLISH.0 => ENGLISH.1,
        _ => return Err(broken()),
    };
    if !all.starts_with(b"RTSW") {
        return Err(broken());
    }
    let mut at = 10;
    let amount = count(&all, &mut at)?;
    let rows = at;
    at = at.checked_add(amount.checked_mul(12).ok_or_else(broken)?).ok_or_else(broken)?;
    let keys = count(&all, &mut at)?;
    at = at.checked_add(keys.checked_mul(8).ok_or_else(broken)?).ok_or_else(broken)?;
    let length = count(&all, &mut at)?;
    let texts = all.get(at..).ok_or_else(broken)?;
    // (two bytes of a checksum follow)
    let unit = if texts.len() >= length.saturating_mul(2) + 2 { 2 } else { 1 };
    let mut found = Vec::new();
    for row in 0..amount {
        let row = rows + row * 12;
        let (from, long) = (number(&all, row + 4)? as usize * unit, number(&all, row + 8)? as usize * unit);
        let text = texts.get(from..from.saturating_add(long)).ok_or_else(broken)?;
        let id = number(&all, row)? ^ magic;
        let text = plain(text, unit, magic);
        found.push(Packed {
            path: format!("text {id}"),
            version: (u32::try_from(text.len()).unwrap_or(u32::MAX), sum(text.as_bytes())),
            shown: Some(shown(id, &text)),
            stored: None,
        });
    }
    Ok(found)
}

/// A count as the file has it: six bits in its first byte, seven in each one more.
fn count(all: &[u8], at: &mut usize) -> Result<usize> {
    let mut next = || {
        let byte = all.get(*at).copied().ok_or_else(broken);
        *at += 1;
        byte
    };
    let first = next()?;
    let (mut value, mut more, mut shift) = (usize::from(first & 0x3f), first & 0x40 != 0, 6);
    while more {
        let byte = next()?;
        if shift > 27 {
            return Err(broken());
        }
        value |= usize::from(byte & 0x7f) << shift;
        (more, shift) = (byte & 0x80 != 0, shift + 7);
    }
    Ok(value)
}

/// A text without the scrambling, its characters of `unit` bytes.
fn plain(text: &[u8], unit: usize, magic: u32) -> String {
    let mut key = u16::try_from(magic >> 8 & 0xffff).unwrap_or_default();
    let long = u16::try_from((text.len() / unit + 1) & 0xffff).unwrap_or_default();
    let mut next = || {
        let now = key.wrapping_mul(long);
        key = key.rotate_left(1);
        now
    };
    if unit == 2 {
        let two = text.as_chunks::<2>().0.iter().map(|two| u16::from_le_bytes(*two) ^ next()).collect::<Vec<_>>();
        String::from_utf16_lossy(&two)
    } else {
        let one: Vec<u8> = text.iter().map(|byte| byte ^ next().to_le_bytes()[0]).collect();
        String::from_utf8_lossy(&one).into_owned()
    }
}

/// A text as the conflicts show it, its start.
fn shown(id: u32, text: &str) -> String {
    let line = text.replace('\\', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    let mut start: String = line.chars().take(SHOWN).collect();
    if start.len() < line.len() {
        start.push('\u{2026}');
    }
    format!("Text {id}: \u{201c}{start}\u{201d}")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A texture cache with these textures: path, content.
    pub(crate) fn cache(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut all, mut paths, mut rows) = (Vec::new(), Vec::new(), Vec::new());
        for (path, content) in files {
            let mut row = vec![0; ROW];
            row[4..8].copy_from_slice(&u32::try_from(paths.len()).unwrap().to_le_bytes());
            row[8..12].copy_from_slice(&u32::try_from(all.len() / 0x1000).unwrap().to_le_bytes());
            row[12..16].copy_from_slice(&u32::try_from(content.len()).unwrap().to_le_bytes());
            rows.extend(row);
            paths.extend(path.bytes().chain([0]));
            all.extend(*content);
            all.resize(all.len().next_multiple_of(0x1000), 0);
        }
        let mut footer = vec![0; FOOTER];
        footer[12..16].copy_from_slice(&u32::try_from(files.len()).unwrap().to_le_bytes());
        footer[16..20].copy_from_slice(&u32::try_from(paths.len()).unwrap().to_le_bytes());
        footer[0x18..0x1c].copy_from_slice(b"HCXT");
        [all, paths, rows, footer].concat()
    }

    /// A file of English texts, its characters of `unit` bytes.
    pub(crate) fn strings(texts: &[(u32, &str)], unit: usize) -> Vec<u8> {
        let mut all = [b"RTSW".as_slice(), &164_u32.to_le_bytes(), &ENGLISH.0.to_le_bytes()].concat();
        let (mut rows, mut long) = (Vec::new(), Vec::<u8>::new());
        for (id, text) in texts {
            let mut key = u16::try_from(ENGLISH.1 >> 8 & 0xffff).unwrap();
            let characters = u16::try_from(text.len()).unwrap();
            for number in [*id ^ ENGLISH.1, u32::try_from(long.len() / unit).unwrap(), u32::from(characters)] {
                rows.extend(number.to_le_bytes());
            }
            for byte in text.bytes() {
                let made = u16::from(byte) ^ key.wrapping_mul(characters + 1);
                long.extend(&made.to_le_bytes()[..unit]);
                key = key.rotate_left(1);
            }
        }
        all.push(u8::try_from(texts.len()).unwrap());
        all.extend(rows);
        all.push(0);
        let characters = long.len() / unit;
        all.extend([u8::try_from(characters & 0x3f).unwrap() | 0x40, u8::try_from(characters >> 6).unwrap()]);
        all.extend(long);
        all.extend([0x39, 0x51]);
        all
    }

    #[test]
    fn textures_and_texts_are_read() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("one");
        std::fs::write(&path, cache(&[(r"icons\A.png", b"one"), ("icons/b.png", &[7; 5000])])).unwrap();
        let found = textures(&path).unwrap();
        assert_eq!(
            found.iter().map(|one| (one.path.as_str(), one.version.0)).collect::<Vec<_>>(),
            [(r"icons\a.png", 3), (r"icons\b.png", 5000)]
        );
        for unit in [1, 2] {
            std::fs::write(&path, strings(&[(2_110_000_001, "Herbs"), (7, &"long ".repeat(20))], unit)).unwrap();
            let found = texts(&path).unwrap();
            assert_eq!(found[0].path, "text 2110000001");
            assert_eq!(found[0].shown.as_deref(), Some("Text 2110000001: \u{201c}Herbs\u{201d}"));
            assert!(found[1].shown.as_deref().unwrap().ends_with("long \u{2026}\u{201d}"));
        }
        std::fs::write(&path, b"nothing of the kind, whatever its name says").unwrap();
        assert!(textures(&path).is_err() && texts(&path).is_err());
        std::fs::write(&path, b"").unwrap();
        assert_eq!(textures(&path).unwrap(), []);
    }
}
