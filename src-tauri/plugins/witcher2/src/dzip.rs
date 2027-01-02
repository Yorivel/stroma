//! The Witcher 2's packages (`.dzip`), as far as Stroma needs them: those with scripts are read and written
//! whole, of the others the list of their files and single ones ([`list`], [`content`]).
//!
//! A header of 32 bytes (`DZIP`, the version, the number of files, a number the packer left, where the table is, a checksum of
//! the table), the files, then the table. A file is packed in blocks of 64 KiB, each by itself with LZF; before them stands where
//! each begins. All numbers are little-endian.
//!
//! Names and scripts are in several code pages and nothing says which, so they are kept byte for byte: in a [`String`] each
//! byte is the character of its number ([`text`], [`bytes`]).

use std::fmt;
use std::hash::{DefaultHasher, Hasher};
use std::io::{self, Read, Seek};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const MAGIC: &[u8; 4] = b"DZIP";
const VERSION: u32 = 2;
const HEADER: usize = 32;
/// How much of a file each of its blocks holds.
const BLOCK: usize = 64 * 1024;
/// The largest file that is read. The game's largest script has 400 KB; a damaged size doesn't take all memory.
const LARGEST: usize = 64 * 1024 * 1024;
/// The longest run of bytes that LZF takes over as they are.
const RUN: usize = 32;
/// What the game's own packages have where a packer leaves its number.
const PACKER: u32 = 0x6462_6267;

/// A file of a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its path (`core\math.ws`), one character for each byte.
    pub name: String,
    /// When it was changed, as Windows counts (steps of 100 ns since 1601).
    pub time: u64,
    /// What is in it.
    pub content: Vec<u8>,
}

/// Why a package can't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Broken {
    /// It doesn't begin as one.
    NoPackage,
    /// It has another version of the format.
    Version(u32),
    /// Something in it lies outside of it, or doesn't unpack to its size.
    Damaged,
}

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NoPackage => write!(f, "it is no package of The Witcher 2"),
            Self::Version(version) => write!(f, "it has version {version} of the format, and only {VERSION} is known"),
            Self::Damaged => write!(f, "it is damaged"),
        }
    }
}

/// `bytes` as text, each byte the character of its number.
pub fn text(bytes: &[u8]) -> String {
    bytes.iter().copied().map(char::from).collect()
}

/// The bytes of a [`text`]; None: it has a character that is no byte.
pub fn bytes(text: &str) -> Option<Vec<u8>> {
    text.chars().map(|c| u8::try_from(c).ok()).collect()
}

/// Reads numbers and parts one after the other.
struct Reader<'a> {
    left: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, left) = self.left.split_at_checked(length)?;
        self.left = left;
        Some(taken)
    }

    fn number<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn u32(&mut self) -> Option<u32> {
        self.number().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Option<u64> {
        self.number().map(u64::from_le_bytes)
    }

    /// A 64-bit number that is a place or a size in memory.
    fn size(&mut self) -> Option<usize> {
        usize::try_from(self.u64()?).ok()
    }
}

/// What `package` says of its table: another packer's, or another set of files, has another one. None: it is no package.
pub fn checksum(package: &[u8]) -> Option<u64> {
    let mut header = Reader { left: package.strip_prefix(MAGIC)? };
    header.take(20)?;
    header.u64()
}

/// [`checksum`] of the package at `path`, of which only the beginning is read.
pub fn checksum_of(path: &Path) -> Option<u64> {
    let mut header = [0; HEADER];
    std::fs::File::open(path).ok()?.read_exact(&mut header).ok()?;
    checksum(&header)
}

/// Where a package has a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Its path, in lowercase.
    pub name: String,
    /// Its size unpacked.
    pub size: u64,
    at: u64,
    packed: u64,
}

