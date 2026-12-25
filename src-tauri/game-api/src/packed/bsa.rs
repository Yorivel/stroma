//! The archives of Bethesda's games (`.bsa`, Skyrim): a header, the folders with their files (hashes, sizes, places), the
//! files' names, then the files, each as it is or compressed, some with their path before them. Version 105 (Skyrim
//! Special Edition) compresses with LZ4's frames; the older ones, which that game reads too, with zlib: those are only
//! compared as they are stored.

use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom};
use std::path::Path;

use super::{Contents, Packed, Piece, Way};

const HEADER: usize = 36;
/// The archive's flags: names of folders and of files are there; files are compressed unless they say otherwise; each
/// file has its path before it.
const FOLDER_NAMES: u32 = 1;
const FILE_NAMES: u32 = 2;
const COMPRESSED: u32 = 4;
const PATHS_WITH_FILES: u32 = 0x100;
/// In a file's size: the other way than the archive's flag says.
const OTHER_WAY: u32 = 1 << 30;
/// The first version with LZ4.
const LZ4: u32 = 105;
/// The most an index may have, against a broken file.
const MOST: u64 = 256 << 20;
/// The most a file in it may be.
const LARGEST: u32 = 1 << 30;

/// What the archive at `path` holds, by its files' paths (lower case, as the game compares them).
pub fn read(path: &Path) -> Result<Contents> {
    let mut file = File::open(path)?;
    let mut header = [0; HEADER];
    file.read_exact(&mut header)?;
    if &header[..4] != b"BSA\0" {
        return Err(broken("it isn't an archive of Bethesda's"));
    }
    let field = |at: usize| u32::from_le_bytes(std::array::from_fn(|i| header[at + i]));
    let (version, flags, folders, count) = (field(4), field(12), field(16), field(20));
    if !(103..=LZ4).contains(&version) || flags & (FOLDER_NAMES | FILE_NAMES) != FOLDER_NAMES | FILE_NAMES {
        return Err(broken("its version isn't known, or it has no names"));
    }
    let folder_size: u64 = if version >= LZ4 { 24 } else { 16 };
    // (the folders; each one's name, with its length and an end, and its files; then all the files' names)
    let size =
        u64::from(folders) * (folder_size + 1) + u64::from(field(24)) + u64::from(count) * 16 + u64::from(field(28));
    if size > MOST {
        return Err(broken("its index is larger than it can be"));
    }
    file.seek(SeekFrom::Start(u64::from(field(8))))?;
    let mut index = Vec::new();
    file.take(size).read_to_end(&mut index)?;
    let mut index = Bytes(&index);
    let mut counts = Vec::new();
    for _ in 0..folders {
        index.take(8)?;
        counts.push(index.number()?);
        index.take(if version >= LZ4 { 12 } else { 4 })?;
    }
    let mut entries = Vec::new();
    for files in counts {
        let length = index.take(1)?[0];
        let folder = text(index.take(usize::from(length))?);
        for _ in 0..files {
            index.take(8)?;
            entries.push((folder.clone(), index.number()?, index.number()?));
        }
    }
    let mut contents = Contents::default();
    for (folder, size, at) in entries {
        let end = index.0.iter().position(|&b| b == 0).ok_or_else(|| broken("its names are cut short"))?;
        let name = text(index.take(end + 1)?);
        let path = if folder.is_empty() || folder == "." { name } else { format!("{folder}\\{name}") };
        let compressed = (flags & COMPRESSED != 0) != (size & OTHER_WAY != 0);
        let way = Way::Bsa { compressed, lz4: version >= LZ4, path_first: flags & PATHS_WITH_FILES != 0 };
        let piece = Piece { at: u64::from(at), size: size & !OTHER_WAY, unpacked: 0, way };
        contents.files.push(Packed { hash: super::hash(&path), pieces: vec![piece] });
        contents.names.push(path);
    }
    Ok(contents)
}

