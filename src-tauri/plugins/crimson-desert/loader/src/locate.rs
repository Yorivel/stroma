//! Finding the game's pack lookups in its exe, whatever build it is: from a text only its package reader uses, through
//! vtables and calls to each function, every one checked by what its code does before it is hooked. Anything that isn't
//! as known stops it ([`locate`]'s error): a game update that changed a lookup gets no mods, never a wrong hook. Which
//! registers a build uses doesn't matter: they change with every few updates.
//!
//! The chain, the same in game 2.04 and 2.07.01 (the addresses are those of 2.07.01's build 27311695). Older versions
//! don't have the text.
//!
//! 1. The text [`READER`]; the one function that uses it (+167EAC0); the one vtable slot that holds that function: slot
//!    13 of `ResourceLoadWorker_Package`.
//! 2. Its slot 2, the open (+167E100): the first `mov rcx,[rcx+20h]` + `call` in it calls **find** (+167DEB0).
//! 3. The first call in find: the **index lookup** (+164B590). Slot 10 of the reader calls it too, which confirms both.
//! 4. The one vtable with four slots in a row that call the index lookup: `GameResourceMap`'s slots 4 to 7. Slots 5 and
//!    6 are the **size calls** (+164BCD0, +164BD50; the pack map has the same two), slot 7 the **direct read**
//!    (+161C340).
//! 5. Nothing else calls the index lookup. Its last answer, the file's entry, is a pointer in 2.04 and a number in
//!    2.07.01; as the hooks answer for all six callers, none of them reads the one a mod's file gets.

use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

use crate::image::Image;

/// The text in the package reader's code.
const READER: &[u8] = b"ResourceLoadWorker_Package::loadResourceFileAsync()\0";
/// Three outputs left out: `xor r9d,r9d`, `xor r8d,r8d`, `mov qword [rsp+20h],0`.
const NO_OUTPUTS: [&[u8]; 3] =
    [&[0x45, 0x33, 0xC9], &[0x45, 0x33, 0xC0], &[0x48, 0xC7, 0x44, 0x24, 0x20, 0x00, 0x00, 0x00, 0x00]];
/// How the game's functions start: `mov rax,rsp`, `mov [rsp+..],` a register (two), `push rbx`, `sub rsp,`.
const STARTS: [&[u8]; 5] = [&[0x48, 0x8B, 0xC4], &[0x48, 0x89], &[0x4C, 0x89], &[0x40, 0x53], &[0x48, 0x83, 0xEC]];

/// The third and the fourth argument's registers.
const R8: u8 = 8;
const R9: u8 = 9;
/// The registers a value goes through on its way (`eax`, `ecx`, `edx`).
const PASSING: Range<u8> = 0..3;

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
    let body = code(image, find, "the lookup")?;
    if !fills_a_record(body) {
        return Err("the lookup's answer isn't laid out as known".into());
    }

    let call = memchr::memchr(0xE8, &body[..body.len().min(0x80)]).ok_or("the lookup doesn't call the index")?;
    let index = image.target(find + call + 1).ok_or("the index lookup is outside the game")?;
    code(image, index, "the index lookup")?;
    let exists = slot(10)?;
    let calls = image.find_calls(index);
    let only_asks = |at: usize| image.get(at, 0x20).is_some_and(|code| NO_OUTPUTS.iter().all(|part| has(code, part)));
    if !only_asks(exists) || !calls.iter().any(|c| (exists..exists + 0x20).contains(c)) {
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
        if !answers_a_size(code(image, size, "a size call")?) {
            return Err(format!("a size call (+{size:X}) doesn't answer as known"));
        }
    }
    let direct_read = image.function(called(3)?).ok_or("the direct read isn't in the function table")?;
    let known = [find, exists, called(0)?, sizes[0], sizes[1], direct_read.start];
    if !calls.iter().all(|&c| image.function(c).is_some_and(|f| known.contains(&f.start))) {
        return Err("something else asks the index lookup too".into());
    }
    Ok(Lookups { find, index, sizes, direct_read })
}

