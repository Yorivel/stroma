//! The game's exe as a source of facts: its code and data, its functions, and the messages that name the fields of its
//! data tables. It is only read (and [`run`] plays parts of its code through); nothing of it is started or changed.

pub mod run;

use std::collections::HashMap;
use std::path::Path;

use memchr::memmem;
use stroma_game_api::{io, Error, Result};

/// What stands between a class and its field in the messages ("X의 _y를 읽어들이는데 실패했다": reading _y of X failed).
const OF: &str = "의 _";
/// What every such message says after the field.
const READING: &str = "읽어들이는데";
/// An exception entry's unwind data says with this flag that it is a further part of another function.
const CHAINED: u8 = 4;

#[derive(Debug, Clone, Copy)]
struct Section {
    /// Its place in memory.
    start: u64,
    size: u64,
    /// Its place in the file.
    raw: usize,
    raw_size: usize,
    code: bool,
}

/// A field of one of the game's classes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Field {
    /// The class, e.g. `InventoryMoveData`.
    pub class: String,
    /// The field with its underscore, e.g. `_keyGuideText`.
    pub name: String,
}

/// The game's exe. Addresses are the ones it is made for (those in its data).
pub struct Exe {
    /// Where it is in memory.
    base: u64,
    bytes: Vec<u8>,
    sections: Vec<Section>,
    /// The functions' parts, by start: their end, and where their unwind data is (all from the image's start).
    functions: Vec<[u32; 3]>,
    /// The fields' messages, by address.
    messages: HashMap<u64, Field>,
}

