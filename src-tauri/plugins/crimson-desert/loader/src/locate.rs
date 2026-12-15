//! Finding the game's pack lookups in its exe, whatever build it is: from a text only its package reader uses, through
//! vtables and calls to each function, every one checked by its own code before it is hooked. Anything that isn't as
//! known stops it ([`locate`]'s error): a game update that changed a lookup gets no mods, never a wrong hook.
//!
//! The chain (game 2.07.01, build 27311695; the addresses are that build's):
//!
//! 1. The text [`READER`]; the one function that uses it (+167EAC0); the one vtable slot that holds that function: slot
//!    13 of `ResourceLoadWorker_Package`.
//! 2. Its slot 2, the open (+167E100): the first `mov rcx,[rcx+20h]` + `call` in it calls **find** (+167DEB0).
//! 3. The first call in find: the **index lookup** (+164B590). Slot 10 of the reader calls it too, which confirms both.
//! 4. The one vtable with four slots in a row that call the index lookup: `GameResourceMap`'s slots 4 to 7. Slots 5 and
//!    6 are the **size calls** (+164BCD0, +164BD50; the pack map has the same two), slot 7 the **direct read**
//!    (+161C340).

use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

use crate::image::Image;

/// The text in the package reader's code.
const READER: &[u8] = b"ResourceLoadWorker_Package::loadResourceFileAsync()\0";
/// How find starts.
const FIND: [u8; 16] = [0x48, 0x8B, 0xC4, 0x48, 0x89, 0x68, 0x08, 0x48, 0x89, 0x70, 0x10, 0x48, 0x89, 0x78, 0x18, 0x4C];
/// Where find writes its answer from the pack's entry: offset, stored size, flags (`mov eax,[r13+4]`,
/// `mov [r14],eax`, `mov eax,[r13+8]`, `mov [r14+4],eax`, `movzx eax,byte [r13+0Eh]`, `mov [r14+0Ch],al`).
const ANSWER: [u8; 24] = [
    0x41, 0x8B, 0x45, 0x04, 0x41, 0x89, 0x06, 0x41, 0x8B, 0x45, 0x08, 0x41, 0x89, 0x46, 0x04, 0x41, 0x0F, 0xB6, 0x45,
    0x0E, 0x41, 0x88, 0x46, 0x0C,
];
/// Where find writes the unpacked size (`mov [r14+8],eax`).
const ANSWER_SIZE: [u8; 4] = [0x41, 0x89, 0x46, 0x08];
/// How the index lookup starts.
const INDEX: [u8; 16] =
    [0x4C, 0x89, 0x4C, 0x24, 0x20, 0x4C, 0x89, 0x44, 0x24, 0x18, 0x48, 0x89, 0x4C, 0x24, 0x08, 0x55];
/// How a size call starts: the group and the entry number the index lookup answers are a byte and a `u32`.
const SIZE: [u8; 31] = [
    0x48, 0x89, 0x5C, 0x24, 0x08, 0x57, 0x48, 0x83, 0xEC, 0x40, 0x49, 0x8B, 0xD8, 0xC6, 0x44, 0x24, 0x68, 0x00, 0x48,
    0x8D, 0x44, 0x24, 0x30, 0xC7, 0x44, 0x24, 0x30, 0x00, 0x00, 0x00, 0x00,
];

/// The functions the loader hooks (RVAs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lookups {
    /// `bool find(map, key, String* pack, Record* out)`: the pack a file is in, and where.
    pub find: usize,
    /// `bool index(map, key, u8* group, u64* extra, u32* entry)`: whether a file exists.
    pub index: usize,
    /// `bool size(map, key, u64* size)`, two of them.
    pub sizes: [usize; 2],
    /// The resource map's direct read, which reads an entry the index lookup named itself.
    pub direct_read: Range<usize>,
}