/// Whether find's code fills the record given as its fourth argument from a pack's entry: the offset and the stored size,
/// which the entry has at 4 and 8, then the unpacked size and a byte of flags. The third argument is kept too, for the
/// pack's name.
fn fills_a_record(code: &[u8]) -> bool {
    let writes = |op: u8, record: u8, to: i8| PASSING.into_iter().any(|by| has(code, &at_address(op, by, record, to)));
    let copies = |record: u8, entry: u8, from: i8, to: i8| {
        PASSING
            .into_iter()
            .any(|by| has(code, &[at_address(0x8B, by, entry, from), at_address(0x89, by, record, to)].concat()))
    };
    !kept(code, R8).is_empty()
        && kept(code, R9).into_iter().any(|record| {
            (0..16).any(|entry| copies(record, entry, 4, 0) && copies(record, entry, 8, 4))
                && writes(0x89, record, 8)
                && writes(0x88, record, 12)
        })
}

/// Whether a size call writes -1 (`mov qword [..],-1`) to its third argument, as it does for a file that isn't there.
fn answers_a_size(code: &[u8]) -> bool {
    kept(code, R8).into_iter().any(|size| {
        let mut none = at_address(0xC7, 0, size, 0);
        if none[0] == 0x41 {
            none[0] = 0x49;
        } else {
            none.insert(0, 0x48);
        }
        none.extend([0xFF; 4]);
        has(code, &none)
    })
}

/// The registers a function's start copies the argument `from` to (`mov reg,r8` or `r9`).
fn kept(code: &[u8], from: u8) -> Vec<u8> {
    code[..code.len().min(0x40)]
        .windows(3)
        .filter(|op| op[0] & 0xFB == 0x49 && op[1] == 0x8B && op[2] & 0xC7 == 0xC0 | (from & 7))
        .map(|op| ((op[0] & 4) << 1) | ((op[2] >> 3) & 7))
        .collect()
}

/// The instruction `op` between the 32-bit (or 8-bit) register `value` (`eax` to `edx`) and `[address+offset]`.
fn at_address(op: u8, value: u8, address: u8, offset: i8) -> Vec<u8> {
    let (extended, low) = (address >= 8, address & 7);
    // (rbp and r13 have no form without an offset; rsp and r12 need a second byte for the address)
    let short = offset == 0 && low != 5;
    let mut code = if extended { vec![0x41, op] } else { vec![op] };
    code.push(if short { 0 } else { 0x40 } | (value << 3) | low);
    if low == 4 {
        code.push(0x24);
    }
    if !short {
        code.extend(offset.to_le_bytes());
    }
    code
}

fn has(code: &[u8], part: &[u8]) -> bool {
    memchr::memmem::find(code, part).is_some()
}

/// The only one of `found`.
fn one(found: &[usize], what: &str) -> Result<usize, String> {
    match *found {
        [at] => Ok(at),
        _ => Err(format!("{what} was found {} times, not once", found.len())),
    }
}

