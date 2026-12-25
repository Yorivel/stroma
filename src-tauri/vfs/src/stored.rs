//! The index as the hook DLL reads it: one flat buffer, searched where it lies (mapped into the game's process), never
//! turned into objects. Everything is little-endian `u32`s and UTF-16 units; no pointers, so it maps anywhere.
//!
//! ```text
//! header    "STVX", version, file count, folder count, child count, string units     (6 x u32)
//! files     key, source (two strings each: offset and length in units), winning layer (5 x u32 each)
//! folders   key, source (strings; the source empty when the game has the folder),
//!           first child, child count                                                   (6 x u32 each)
//! children  name (a string), flags (bit 0: a folder)                                   (3 x u32 each)
//! strings   UTF-16 units
//! ```
//!
//! Files and folders are sorted by key (the upcased path, [`crate::name::key`]), so a lookup is a binary search;
//! each folder's children are in NTFS's order, as a listing returns them. Which mods lost a path stays in the
//! [`Index`] (the app shows it; the game never needs it).

use crate::index::{Child, Index};
use crate::name;

/// The buffer's first four bytes.
const MAGIC: &[u8; 4] = b"STVX";
/// The layout's version: a reader refuses any other.
pub const VERSION: u32 = 2;
const HEADER: usize = 6 * 4;
const FILE: usize = 5 * 4;
const FOLDER: usize = 6 * 4;
const CHILD: usize = 3 * 4;

/// Why a buffer isn't a stored index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatError {
    /// It doesn't start as one.
    NotAnIndex,
    /// Written by another version of the layout.
    Version(u32),
    /// Shorter than its tables say, or a string or child out of bounds.
    Damaged,
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAnIndex => f.write_str("not a Stroma VFS index"),
            Self::Version(v) => write!(f, "a Stroma VFS index of version {v}, not {VERSION}"),
            Self::Damaged => f.write_str("a damaged Stroma VFS index"),
        }
    }
}

impl std::error::Error for FormatError {}

impl Index {
    /// The index as the hook DLL reads it ([`Stored`]).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut strings: Vec<u16> = Vec::new();
        let mut add = |units: &[u16]| -> [u32; 2] {
            let at = strings.len();
            strings.extend_from_slice(units);
            [count(at), count(units.len())]
        };
        let mut files = Vec::with_capacity(self.files.len() * FILE);
        for (key, provided) in &self.files {
            let source: Vec<u16> = provided.source.to_string_lossy().encode_utf16().collect();
            let fields = [add(key), add(&source)];
            put(&mut files, &[fields[0][0], fields[0][1], fields[1][0], fields[1][1], count(provided.winner)]);
        }
        let (mut folders, mut children) = (Vec::new(), Vec::new());
        let mut child_count = 0usize;
        for (key, dir) in &self.dirs {
            let [at, len] = add(key);
            let source: Vec<u16> =
                dir.source.as_ref().map_or_else(Vec::new, |s| s.to_string_lossy().encode_utf16().collect());
            let [source_at, source_len] = add(&source);
            put(&mut folders, &[at, len, source_at, source_len, count(child_count), count(dir.children.len())]);
            for child in &dir.children {
                let units: Vec<u16> = child.name.encode_utf16().collect();
                let [at, len] = add(&units);
                put(&mut children, &[at, len, u32::from(child.dir)]);
            }
            child_count += dir.children.len();
        }
        let mut out = Vec::with_capacity(HEADER + files.len() + folders.len() + children.len() + strings.len() * 2);
        out.extend_from_slice(MAGIC);
        put(
            &mut out,
            &[VERSION, count(self.files.len()), count(self.dirs.len()), count(child_count), count(strings.len())],
        );
        out.extend(files);
        out.extend(folders);
        out.extend(children);
        out.extend(strings.iter().flat_map(|u| u.to_le_bytes()));
        out
    }
}

/// A stored index, read where it lies.
#[derive(Debug, Clone, Copy)]
pub struct Stored<'a> {
    bytes: &'a [u8],
    files: usize,
    folders: usize,
    strings: usize,
}

/// A path a mod provides, as the stored index answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// The real file to open instead (UTF-16, as the hook passes it on).
    pub source: Vec<u16>,
    /// The winning layer.
    pub layer: u32,
}