/// What the package at `path` lists. Of the rest, which can have gigabytes, nothing is read.
///
/// # Errors
/// It can't be read, or it is no whole package (`InvalidData`).
pub fn list(path: &Path) -> io::Result<Vec<Listed>> {
    /// The game's own, with 30,000 files, has 4 MB.
    const LARGEST_TABLE: u64 = 1 << 28;
    let damaged = || io::Error::new(io::ErrorKind::InvalidData, "it is damaged, or no package of the game's");
    let mut file = std::fs::File::open(path)?;
    let length = file.metadata()?.len();
    let mut header = [0; HEADER];
    if length < HEADER as u64 {
        return Err(damaged());
    }
    file.read_exact(&mut header)?;
    let numbers = header.strip_prefix(MAGIC).map(|left| Reader { left });
    let numbers = numbers.and_then(|mut all| Some((all.u32()?, all.u32()?, all.u32()?, all.u64()?)));
    let (_, count, _, at) = numbers.filter(|all| all.0 == VERSION).ok_or_else(damaged)?;
    let size = length.checked_sub(at).filter(|size| *size <= LARGEST_TABLE).ok_or_else(damaged)?;
    let mut table = Vec::new();
    file.seek(io::SeekFrom::Start(at))?;
    file.take(size).read_to_end(&mut table)?;
    let mut table = Reader { left: &table };
    let mut next = || {
        let name = table.number().map(u16::from_le_bytes).and_then(|length| table.take(length.into()))?;
        let name = text(name.strip_suffix(&[0]).unwrap_or(name)).to_lowercase();
        let (_, size, at, packed) = (table.u64()?, table.u64()?, table.u64()?, table.u64()?);
        (at.checked_add(packed)? <= length).then_some(Listed { name, size, at, packed })
    };
    (0..count).map(|_| next().ok_or_else(damaged)).collect()
}

/// A number for what the file at `path` has in it, or for what the package there has as `packed`: the same one for the same content.
///
/// # Errors
/// It can't be read, or the package is damaged (`InvalidData`).
pub fn content(path: &Path, packed: Option<&Listed>) -> io::Result<u64> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = DefaultHasher::new();
    let Some(Listed { size, at, packed, .. }) = packed else {
        loop {
            let mut block = Vec::new();
            if file.by_ref().take(BLOCK as u64).read_to_end(&mut block)? == 0 {
                return Ok(hasher.finish());
            }
            hasher.write(&block);
        }
    };
    let damaged = || io::Error::from(io::ErrorKind::InvalidData);
    let size = usize::try_from(*size).map_err(|_| damaged())?;
    let mut bytes = Vec::new();
    file.seek(io::SeekFrom::Start(*at))?;
    file.take(*packed).read_to_end(&mut bytes)?;
    each_block(&bytes, size, |block| hasher.write(block)).ok_or_else(damaged)?;
    Ok(hasher.finish())
}

/// `time` as the packages have it; 0: unknown, or before 1601.
pub fn time(time: Option<SystemTime>) -> u64 {
    /// From 1601 to 1970, where Rust counts from.
    const BEFORE: u64 = 11_644_473_600;
    let since = time.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |since| (since.as_secs() + BEFORE) * 10_000_000 + u64::from(since.subsec_nanos()) / 100)
}

/// The files of `package` whose name is `wanted`, in its order.
///
/// # Errors
/// It is none, or a part of it can't be read.
pub fn read(package: &[u8], wanted: impl Fn(&str) -> bool) -> Result<Vec<Entry>, Broken> {
    if !package.starts_with(MAGIC) {
        return Err(Broken::NoPackage);
    }
    let mut header = Reader { left: &package[MAGIC.len()..] };
    let version = header.u32().ok_or(Broken::Damaged)?;
    if version != VERSION {
        return Err(Broken::Version(version));
    }
    files(package, header, wanted).ok_or(Broken::Damaged)
}

fn files(package: &[u8], mut header: Reader, wanted: impl Fn(&str) -> bool) -> Option<Vec<Entry>> {
    let (count, _packer, table) = (header.u32()?, header.u32()?, header.size()?);
    let mut table = Reader { left: package.get(table..)? };
    let mut found = Vec::new();
    for _ in 0..count {
        let length = table.number().map(u16::from_le_bytes)?;
        let name = table.take(length.into())?;
        let name = text(name.strip_suffix(&[0]).unwrap_or(name));
        let (time, size, at, packed) = (table.u64()?, table.size()?, table.size()?, table.size()?);
        if wanted(&name) {
            let content = unpacked(package.get(at..at.checked_add(packed)?)?, size)?;
            found.push(Entry { name, time, content });
        }
    }
    Some(found)
}

/// The file of `size` bytes that `packed` is.
fn unpacked(packed: &[u8], size: usize) -> Option<Vec<u8>> {
    if size > LARGEST {
        return None;
    }
    let mut content = Vec::new();
    each_block(packed, size, |block| content.extend_from_slice(block))?;
    Some(content)
}