/// The code of the function at `at`, when it starts as the game's do and not with somebody's hook.
fn code<'a>(image: &Image<'a>, at: usize, what: &str) -> Result<&'a [u8], String> {
    let code = image.function(at).filter(|f| f.start == at).and_then(|f| image.get(f.start, f.len()));
    match code {
        // (a jump: hooked already)
        Some([0xE9, ..] | [0xFF, 0x25, ..]) => Err(format!("{what} (+{at:X}) is hooked by another tool already")),
        Some(code) if STARTS.iter().any(|start| code.starts_with(start)) => Ok(code),
        _ => Err(format!("{what} (+{at:X}) isn't code this version knows")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How find starts, and how it writes its answer: in game 2.07.01 (the record in `r14`, the entry in `r13`) and in
    /// 2.04 (`rsi` and `r15`).
    const FINDS: [(&[u8], &[u8]); 2] = [
        (
            &[0x48, 0x8B, 0xC4, 0x48, 0x89, 0x68, 0x08, 0x4D, 0x8B, 0xF1, 0x49, 0x8B, 0xF8],
            &[
                0x41, 0x8B, 0x45, 0x04, 0x41, 0x89, 0x06, 0x41, 0x8B, 0x45, 0x08, 0x41, 0x89, 0x46, 0x04, 0x41, 0x0F,
                0xB6, 0x45, 0x0E, 0x41, 0x88, 0x46, 0x0C, 0x41, 0x89, 0x46, 0x08,
            ],
        ),
        (
            &[0x48, 0x8B, 0xC4, 0x48, 0x89, 0x58, 0x08, 0x49, 0x8B, 0xF1, 0x49, 0x8B, 0xD8],
            &[
                0x41, 0x8B, 0x47, 0x04, 0x89, 0x06, 0x41, 0x8B, 0x47, 0x08, 0x89, 0x46, 0x04, 0x41, 0x0F, 0xB6, 0x47,
                0x12, 0x88, 0x46, 0x0C, 0x41, 0x8B, 0x47, 0x0C, 0x89, 0x46, 0x08,
            ],
        ),
    ];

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
    fn example((find, answer): (&[u8], &[u8])) -> Vec<u8> {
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
        put(0x1000, find);
        put(0x1020, answer);
        put(0x1100, &[0x4C, 0x89, 0x4C, 0x24, 0x20]);
        for size in [0x1280, 0x1300] {
            // (`push rbx`, `sub rsp,30h`, `mov rbx,r8`; after the call `mov qword [rbx],-1`)
            put(size, &[0x40, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x49, 0x8B, 0xD8]);
            put(size + 36, &[0x48, 0xC7, 0x03, 0xFF, 0xFF, 0xFF, 0xFF]);
        }
        put(0x1580, &NO_OUTPUTS.concat());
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
        for find in FINDS {
            assert_eq!(located(&example(find)), Ok(expected.clone()));
        }
    }

    #[test]
    fn anything_that_changed_stops_it() {
        for (at, what) in [
            (0x2805, "the package reader's text"),
            (0x1000, "the lookup (+1000) isn't"),
            (0x1009, "the lookup's answer"),
            (0x1021, "the lookup's answer"),
            (0x1037, "the lookup's answer"),
            (0x103B, "the lookup's answer"),
            (0x1100, "the index lookup (+1100) isn't"),
            (0x1581, "the package reader doesn't ask"),
            (0x1590, "the package reader doesn't ask"),
            (0x1301, "a size call (+1300) isn't"),
            (0x1326, "a size call (+1300) doesn't answer"),
            (0x2218, "the resource map's vtable"),
        ] {
            let mut exe = example(FINDS[0]);
            exe[at] ^= 0x10;
            let error = located(&exe).expect_err(what);
            assert!(error.starts_with(what), "{error}");
        }
        let mut exe = example(FINDS[0]);
        exe[0x1000] = 0xE9;
        assert!(located(&exe).expect_err("hooked").contains("another tool"));
        // (a seventh caller: the package reader's load)
        let mut exe = example(FINDS[0]);
        exe[0x1550..0x1555].copy_from_slice(&[0xE8, 0xAB, 0xFB, 0xFF, 0xFF]);
        assert!(located(&exe).expect_err("called").starts_with("something else"));
    }

    #[test]
    fn instructions_are_written_as_the_game_has_them() {
        let (rbx, rbp, r12, r13, r14) = (3, 5, 12, 13, 14);
        assert_eq!(at_address(0x89, 0, r14, 0), [0x41, 0x89, 0x06]);
        assert_eq!(at_address(0x8B, 0, r13, 0), [0x41, 0x8B, 0x45, 0x00]);
        assert_eq!(at_address(0x8B, 1, rbp, 4), [0x8B, 0x4D, 0x04]);
        assert_eq!(at_address(0x88, 0, r12, 12), [0x41, 0x88, 0x44, 0x24, 0x0C]);
        assert!(answers_a_size(&[0x4D, 0x8B, 0xE8, 0x49, 0xC7, 0x45, 0x00, 0xFF, 0xFF, 0xFF, 0xFF]), "in r13");
        assert_eq!(kept(&[0x4D, 0x8B, 0xF1, 0x49, 0x8B, 0xD9], R9), [r14, rbx]);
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
