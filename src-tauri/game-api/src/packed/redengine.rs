//! The archives of `REDengine` 4's games (`.archive`, Cyberpunk 2077): a header (`RDAR`), the packed files, and an index of them, each by
//! the 64-bit FNV-1a hash of its path with the pieces it is stored in, each as it is or compressed by Oodle's Kraken.
//! (The index's SHA-1 isn't the content's: mods' tools write one that different contents share.) It has no paths; the tools mods are made
//! with add a list of them behind the header (`LXRS`), as it is or compressed too.

use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom};
use std::path::Path;

use super::{Contents, Packed, Piece};

/// Where the list of paths starts, when the header says there is one.
const PATHS_AT: u64 = 0xAC;
/// A file in the index: its hash, and at 20 and 24 its first piece and the one after its last.
const ENTRY: usize = 56;
/// A piece in the index: where it is, its size there and its size unpacked.
const PIECE: usize = 16;
/// The most an index or a list may say it has, against a broken file.
const MOST: u32 = 256 << 20;

/// What the archive at `path` holds. A list of paths that can't be read only leaves its files without names.
pub fn read(path: &Path) -> Result<Contents> {
    let mut file = File::open(path)?;
    let mut header = [0; 44];
    file.read_exact(&mut header)?;
    if &header[..4] != b"RDAR" {
        return Err(broken("it isn't an archive of REDengine's"));
    }
    let index = block(&mut file, u64::from_le_bytes(array(&header, 8)), u32_at(&header, 16))?;
    let count = if index.len() < 28 { 0 } else { u32_at(&index, 16) as usize };
    let entries = index.get(28..).unwrap_or_default();
    if entries.len() / ENTRY < count {
        return Err(broken("its index is cut short"));
    }
    let pieces: Vec<Piece> = entries[count * ENTRY..]
        .as_chunks::<PIECE>()
        .0
        .iter()
        .map(|p| Piece { at: u64::from_le_bytes(array(p, 0)), size: u32_at(p, 8), unpacked: u32_at(p, 12) })
        .collect();
    let files = entries.as_chunks::<ENTRY>().0.iter().take(count).map(|e| {
        let its = pieces.get(u32_at(e, 20) as usize..u32_at(e, 24) as usize).unwrap_or_default();
        Packed { hash: u64::from_le_bytes(array(e, 0)), pieces: its.to_vec() }
    });
    let files = files.collect();
    let names = match u32_at(&header, 40) {
        0 => Vec::new(),
        size => block(&mut file, PATHS_AT, size).ok().and_then(|list| paths(&list)).unwrap_or_default(),
    };
    Ok(Contents { files, names })
}

/// The hash the index has a path by.
pub fn hash(path: &str) -> u64 {
    path.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, b| (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// A piece as the archive at `path` has it.
pub fn stored(path: &Path, piece: &Piece) -> Result<Vec<u8>> {
    block(&mut File::open(path)?, piece.at, piece.size)
}

/// A piece's content, out of its `stored` bytes.
pub fn unpacked(stored: Vec<u8>, piece: &Piece) -> Result<Vec<u8>> {
    let Some(packed) = stored.strip_prefix(b"KARK").and_then(|rest| rest.get(4..)) else { return Ok(stored) };
    if piece.unpacked > MOST {
        return Err(broken("a file in it is larger than it can be"));
    }
    let mut content = vec![0; piece.unpacked as usize];
    oozextract::Extractor::new()
        .read_from_slice(packed, &mut content)
        .map_err(|_| broken("a file in it is damaged"))?;
    Ok(content)
}

/// The paths of an `LXRS` list: each ends with a zero byte.
fn paths(list: &[u8]) -> Option<Vec<String>> {
    if list.len() < 20 || !list.starts_with(b"SRXL") {
        return None;
    }
    let (size, packed_size, packed) = (u32_at(list, 8), u32_at(list, 12), list.get(20..)?);
    let mut text = packed.to_vec();
    if size != packed_size {
        text = vec![0; usize::try_from(size.min(MOST)).ok()?];
        oozextract::Extractor::new().read_from_slice(packed, &mut text).ok()?;
    }
    Some(text.split(|&b| b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()).collect())
}

fn block(file: &mut File, at: u64, size: u32) -> Result<Vec<u8>> {
    if size > MOST {
        return Err(broken("a part of it is larger than it can be"));
    }
    file.seek(SeekFrom::Start(at))?;
    let mut bytes = vec![0; size as usize];
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn broken(why: &str) -> Error {
    Error::new(ErrorKind::InvalidData, why)
}

/// `N` bytes of `bytes` from `at` on (the callers know they are there).
fn array<const N: usize>(bytes: &[u8], at: usize) -> [u8; N] {
    std::array::from_fn(|i| bytes[at + i])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(array(bytes, at))
}

/// An archive with these files (path, its one byte), the paths listed when `named`; for tests.
#[cfg(test)]
pub fn write(path: &Path, files: &[(&str, u8)], named: bool) {
    let list = files.iter().flat_map(|(p, _)| [p.as_bytes(), b"\0"].concat()).collect::<Vec<u8>>();
    let size = u32::try_from(list.len()).unwrap().to_le_bytes();
    let mut paths = [b"SRXL", &1u32.to_le_bytes()[..], &size, &size, &[0; 4], &list].concat();
    if !named {
        paths.clear();
    }
    let count = u32::try_from(files.len()).unwrap();
    // (the contents lie between the paths and the index)
    let contents = PATHS_AT + paths.len() as u64;
    paths.extend(files.iter().map(|(_, byte)| *byte));
    let mut index = [&[0; 16][..], &count.to_le_bytes(), &[0; 8]].concat();
    for (i, (p, _)) in (0u32..).zip(files) {
        let its = [i.to_le_bytes(), (i + 1).to_le_bytes()].concat();
        index.extend([&hash(p).to_le_bytes()[..], &[0; 12], &its, &[0; 28]].concat());
    }
    for (at, _) in (contents..).zip(files) {
        index.extend([&at.to_le_bytes()[..], &1u32.to_le_bytes(), &1u32.to_le_bytes()].concat());
    }
    let at = PATHS_AT + paths.len() as u64;
    let mut all = [b"RDAR", &12u32.to_le_bytes()[..], &at.to_le_bytes()].concat();
    all.extend(u32::try_from(index.len()).unwrap().to_le_bytes());
    all.resize(40, 0);
    all.extend(u32::try_from(paths.len() - files.len()).unwrap().to_le_bytes());
    all.resize(usize::try_from(PATHS_AT).unwrap(), 0);
    all.extend(paths);
    all.extend(index);
    std::fs::write(path, all).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_archive_tells_its_files_and_their_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.archive");
        write(&path, &[("base\\cat.mesh", 7)], true);
        let read_back = read(&path).unwrap();
        let [cat] = &read_back.files[..] else { panic!() };
        assert_eq!((cat.hash, cat.pieces.len()), (hash("base\\cat.mesh"), 1));
        assert_eq!(stored(&path, &cat.pieces[0]).unwrap(), [7]);
        assert_eq!(read_back.names, ["base\\cat.mesh"]);
        write(&path, &[("base\\cat.mesh", 7)], false);
        assert_eq!(read(&path).unwrap().names.len(), 0);
        std::fs::write(&path, "RDAR, but not really: the rest of it is only some text").unwrap();
        assert!(read(&path).is_err());
    }
}