impl<'a> Stored<'a> {
    /// Reads the header and checks that every table and string fits: it goes through the whole index, so it is done
    /// once, and what it gives kept (a lookup is a binary search).
    ///
    /// # Errors
    ///
    /// When the buffer isn't an index of this version, or is damaged.
    pub fn new(bytes: &'a [u8]) -> Result<Self, FormatError> {
        if bytes.len() < HEADER || &bytes[..4] != MAGIC {
            return Err(FormatError::NotAnIndex);
        }
        let header = |i: usize| read(bytes, 4 + i * 4) as usize;
        let version = read(bytes, 4);
        if version != VERSION {
            return Err(FormatError::Version(version));
        }
        let (files, folders, children, units) = (header(1), header(2), header(3), header(4));
        let tables = HEADER + files * FILE + folders * FOLDER + children * CHILD;
        if bytes.len() != tables + units * 2 {
            return Err(FormatError::Damaged);
        }
        let stored = Self { bytes, files, folders, strings: tables };
        let strings_fit = (0..files).all(|i| stored.fits(Self::files_at(i), 2))
            && (0..folders).all(|i| {
                let at = stored.folders_at(i);
                stored.fits(at, 2) && read(bytes, at + 16) as usize + read(bytes, at + 20) as usize <= children
            })
            && (0..children).all(|i| stored.fits(stored.children_at(i), 1));
        if strings_fit {
            Ok(stored)
        } else {
            Err(FormatError::Damaged)
        }
    }

    /// What wins `path` (spelt any way), if a mod provides it.
    pub fn file(&self, path: &str) -> Option<Hit> {
        let key = name::key(path);
        let i = self.search(self.files, Self::files_at, &key)?;
        let at = Self::files_at(i);
        Some(Hit { source: self.string(at + 8).collect(), layer: read(self.bytes, at + 16) })
    }

    /// Every path a mod provides, upcased (its key), and what wins it.
    pub fn files(&self) -> impl Iterator<Item = (String, Hit)> + 'a {
        let stored = *self;
        (0..self.files).map(Self::files_at).map(move |at| {
            let path = String::from_utf16_lossy(&stored.string(at).collect::<Vec<_>>());
            (path, Hit { source: stored.string(at + 8).collect(), layer: read(stored.bytes, at + 16) })
        })
    }

    /// Whether a mod adds to folder `path` ([`Self::list`] has a listing of it).
    pub fn has_folder(&self, path: &str) -> bool {
        self.folder(path).is_some()
    }

    /// The merged listing of folder `path`, if a mod adds to it.
    pub fn list(&self, path: &str) -> Option<Vec<Child>> {
        let at = self.folder(path)?;
        let (first, count) = (read(self.bytes, at + 16) as usize, read(self.bytes, at + 20) as usize);
        Some(
            (first..first + count)
                .map(|i| {
                    let at = self.children_at(i);
                    let name = String::from_utf16_lossy(&self.string(at).collect::<Vec<_>>());
                    Child { name, dir: read(self.bytes, at + 8) & 1 == 1 }
                })
                .collect(),
        )
    }

    /// The real folder that stands for folder `path` when only mods have it (`Index::folder_source`).
    pub fn folder_source(&self, path: &str) -> Option<Vec<u16>> {
        let source: Vec<u16> = self.string(self.folder(path)? + 8).collect();
        (!source.is_empty()).then_some(source)
    }

    /// The byte where folder `path`'s row starts, if a mod adds to it.
    fn folder(&self, path: &str) -> Option<usize> {
        let key = name::key(path);
        Some(self.folders_at(self.search(self.folders, |i| self.folders_at(i), &key)?))
    }

    /// The row (of `rows`, each at `row(i)`, its key the string there) whose key is `key`: a binary search.
    fn search(&self, rows: usize, row: impl Fn(usize) -> usize, key: &[u16]) -> Option<usize> {
        let (mut low, mut high) = (0, rows);
        while low < high {
            let mid = low + (high - low) / 2;
            match self.string(row(mid)).cmp(key.iter().copied()) {
                std::cmp::Ordering::Less => low = mid + 1,
                std::cmp::Ordering::Greater => high = mid,
                std::cmp::Ordering::Equal => return Some(mid),
            }
        }
        None
    }

    fn files_at(i: usize) -> usize {
        HEADER + i * FILE
    }

    fn folders_at(&self, i: usize) -> usize {
        HEADER + self.files * FILE + i * FOLDER
    }

    fn children_at(&self, i: usize) -> usize {
        HEADER + self.files * FILE + self.folders * FOLDER + i * CHILD
    }

    /// The string whose offset and length are at byte `at`.
    fn string(&self, at: usize) -> impl Iterator<Item = u16> + 'a {
        let start = self.strings + read(self.bytes, at) as usize * 2;
        let len = read(self.bytes, at + 4) as usize;
        let bytes = self.bytes;
        (0..len).map(move |i| u16::from_le_bytes([bytes[start + i * 2], bytes[start + i * 2 + 1]]))
    }

    /// Whether the `n` strings named from byte `at` on lie inside the strings.
    fn fits(&self, at: usize, n: usize) -> bool {
        let units = (self.bytes.len() - self.strings) / 2;
        (0..n).all(|k| {
            let (start, len) = (read(self.bytes, at + k * 8) as usize, read(self.bytes, at + k * 8 + 4) as usize);
            start.checked_add(len).is_some_and(|end| end <= units)
        })
    }
}