/// Unpacks the file of `size` bytes that `packed` is, one block after the other.
fn each_block(packed: &[u8], size: usize, mut with: impl FnMut(&[u8])) -> Option<()> {
    let mut places = Reader { left: packed };
    let starts = (0..size.div_ceil(BLOCK)).map(|_| places.u32().and_then(|at| usize::try_from(at).ok()));
    let starts = starts.collect::<Option<Vec<usize>>>()?;
    let mut block = Vec::with_capacity(BLOCK);
    for (number, &start) in starts.iter().enumerate() {
        let end = starts.get(number + 1).copied().unwrap_or(packed.len());
        block.clear();
        unpack_block(packed.get(start..end)?, BLOCK.min(size - number * BLOCK), &mut block)?;
        with(&block);
    }
    Some(())
}

/// Unpacks a block of LZF, which has to give `size` bytes, behind what is in `content`. It only refers to bytes of its own.
fn unpack_block(block: &[u8], size: usize, content: &mut Vec<u8>) -> Option<()> {
    let begin = content.len();
    let mut block = Reader { left: block };
    while content.len() - begin < size {
        let control = usize::from(block.number::<1>()?[0]);
        if control < RUN {
            content.extend_from_slice(block.take(control + 1)?);
            continue;
        }
        let mut length = control >> 5;
        if length == 7 {
            length += usize::from(block.number::<1>()?[0]);
        }
        let back = ((control & 0x1f) << 8) + usize::from(block.number::<1>()?[0]) + 1;
        let from = content.len().checked_sub(back).filter(|from| *from >= begin)?;
        // (byte by byte: what is copied may reach into what the copy itself makes)
        for at in from..from + length + 2 {
            content.push(content[at]);
        }
    }
    (content.len() - begin == size).then_some(())
}

/// A package of `files`, which the game reads like its own; None: a name isn't made of bytes, or something is too large for the
/// format. The files aren't made smaller: the game reads them once at its start.
pub fn write(files: &[Entry]) -> Option<Vec<u8>> {
    let mut package = vec![0; HEADER];
    let mut table = Vec::new();
    let mut checksum = Checksum::new();
    for Entry { name, time, content } in files {
        let at = package.len();
        pack(content, &mut package)?;
        let numbers = [*time, number(content.len())?, number(at)?, number(package.len() - at)?];
        let name = bytes(name)?;
        checksum.file(&name, numbers)?;
        table.extend(u16::try_from(name.len() + 1).ok()?.to_le_bytes());
        table.extend(name);
        table.push(0);
        table.extend(numbers.iter().flat_map(|number| number.to_le_bytes()));
    }
    let mut header = MAGIC.to_vec();
    for number in [VERSION, u32::try_from(files.len()).ok()?, PACKER] {
        header.extend(number.to_le_bytes());
    }
    header.extend(number(package.len())?.to_le_bytes());
    header.extend(checksum.0.to_le_bytes());
    package[..HEADER].copy_from_slice(&header);
    package.extend(table);
    Some(package)
}

fn number(size: usize) -> Option<u64> {
    u64::try_from(size).ok()
}

/// Puts `content` behind `package`, in blocks.
fn pack(content: &[u8], package: &mut Vec<u8>) -> Option<()> {
    let blocks: Vec<Vec<u8>> = content.chunks(BLOCK).map(pack_block).collect();
    let mut start = blocks.len() * size_of::<u32>();
    for block in &blocks {
        package.extend(u32::try_from(start).ok()?.to_le_bytes());
        start += block.len();
    }
    package.extend(blocks.concat());
    Some(())
}

/// A block of LZF that only has runs of bytes as they are.
fn pack_block(content: &[u8]) -> Vec<u8> {
    let mut block = Vec::with_capacity(content.len() + content.len().div_ceil(RUN));
    for run in content.chunks(RUN) {
        // (a run is at most RUN long)
        block.extend(u8::try_from(run.len() - 1));
        block.extend_from_slice(run);
    }
    block
}

/// The table's checksum: FNV-1a with a start of the game's own, over each name's bytes, then over its length and the file's
/// numbers, each taken as one.
struct Checksum(u64);

impl Checksum {
    const PRIME: u64 = 0x100_0000_01b3;