/// Finds the lookups, or says which step didn't hold.
pub fn locate(image: &Image) -> Result<Lookups, String> {
    let text = one(&image.find_data(READER), "the package reader's text")?;
    let used = one(&image.find_lea(text), "the code that uses the package reader's text")?;
    let load = image.function(used).ok_or("the package reader's load isn't in the function table")?.start;
    let reader = one(&image.find_pointers(load), "the package reader's vtable")? - 13 * 8;
    let slot = |i: usize| image.pointer(reader + i * 8).ok_or("the package reader's vtable points outside the game");

    let open = slot(2)?;
    let call = image
        .get(open, 0x100)
        .and_then(|code| memchr::memmem::find(code, &[0x48, 0x8B, 0x49, 0x20, 0xE8]))
        .ok_or("the package reader's open doesn't call the lookup as known")?;
    let find = image.target(open + call + 5).ok_or("the lookup is outside the game")?;
    starts(image, find, &FIND, "the lookup")?;
    let body = image.function(find).and_then(|f| image.get(f.start, f.len())).unwrap_or_default();
    let has = |bytes: &[u8]| memchr::memmem::find(body, bytes).is_some();
    if !has(&ANSWER) || !has(&ANSWER_SIZE) {
        return Err("the lookup's answer isn't laid out as known".into());
    }

    let call = memchr::memchr(0xE8, &body[..body.len().min(0x80)]).ok_or("the lookup doesn't call the index")?;
    let index = image.target(find + call + 1).ok_or("the index lookup is outside the game")?;
    starts(image, index, &INDEX, "the index lookup")?;
    let exists = slot(10)?;
    let calls = image.find_calls(index);
    if !calls.iter().any(|c| (exists..exists + 0x20).contains(c)) {
        return Err("the package reader doesn't ask the index lookup as known".into());
    }

    let callers: BTreeSet<usize> = calls.iter().filter_map(|&c| image.function(c)).map(|f| f.start).collect();
    let slots: HashSet<usize> = callers.iter().flat_map(|&f| image.find_pointers(f)).collect();
    let in_a_row = |at: usize| (0..4).all(|i| slots.contains(&(at + i * 8)));
    let first =
        one(&slots.iter().copied().filter(|&at| in_a_row(at)).collect::<Vec<_>>(), "the resource map's vtable")?;
    let called = |i: usize| image.pointer(first + i * 8).ok_or("the resource map's vtable points outside the game");
    let sizes = [called(1)?, called(2)?];
    for size in sizes {
        starts(image, size, &SIZE, "a size call")?;
    }
    let direct_read = image.function(called(3)?).ok_or("the direct read isn't in the function table")?;
    Ok(Lookups { find, index, sizes, direct_read })
}

/// The only one of `found`.
fn one(found: &[usize], what: &str) -> Result<usize, String> {
    match *found {
        [at] => Ok(at),
        _ => Err(format!("{what} was found {} times, not once", found.len())),
    }
}