/// The `u32` at byte `at` (the caller has checked it is in bounds).
fn read(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn put(out: &mut Vec<u8>, values: &[u32]) {
    out.extend(values.iter().flat_map(|v| v.to_le_bytes()));
}

/// A count or offset as stored. An index past 4 G entries or string units can't be made: a bug, not a game.
fn count(n: usize) -> u32 {
    u32::try_from(n).expect("an index with fewer than 4 G entries")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::tests::example;

    #[test]
    fn the_stored_index_answers_as_the_index_does() {
        let (tmp, index) = example();
        let bytes = index.to_bytes();
        let stored = Stored::new(&bytes).expect("(it reads back)");
        let hit = stored.file("Textures/Sky.DDS").expect("(a mod provides it)");
        let expected: Vec<u16> =
            tmp.path().join("B").join("TEXTURES\\SKY.DDS").to_string_lossy().encode_utf16().collect();
        assert_eq!(hit, Hit { source: expected, layer: 1 });
        assert_eq!(stored.file("textures\\grass.dds"), None);
        assert_eq!(stored.files().count(), index.files().count());
        assert!(stored.files().all(|(path, hit)| stored.file(&path) == Some(hit)));
        assert_eq!(stored.file("bin64\\loader.ini").map(|h| h.layer), Some(2));
        for dir in ["", "textures", "BIN64"] {
            assert_eq!(stored.list(dir).as_deref(), index.list(dir), "{dir}");
            assert!(stored.has_folder(dir), "{dir}");
            assert_eq!(stored.folder_source(dir), None, "{dir}");
        }
        assert_eq!(stored.list("nowhere"), None);
        assert!(!stored.has_folder("nowhere"));
    }

    #[test]
    fn a_folder_only_mods_have_keeps_its_source() {
        use crate::index::tests::{files, layer};
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        files(&root.join("game"), &["readme.txt"]);
        files(&root.join("A"), &["Maps\\x.map"]);
        let index = Index::compile(&root.join("game"), &[layer(root, "A", "")]).expect("(it compiles)");
        let bytes = index.to_bytes();
        let stored = Stored::new(&bytes).expect("(it reads back)");
        let expected: Vec<u16> = root.join("A").join("Maps").to_string_lossy().encode_utf16().collect();
        assert_eq!(stored.folder_source("MAPS"), Some(expected));
        assert_eq!(stored.folder_source(""), None);
    }

    #[test]
    fn a_damaged_or_foreign_buffer_is_refused() {
        let (_tmp, index) = example();
        let bytes = index.to_bytes();
        assert_eq!(Stored::new(b"nope").err(), Some(FormatError::NotAnIndex));
        assert_eq!(Stored::new(&bytes[..bytes.len() - 2]).err(), Some(FormatError::Damaged));
        let mut other = bytes.clone();
        other[4] = 9;
        assert_eq!(Stored::new(&other).err(), Some(FormatError::Version(9)));
        let mut wild = bytes.clone();
        wild[HEADER..HEADER + 4].copy_from_slice(&u32::MAX.to_le_bytes()); // (the first file's key offset)
        assert_eq!(Stored::new(&wild).err(), Some(FormatError::Damaged));
        assert!(Stored::new(&Index::default().to_bytes()).is_ok(), "(an empty index is fine)");
    }
}