impl Exe {
    /// Reads it.
    ///
    /// # Errors
    /// It can't be read, or isn't an exe this version knows.
    pub fn read(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).map_err(io("read", path))?;
        Self::parse(bytes).ok_or_else(|| Error::Refused {
            what: "Game file",
            name: path.display().to_string(),
            reason: "it isn't laid out in the way this version of Stroma knows (a game update?)".into(),
        })
    }

    fn parse(bytes: Vec<u8>) -> Option<Self> {
        let u16_at = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
        let u32_at = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        let pe = u32_at(0x3C)? as usize;
        if !bytes.starts_with(b"MZ") || bytes.get(pe..pe + 4)? != b"PE\0\0" || u16_at(pe + 24)? != 0x20B {
            return None;
        }
        let table = pe + 24 + usize::from(u16_at(pe + 20)?);
        let base = u64::from(u32_at(pe + 24 + 24)?) | u64::from(u32_at(pe + 24 + 28)?) << 32;
        let sections = (0..usize::from(u16_at(pe + 6)?))
            .map(|i| {
                let at = table + i * 40;
                Some(Section {
                    size: u32_at(at + 8)?.into(),
                    start: base + u64::from(u32_at(at + 12)?),
                    raw_size: u32_at(at + 16)? as usize,
                    raw: u32_at(at + 20)? as usize,
                    code: u32_at(at + 36)? & 0x2000_0000 != 0,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let exceptions = pe + 24 + 112 + 3 * 8;
        let (start, size) = (u32_at(exceptions)?, u32_at(exceptions + 4)?);
        let mut exe = Self { base, bytes, sections, functions: Vec::new(), messages: HashMap::new() };
        let entries = exe.at(base + u64::from(start), size as usize)?.as_chunks::<4>().0.as_chunks::<3>().0;
        exe.functions = entries.iter().map(|e| e.map(u32::from_le_bytes)).collect();
        exe.messages = exe.find_messages();
        Some(exe)
    }

    /// The `len` bytes at `address`, when the file has them.
    pub fn at(&self, address: u64, len: usize) -> Option<&[u8]> {
        self.from(address)?.get(..len)
    }

    /// The bytes from `address` to its section's end.
    pub fn from(&self, address: u64) -> Option<&[u8]> {
        let section = self.sections.iter().find(|s| (s.start..s.start + s.size).contains(&address))?;
        let into = usize::try_from(address - section.start).ok()?;
        self.raw(section).get(into..)
    }

    /// Whether code is at `address`.
    fn is_code(&self, address: u64) -> bool {
        self.sections.iter().any(|s| s.code && (s.start..s.start + s.size).contains(&address))
    }

    /// The name of the Windows function a call goes to, `target` being what the file has in its import table.
    fn import(&self, target: u64) -> Option<&[u8]> {
        // (until Windows fills the table in, it says where the names are: a number for old linkers, then the name)
        let name = self.from(self.base.checked_add(target).filter(|_| target >> 32 == 0 && target != 0)? + 2)?;
        Some(&name[..name.iter().take(64).position(|b| *b == 0)?])
    }

    fn raw(&self, section: &Section) -> &[u8] {
        self.bytes.get(section.raw..section.raw + section.raw_size).unwrap_or_default()
    }

    fn find_messages(&self) -> HashMap<u64, Field> {
        let word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
        let mut found = HashMap::new();
        for section in self.sections.iter().filter(|s| !s.code) {
            let raw = self.raw(section);
            for of in memmem::find_iter(raw, OF.as_bytes()) {
                let start = raw[..of].iter().rposition(|b| !word(b)).map_or(0, |at| at + 1);
                let name = of + OF.len() - 1;
                let end = raw[name..].iter().position(|b| !word(b)).map_or(raw.len(), |n| name + n);
                let rest = &raw[end..raw.len().min(end + 48)];
                let opens = start == 0 || raw[start - 1] == 0;
                if !opens || start == of || memmem::find(rest, READING.as_bytes()).is_none() {
                    continue;
                }
                let text = |part: &[u8]| String::from_utf8_lossy(part).into_owned();
                let field = Field { class: text(&raw[start..of]), name: text(&raw[name..end]) };
                found.insert(section.start + start as u64, field);
            }
        }
        found
    }

    /// The field whose message is at `address`.
    pub fn message(&self, address: u64) -> Option<&Field> {
        self.messages.get(&address)
    }

    /// The start of the function `address` is in.
    fn function(&self, address: u64) -> Option<u64> {
        let within = |address: u32| {
            let next = self.functions.partition_point(|f| f[0] <= address);
            self.functions.get(next.checked_sub(1)?).filter(|f| address < f[1])
        };
        let mut part = within(u32::try_from(address.checked_sub(self.base)?).ok()?)?;
        loop {
            let unwind = self.at(self.base + u64::from(part[2]), 4)?;
            if unwind[0] >> 3 & CHAINED == 0 {
                return Some(self.base + u64::from(part[0]));
            }
            let codes = u64::from(unwind[2].next_multiple_of(2));
            let main = self.at(self.base + u64::from(part[2]) + 4 + codes * 2, 4)?;
            part = within(u32::from_le_bytes(main.try_into().ok()?))?;
        }
    }

    /// The functions that read a record of a data table, with the class each is for: those that load the message of its
    /// `_staticInfoIndex`, which every record has.
    pub fn record_readers(&self) -> Vec<(String, u64)> {
        let wanted: HashMap<u64, &str> = self
            .messages
            .iter()
            .filter(|(_, f)| f.name == "_staticInfoIndex")
            .map(|(&at, f)| (at, f.class.as_str()))
            .collect();
        let mut found = Vec::new();
        for section in self.sections.iter().filter(|s| s.code) {
            let raw = self.raw(section);
            // (lea r64, [rip + x]: 48 or 4C, 8D, a register's bits between 00 and 101)
            for at in memchr::memchr_iter(0x8D, raw) {
                let (Some(before), Some(rest)) = (at.checked_sub(1), raw.get(at + 1..at + 6)) else { continue };
                if ![0x48, 0x4C].contains(&raw[before]) || rest[0] & 0xC7 != 5 {
                    continue;
                }
                let next = section.start + at as u64 + 6;
                let by = i32::from_le_bytes([rest[1], rest[2], rest[3], rest[4]]);
                if let Some(class) = wanted.get(&next.wrapping_add_signed(by.into())) {
                    found.extend(self.function(next - 7).map(|f| ((*class).to_owned(), f)));
                }
            }
        }
        found.sort();
        found.dedup();
        found
    }
}