/// Whether two files have the same content, each in an archive or loose.
pub fn same((a, x): (&Path, &Piece), (b, y): (&Path, &Piece)) -> Result<bool> {
    let (mut a, mut b) = (Stored::open(a, x)?, Stored::open(b, y)?);
    if a.unpacked != b.unpacked {
        return Ok(false);
    }
    let (packed_a, packed_b) = (a.bytes()?, b.bytes()?);
    if (a.compressed, a.lz4) == (b.compressed, b.lz4) && packed_a == packed_b {
        return Ok(true);
    }
    // (one that isn't compressed on either side would have been the same by now)
    Ok((a.compressed || b.compressed) && a.content(packed_a)? == b.content(packed_b)?)
}

/// A file as it lies in an archive (or by itself), at the start of its bytes.
struct Stored {
    file: File,
    left: u32,
    unpacked: u32,
    compressed: bool,
    lz4: bool,
}

impl Stored {
    fn open(path: &Path, piece: &Piece) -> Result<Self> {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(piece.at))?;
        let (compressed, lz4, path_first) = match piece.way {
            Way::Bsa { compressed, lz4, path_first } => (compressed, lz4, path_first),
            Way::Plain => (false, false, false),
        };
        let mut left = piece.size;
        let short = || broken("a file in it is cut short");
        if path_first {
            let mut length = [0];
            file.read_exact(&mut length)?;
            file.seek_relative(i64::from(length[0]))?;
            left = left.checked_sub(1 + u32::from(length[0])).ok_or_else(short)?;
        }
        let mut unpacked = left;
        if compressed {
            let mut size = [0; 4];
            file.read_exact(&mut size)?;
            left = left.checked_sub(4).ok_or_else(short)?;
            unpacked = u32::from_le_bytes(size);
        }
        if left > LARGEST || unpacked > LARGEST {
            return Err(broken("a file in it is larger than it can be"));
        }
        Ok(Self { file, left, unpacked, compressed, lz4 })
    }

    fn bytes(&mut self) -> Result<Vec<u8>> {
        let mut bytes = vec![0; self.left as usize];
        self.file.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn content(&self, stored: Vec<u8>) -> Result<Vec<u8>> {
        if !self.compressed {
            return Ok(stored);
        }
        if !self.lz4 {
            return Err(broken("an older version's compression"));
        }
        let mut content = Vec::new();
        // (one byte more than it says is enough to know it is wrong)
        lz4_flex::frame::FrameDecoder::new(&stored[..]).take(u64::from(self.unpacked) + 1).read_to_end(&mut content)?;
        if content.len() != self.unpacked as usize {
            return Err(broken("a file in it is damaged"));
        }
        Ok(content)
    }
}

/// What is left of an index.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or_else(|| broken("its index is cut short"))?;
        self.0 = rest;
        Ok(taken)
    }

    fn number(&mut self) -> Result<u32> {
        self.take(4).map(|b| u32::from_le_bytes(std::array::from_fn(|i| b[i])))
    }
}

/// A name of the index: to its end, lower case, one way of writing `\`.
fn text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).to_lowercase().replace('/', "\\")
}

fn broken(why: &str) -> Error {
    Error::new(ErrorKind::InvalidData, why)
}

