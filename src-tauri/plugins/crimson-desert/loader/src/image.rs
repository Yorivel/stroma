//! A 64-bit exe as Windows maps it, searched for functions: the running game's, or (in the tests) one laid out from
//! its file. Every offset is an RVA: a position in the mapped image.

use std::ops::Range;

use memchr::memmem;

/// A mapped exe.
pub struct Image<'a> {
    bytes: &'a [u8],
    /// Where the pointers in it count from (where it is loaded; its preferred base, for one laid out from its file).
    base: u64,
    /// The readable parts that hold code, and those that don't.
    code: Vec<Range<usize>>,
    data: Vec<Range<usize>>,
    /// The function table (`RUNTIME_FUNCTION`s, 12 bytes each, by address).
    functions: Range<usize>,
}

const EXECUTE: u32 = 0x2000_0000;

impl<'a> Image<'a> {
    /// Reads the headers of `bytes` (the whole mapped image). `readable` gives the parts of a section that can be read.
    pub fn new(bytes: &'a [u8], base: u64, readable: impl Fn(Range<usize>) -> Vec<Range<usize>>) -> Option<Self> {
        let nt = read_u32(bytes, 0x3C)? as usize;
        let sections = usize::from(read_u16(bytes, nt + 6)?);
        let optional = nt + 24;
        let first = optional + usize::from(read_u16(bytes, nt + 20)?);
        let mut image = Self { bytes, base, code: Vec::new(), data: Vec::new(), functions: 0..0 };
        for at in (0..sections).map(|i| first + i * 40) {
            let (size, start) = (read_u32(bytes, at + 8)? as usize, read_u32(bytes, at + 12)? as usize);
            let parts = readable(start..(start + size).min(bytes.len()));
            if read_u32(bytes, at + 36)? & EXECUTE == 0 {
                image.data.extend(parts);
            } else {
                image.code.extend(parts);
            }
        }
        // (the data directories start 112 bytes into PE32+'s optional header, 8 bytes each; the fourth: functions)
        let (start, size) = (read_u32(bytes, optional + 136)? as usize, read_u32(bytes, optional + 140)? as usize);
        image.functions = start..start + size;
        image.is_readable(&image.functions).then_some(image)
    }

    fn is_readable(&self, range: &Range<usize>) -> bool {
        self.code.iter().chain(&self.data).any(|r| r.start <= range.start && range.end <= r.end)
    }

    /// `length` bytes at `at`, when they can be read.
    pub fn get(&self, at: usize, length: usize) -> Option<&'a [u8]> {
        let range = at..at.checked_add(length)?;
        if self.is_readable(&range) {
            self.bytes.get(range)
        } else {
            None
        }
    }

    /// The RVA the pointer at `at` points to, when it points into the image.
    pub fn pointer(&self, at: usize) -> Option<usize> {
        let value = u64::from_le_bytes(self.get(at, 8)?.try_into().ok()?);
        usize::try_from(value.checked_sub(self.base)?).ok().filter(|&rva| rva < self.bytes.len())
    }

    /// Where `needle` is in the data.
    pub fn find_data(&self, needle: &[u8]) -> Vec<usize> {
        let finder = memmem::Finder::new(needle);
        let at = |r: &Range<usize>| finder.find_iter(&self.bytes[r.clone()]).map(|i| r.start + i).collect::<Vec<_>>();
        self.data.iter().flat_map(at).collect()
    }

    /// Where the data holds a pointer to `rva` (a vtable's slot).
    pub fn find_pointers(&self, rva: usize) -> Vec<usize> {
        self.find_data(&(self.base + rva as u64).to_le_bytes()).into_iter().filter(|at| at % 8 == 0).collect()
    }

    /// Every instruction `lea reg, [rip + target]`, in the first part of the code that has one.
    pub fn find_lea(&self, target: usize) -> Vec<usize> {
        self.find_code(0x8D, |at| {
            let op = self.get(at.checked_sub(1)?, 7)?;
            (op[0] & 0xFB == 0x48 && op[2] & 0xC7 == 5 && self.target(at + 2) == Some(target)).then_some(at - 1)
        })
    }

    /// Every `call target`, in the first part of the code that has one.
    pub fn find_calls(&self, target: usize) -> Vec<usize> {
        self.find_code(0xE8, |at| (self.target(at + 1) == Some(target)).then_some(at))
    }

    /// What `found` makes of each byte `byte` of the code, in the first part where it makes something.
    fn find_code(&self, byte: u8, found: impl Fn(usize) -> Option<usize>) -> Vec<usize> {
        self.code
            .iter()
            .map(|r| memchr::memchr_iter(byte, &self.bytes[r.clone()]).filter_map(|i| found(r.start + i)).collect())
            .find(|all: &Vec<usize>| !all.is_empty())
            .unwrap_or_default()
    }

    /// Where the 32-bit relative address at `at` (an instruction's last 4 bytes) leads.
    pub fn target(&self, at: usize) -> Option<usize> {
        let relative = i32::from_le_bytes(self.get(at, 4)?.try_into().ok()?);
        (at + 4).checked_add_signed(isize::try_from(relative).ok()?).filter(|&t| t < self.bytes.len())
    }

    /// The function `at` is in: where it starts and ends (a split function's main part).
    pub fn function(&self, at: usize) -> Option<Range<usize>> {
        let entry = |offset: usize, i: usize| read_u32(self.bytes, offset + i * 4).map(|v| v as usize);
        let (mut low, mut high) = (0, self.functions.len() / 12);
        while low < high {
            let mid = low + (high - low) / 2;
            if entry(self.functions.start + mid * 12, 0)? <= at {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        let mut offset = self.functions.start + low.checked_sub(1)? * 12;
        if entry(offset, 1)? <= at {
            return None;
        }
        loop {
            let (start, end, unwind) = (entry(offset, 0)?, entry(offset, 1)?, entry(offset, 2)?);
            let info = self.get(unwind, 4)?;
            // (UNW_FLAG_CHAININFO: the function's main part is named after the unwind codes, an even number of them)
            if (info[0] >> 3) & 4 == 0 {
                return Some(start..end);
            }
            offset = unwind + 4 + usize::from(info[2]).next_multiple_of(2) * 2;
        }
    }
}

fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}
