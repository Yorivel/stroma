//! What the file of a Windows program (an exe or a DLL) says about itself, read without loading it: only its head and import
//! table, as games' exes are large.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

/// Where the head's fields are, from its signature on: a 4-byte signature, a 20-byte file header, then the optional header.
const OPTIONAL: u64 = 24;
/// More DLLs or sections than any program has: the file is damaged.
const MANY: usize = 4096;

struct Image {
    file: File,
    head: u64,
}

impl Image {
    fn open(path: &Path) -> io::Result<Self> {
        let mut image = Self { file: File::open(path)?, head: 0 };
        let is_program = image.read::<2>(0)? == *b"MZ";
        image.head = u64::from(image.u32(0x3C)?);
        if is_program && image.read(image.head)? == *b"PE\0\0" {
            Ok(image)
        } else {
            Err(io::Error::other("not a Windows program"))
        }
    }

    fn read<const N: usize>(&mut self, at: u64) -> io::Result<[u8; N]> {
        let mut bytes = [0; N];
        self.file.seek(SeekFrom::Start(at))?;
        self.file.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn u32(&mut self, at: u64) -> io::Result<u32> {
        self.read(at).map(u32::from_le_bytes)
    }

    fn u16(&mut self, at: u64) -> io::Result<u16> {
        self.read(at).map(u16::from_le_bytes)
    }

    /// The text at `at`, up to its NUL.
    fn name(&mut self, at: u64) -> io::Result<String> {
        let mut bytes = Vec::new();
        self.file.seek(SeekFrom::Start(at))?;
        Read::by_ref(&mut self.file).take(260).read_to_end(&mut bytes)?;
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
    }
}

/// The DLLs that the program at `path` asks Windows for as it starts, as it names them.
///
/// # Errors
/// It can't be read, or isn't a whole Windows program.
pub fn imports(path: &Path) -> io::Result<Vec<String>> {
    let damaged = || io::Error::other("its import table is damaged");
    let mut image = Image::open(path)?;
    let head = image.head;
    // (the data directories start 112 bytes in for PE32+, 96 for PE32; the import table's entry is the second)
    let directories = if image.u16(head + OPTIONAL)? == 0x20B { 112 } else { 96 };
    let table = image.u32(head + OPTIONAL + directories + 8)?;
    if table == 0 {
        return Ok(Vec::new());
    }
    let sections = head + OPTIONAL + u64::from(image.u16(head + 20)?);
    let mut places = Vec::new();
    for i in 0..u64::from(image.u16(head + 6)?) {
        let at = sections + 40 * i;
        places.push((image.u32(at + 12)?, image.u32(at + 16)?, image.u32(at + 20)?));
    }
    // (where something is in the file, from where it is in memory)
    let in_file = |place: u32| {
        let (start, _, raw) = places.iter().find(|(start, size, _)| place >= *start && place - start < *size)?;
        Some(u64::from(place - start) + u64::from(*raw))
    };
    let table = in_file(table).ok_or_else(damaged)?;
    let mut names = Vec::new();
    for i in 0.. {
        let name = image.u32(table + 20 * i + 12)?;
        if name == 0 {
            break;
        }
        if names.len() == MANY {
            return Err(damaged());
        }
        names.push(image.name(in_file(name).ok_or_else(damaged)?)?);
    }
    Ok(names)
}

/// What tells one build of a program from another, as the linker wrote it into its head: when it was made, where it starts, its
/// size in memory and its checksum (what the DLL compares too, `asi.rs`).
///
/// # Errors
/// It can't be read, or isn't a Windows program.
pub fn build(path: &Path) -> io::Result<[u32; 4]> {
    let mut image = Image::open(path)?;
    let at = |field| image.head + field;
    let fields = [at(8), at(OPTIONAL + 16), at(OPTIONAL + 56), at(OPTIONAL + 64)];
    let mut found = [0; 4];
    for (found, at) in found.iter_mut().zip(fields) {
        *found = image.u32(at)?;
    }
    Ok(found)
}

/// The file of a program made at `made` that asks for the DLLs `asks`, for tests: only what this module reads.
#[doc(hidden)]
#[must_use]
pub fn made_up(made: u32, asks: &[&str]) -> Vec<u8> {
    const HEAD: usize = 0x40;
    const SECTION: usize = 0x200;
    const PLACE: usize = 0x1000;
    let mut file = vec![0; SECTION];
    let put = |file: &mut Vec<u8>, at: usize, value: usize| {
        file[at..at + 4].copy_from_slice(&u32::try_from(value).unwrap_or_default().to_le_bytes());
    };
    file[..2].copy_from_slice(b"MZ");
    put(&mut file, 0x3C, HEAD);
    file[HEAD..HEAD + 4].copy_from_slice(b"PE\0\0");
    file[HEAD + 6] = 1; // (one section)
    put(&mut file, HEAD + 8, made as usize);
    file[HEAD + 20] = 240; // (the optional header's size)
    file[HEAD + 24..HEAD + 26].copy_from_slice(&[0x0B, 0x02]);
    put(&mut file, HEAD + 24 + 112 + 8, if asks.is_empty() { 0 } else { PLACE });
    let mut names = vec![0; 20 * (asks.len() + 1)];
    for (i, dll) in asks.iter().enumerate() {
        let name = PLACE + names.len();
        put(&mut names, 20 * i + 12, name);
        names.extend(dll.bytes().chain([0]));
    }
    let section = HEAD + 24 + 240;
    put(&mut file, section + 12, PLACE);
    put(&mut file, section + 16, names.len());
    put(&mut file, section + 20, SECTION);
    file.extend(names);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_tells_what_it_asks_for_and_which_build_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let asks = file("a.exe", &made_up(5, &["DSOUND.dll", "own.dll"]));
        assert_eq!(imports(&asks).unwrap(), ["DSOUND.dll", "own.dll"]);
        assert_eq!(build(&asks).unwrap()[0], 5);
        assert_eq!(imports(&file("b.dll", &made_up(5, &[]))).unwrap(), [""; 0]);
        // (cut short, or something else: an error, never a crash)
        let whole = made_up(5, &["DSOUND.dll"]);
        for bytes in [
            &b""[..],
            b"MZ",
            b"no program at all, but long enough to have a head of its own, were it one.",
            &whole[..0x210],
        ] {
            assert!(imports(&file("c.exe", bytes)).is_err());
        }
    }

    #[cfg(windows)]
    #[test]
    fn this_very_program_is_read() {
        let names = imports(&std::env::current_exe().unwrap()).unwrap();
        assert!(names.iter().any(|name| name.eq_ignore_ascii_case("kernel32.dll")), "{names:?}");
    }
}