    fn new() -> Self {
        Self(0xffff_ffff)
    }

    fn add(&mut self, value: u64) {
        self.0 = (self.0 ^ value).wrapping_mul(Self::PRIME);
    }

    fn file(&mut self, name: &[u8], numbers: [u64; 4]) -> Option<()> {
        for byte in name {
            self.add((*byte).into());
        }
        self.add(number(name.len())?);
        for number in numbers {
            self.add(number);
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, content: &[u8]) -> Entry {
        Entry { name: name.into(), time: 130_069_490_180_000_000, content: content.into() }
    }

    #[test]
    fn what_is_written_is_read_again() {
        let long: Vec<u8> = (0..200_000u32).map(|n| (n % 251) as u8).collect();
        let exact = vec![b'x'; BLOCK];
        // (a name and a script in a code page of their own)
        let files = [
            entry(r"core\math.ws", &long),
            entry("empty.ws", b""),
            entry("za\u{bf}.ws", b"\xbf\xff\r\n"),
            entry("b.ws", &exact),
        ];
        let package = write(&files).unwrap();
        assert_eq!(read(&package, |_| true).unwrap(), files);
        assert_eq!(checksum(&package).map(u64::to_le_bytes), package[24..32].try_into().ok());
        assert_eq!(read(&package, |name| name == "empty.ws").unwrap(), files[1..2]);
    }

    #[test]
    fn a_time_is_counted_as_windows_does() {
        let day = UNIX_EPOCH + std::time::Duration::from_hours(24);
        assert_eq!((time(Some(day)), time(None)), (116_445_600_000_000_000, 0));
    }

    #[test]
    fn what_repeats_is_unpacked() {
        let mut content = b"before".to_vec();
        // ("ab" as it is, then eight bytes from two back, then with a length of its own byte)
        let block = [1, b'a', b'b', 6 << 5, 1, 7 << 5, 0, 1];
        unpack_block(&block, 19, &mut content).unwrap();
        assert_eq!(content, b"beforeabababababababababa");
    }

    #[test]
    fn a_block_refers_to_nothing_before_it() {
        assert_eq!(unpack_block(&[0, b'a', 1 << 5, 1], 4, &mut b"before".to_vec()), None);
    }

    #[test]
    fn a_damaged_package_is_told_and_never_panics() {
        assert_eq!(read(b"PK", |_| true), Err(Broken::NoPackage));
        assert_eq!(read(b"DZIP\x03\0\0\0", |_| true), Err(Broken::Version(3)));
        let package = write(&[entry("a.ws", b"function A() {}"), entry("b.ws", &vec![7; 70_000])]).unwrap();
        for length in 0..package.len().min(200) {
            assert!(read(&package[..length], |_| true).is_err(), "cut at {length}");
        }
        assert_eq!(read(&package[..package.len() - 1], |_| true), Err(Broken::Damaged));
        // (any byte of the header and the table, changed)
        let table = package.len() - 2 * (2 + 5 + 32);
        for at in (4..HEADER).chain(table..package.len()) {
            for value in [0, 1, 0x7f, 0xff] {
                let mut other = package.clone();
                other[at] = value;
                let _ = read(&other, |_| true);
            }
        }
    }

    /// With the game's own packages: `STROMA_W2_PACKAGES`, paths with `;` between them.
    #[test]
    #[ignore = "needs the game's files"]
    fn the_games_packages_are_written_as_it_reads_them() {
        for path in std::env::var("STROMA_W2_PACKAGES").unwrap().split(';') {
            let package = std::fs::read(path).unwrap();
            let files = read(&package, |_| true).unwrap();
            println!("{path}: {} files", files.len());
            assert_eq!(read(&write(&files).unwrap(), |_| true).unwrap(), files);
            // (the checksum made here for its table is the one it has)
            let at = Reader { left: &package[16..] }.size().unwrap();
            let (mut table, mut checksum) = (Reader { left: &package[at..] }, Checksum::new());
            for _ in &files {
                let length = table.number().map(u16::from_le_bytes).unwrap();
                let name = table.take(length.into()).unwrap();
                let numbers = [0; 4].map(|_| table.u64().unwrap());
                checksum.file(&name[..name.len() - 1], numbers).unwrap();
            }
            assert_eq!(Some(checksum.0), super::checksum(&package));
        }
    }
}