/// An archive (version 105) with these files (path, content, compressed), their paths before them when `paths`; for tests.
#[cfg(test)]
pub fn write(at: &Path, files: &[(&str, &[u8], bool)], paths: bool) {
    use std::io::Write;
    let number = |n: usize| u32::try_from(n).unwrap().to_le_bytes();
    let split = |p: &str| p.rsplit_once('\\').map(|(a, b)| (a.to_owned(), b.to_owned())).unwrap();
    // (a folder for each file: a folder may come twice)
    let folder_names: usize = files.iter().map(|(p, ..)| split(p).0.len() + 1).sum();
    let names: Vec<u8> = files.iter().flat_map(|(p, ..)| [split(p).1.as_bytes(), b"\0"].concat()).collect();
    let index = files.len() * (24 + 1 + 16) + folder_names + names.len();
    let (mut folders, mut blocks, mut data) = (Vec::new(), Vec::new(), Vec::new());
    for (path, content, compressed) in files {
        let mut stored = Vec::new();
        if paths {
            stored.push(u8::try_from(path.len()).unwrap());
            stored.extend(path.as_bytes());
        }
        if *compressed {
            stored.extend(number(content.len()));
            let mut packed = lz4_flex::frame::FrameEncoder::new(Vec::new());
            packed.write_all(content).unwrap();
            stored.extend(packed.finish().unwrap());
        } else {
            stored.extend(*content);
        }
        folders.extend([&[0; 8][..], &number(1), &[0; 12]].concat());
        let folder = split(path).0;
        blocks.push(u8::try_from(folder.len() + 1).unwrap());
        blocks.extend(folder.as_bytes());
        blocks.push(0);
        let size = stored.len() | if *compressed { OTHER_WAY as usize } else { 0 };
        blocks.extend([&[0; 8][..], &number(size), &number(HEADER + index + data.len())].concat());
        data.extend(stored);
    }
    let flags = FOLDER_NAMES | FILE_NAMES | if paths { PATHS_WITH_FILES } else { 0 };
    let mut all = b"BSA\0".to_vec();
    for n in [105, HEADER, flags as usize, files.len(), files.len(), folder_names, names.len(), 0] {
        all.extend(number(n));
    }
    all.extend([folders, blocks, names, data].concat());
    std::fs::write(at, all).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_archive_tells_its_files_and_whether_two_are_the_same() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("a.bsa"), tmp.path().join("b.bsa"));
        write(&a, &[("Meshes\\Cat.nif", b"cat cat cat", true), ("scripts\\dog.pex", b"dog", false)], true);
        write(&b, &[("meshes\\cat.nif", b"cat cat cat", false), ("scripts\\dog.pex", b"god", false)], false);
        let (in_a, in_b) = (read(&a).unwrap(), read(&b).unwrap());
        assert_eq!(in_a.names, ["meshes\\cat.nif", "scripts\\dog.pex"]);
        assert_eq!((in_a.files[0].hash, in_a.files[1].hash), (in_b.files[0].hash, in_b.files[1].hash));
        let is_same = |i: usize| same((&a, &in_a.files[i].pieces[0]), (&b, &in_b.files[i].pieces[0])).unwrap();
        assert!(is_same(0), "compressed or not");
        assert!(!is_same(1));
        let loose = tmp.path().join("cat.nif");
        std::fs::write(&loose, "cat cat cat").unwrap();
        let piece = Piece { at: 0, size: 11, unpacked: 11, way: Way::Plain };
        assert!(same((&a, &in_a.files[0].pieces[0]), (&loose, &piece)).unwrap());
    }

    #[test]
    fn a_broken_archive_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.bsa");
        write(&path, &[("meshes\\cat.nif", b"cat", true)], false);
        let whole = std::fs::read(&path).unwrap();
        for cut in [3, 30, HEADER + 10, HEADER + 30, HEADER + 50] {
            std::fs::write(&path, &whole[..cut]).unwrap();
            assert!(read(&path).is_err(), "{cut}");
        }
        // (its counts say more than there is)
        let mut many = whole.clone();
        many[16..24].fill(0xff);
        std::fs::write(&path, many).unwrap();
        assert!(read(&path).is_err());
        std::fs::write(&path, &whole[..whole.len() - 2]).unwrap();
        let cut = read(&path).unwrap();
        assert!(same((&path, &cut.files[0].pieces[0]), (&path, &cut.files[0].pieces[0])).is_err());
    }

    /// Set `STROMA_BSA` to a folder of real archives: they are read, and how long it takes.
    #[test]
    #[ignore = "needs the game"]
    fn the_installed_games_archives_are_read() {
        let dir = std::env::var("STROMA_BSA").expect("STROMA_BSA names a folder with archives");
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("bsa")) {
                let start = std::time::Instant::now();
                let contents = read(&path).unwrap();
                let took = start.elapsed();
                // (each unpacks to the size it says)
                let step = (contents.files.len() / 40).max(1);
                for file in contents.files.iter().step_by(step) {
                    let mut stored = Stored::open(&path, &file.pieces[0]).unwrap();
                    let bytes = stored.bytes().unwrap();
                    assert_eq!(stored.content(bytes).unwrap().len(), stored.unpacked as usize);
                }
                let name = path.file_name().unwrap().display();
                println!("{name}: {} files in {took:?}, like {}", contents.files.len(), contents.names[0]);
            }
        }
    }
}