fn starts(image: &Image, at: usize, with: &[u8], what: &str) -> Result<(), String> {
    match image.get(at, with.len()) {
        Some(code) if code == with => Ok(()),
        // (a jump: hooked already)
        Some([0xE9, ..] | [0xFF, 0x25, ..]) => Err(format!("{what} (+{at:X}) is hooked by another tool already")),
        _ => Err(format!("{what} (+{at:X}) isn't the code this version knows")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An exe laid out in memory from its file's bytes.
    fn mapped(file: &[u8]) -> (Vec<u8>, u64) {
        let u32_at = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        let u16_at = |at: usize| usize::from(u16::from_le_bytes(file[at..at + 2].try_into().unwrap()));
        let nt = u32_at(0x3C);
        let (optional, sections) = (nt + 24, u16_at(nt + 6));
        let mut out = vec![0; u32_at(optional + 56)];
        let headers = u32_at(optional + 60);
        out[..headers].copy_from_slice(&file[..headers]);
        for at in (0..sections).map(|i| optional + u16_at(nt + 20) + i * 40) {
            let (size, rva, raw) = (u32_at(at + 16).min(u32_at(at + 8)), u32_at(at + 12), u32_at(at + 20));
            out[rva..rva + size].copy_from_slice(&file[raw..raw + size]);
        }
        (out, u64::from_le_bytes(file[optional + 24..optional + 32].try_into().unwrap()))
    }

    /// A small exe with the chain in it: code at 0x1000, data at 0x2000, the function table at 0x3000.
    fn example() -> Vec<u8> {
        const BASE: u64 = 0x1_4000_0000;
        let mut exe = vec![0u8; 0x4000];
        let mut put = |at: usize, bytes: &[u8]| exe[at..at + bytes.len()].copy_from_slice(bytes);
        put(0x3C, &0x80u32.to_le_bytes());
        put(0x80 + 6, &3u16.to_le_bytes());
        put(0x80 + 20, &240u16.to_le_bytes());
        let optional = 0x80 + 24;
        put(optional + 24, &BASE.to_le_bytes());
        put(optional + 56, &0x4000u32.to_le_bytes());
        put(optional + 60, &0x400u32.to_le_bytes());
        // (find, index, exists, size, size, direct read, open, load, the reader's slot 10)
        let starts = [0x1000usize, 0x1100, 0x1200, 0x1280, 0x1300, 0x1380, 0x1400, 0x1500, 0x1580];
        put(optional + 136, &0x3000u32.to_le_bytes());
        put(optional + 140, &u32::try_from(starts.len() * 12).unwrap().to_le_bytes());
        for (i, (start, flags)) in
            [(0x1000u32, 0x6000_0020u32), (0x2000, 0x4000_0040), (0x3000, 0x4000_0040)].into_iter().enumerate()
        {
            let at = optional + 240 + i * 40;
            for (offset, value) in [(8, 0x1000), (12, start), (16, 0x1000), (20, start), (36, flags)] {
                put(at + offset, &value.to_le_bytes());
            }
        }
        for (i, start) in starts.into_iter().enumerate() {
            let start = u32::try_from(start).unwrap();
            for (k, value) in [start, start + 0x70, 0x3800].into_iter().enumerate() {
                put(0x3000 + i * 12 + k * 4, &value.to_le_bytes());
            }
        }
        let mut relative = |op: &[u8], at: usize, target: usize| {
            put(at, op);
            let from = at + op.len() + 4;
            let distance = i32::try_from(target).unwrap() - i32::try_from(from).unwrap();
            put(at + op.len(), &distance.to_le_bytes());
        };
        relative(&[0xE8], 0x1010, 0x1100);
        relative(&[0xE8], 0x1210, 0x1100);
        relative(&[0xE8], 0x1280 + 31, 0x1100);
        relative(&[0xE8], 0x1300 + 31, 0x1100);
        relative(&[0xE8], 0x1390, 0x1100);
        relative(&[0x48, 0x8B, 0x49, 0x20, 0xE8], 0x1440, 0x1000);
        relative(&[0x48, 0x8D, 0x0D], 0x1520, 0x2800);
        relative(&[0xE8], 0x1590, 0x1100);
        put(0x1000, &FIND);
        put(0x1020, &ANSWER);
        put(0x1040, &ANSWER_SIZE);
        put(0x1100, &INDEX);
        put(0x1280, &SIZE);
        put(0x1300, &SIZE);
        put(0x2800, READER);
        let mut slot = |at: usize, rva: u64| put(at, &(BASE + rva).to_le_bytes());
        slot(0x2000 + 2 * 8, 0x1400);
        slot(0x2000 + 10 * 8, 0x1580);
        slot(0x2000 + 13 * 8, 0x1500);
        for (i, rva) in [0x1200, 0x1280, 0x1300, 0x1380].into_iter().enumerate() {
            slot(0x2200 + i * 8, rva);
        }
        // (the pack map: the same but for its direct read)
        for (i, rva) in [0x1200, 0x1280, 0x1300, 0x1400].into_iter().enumerate() {
            slot(0x2300 + i * 8, rva);
        }
        exe
    }

    fn located(file: &[u8]) -> Result<Lookups, String> {
        let (bytes, base) = mapped(file);
        locate(&Image::new(&bytes, base, |r| vec![r]).expect("an exe"))
    }

    #[test]
    fn the_lookups_are_found_from_the_readers_text() {
        let expected = Lookups { find: 0x1000, index: 0x1100, sizes: [0x1280, 0x1300], direct_read: 0x1380..0x13F0 };
        assert_eq!(located(&example()), Ok(expected));
    }

    #[test]
    fn anything_that_changed_stops_it() {
        for (at, what) in [
            (0x2805, "the package reader's text"),
            (0x1003, "the lookup (+1000) isn't"),
            (0x1021, "the lookup's answer"),
            (0x1105, "the index lookup (+1100) isn't"),
            (0x1590, "the package reader doesn't ask"),
            (0x1301, "a size call (+1300) isn't"),
            (0x2218, "the resource map's vtable"),
        ] {
            let mut exe = example();
            exe[at] ^= 0x10;
            let error = located(&exe).expect_err(what);
            assert!(error.starts_with(what), "{error}");
        }
        let mut exe = example();
        exe[0x1000] = 0xE9;
        assert!(located(&exe).expect_err("hooked").contains("another tool"));
    }

    /// On the game itself: `STROMA_GAME_EXE` names its exe. Run after each game update (`--ignored`).
    #[test]
    #[ignore = "needs the game"]
    fn the_installed_game_is_known() {
        let exe = std::env::var("STROMA_GAME_EXE").expect("STROMA_GAME_EXE names the game's exe");
        let (bytes, base) = mapped(&std::fs::read(exe).expect("(it reads)"));
        let start = std::time::Instant::now();
        let found = locate(&Image::new(&bytes, base, |r| vec![r]).expect("an exe"));
        println!("{found:X?} in {:?}", start.elapsed());
        found.expect("known");
    }
}
