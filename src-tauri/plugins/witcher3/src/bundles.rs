//! The game's packed files (`.bundle`): which of them several mods have in different versions, and whose the game takes. A
//! bundle's table has each file's path, its size and a checksum of its content, so nothing has to be unpacked.
//!
//! The table's rows are 0x140 bytes in version 3 and 0x130 in version 5 (the Remaster's tools), a path of 0x100 before the
//! numbers. Size and checksum are at 0x114 and 0x138, or at 0x118 and 0x120.
//!
//! Textures and texts have files of their own beside the bundles, compared in the same way ([`crate::caches`]).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use stroma_game_api::packed::{hash, By, Contest, Holder};
use stroma_game_api::ModFile;

use crate::caches;
use crate::order::{self, split};

const MAGIC: &[u8] = b"POTATO70";
const HEADER: usize = 0x20;
const PATH: usize = 0x100;
/// The largest table there can be, against a broken file.
const MOST: u32 = 256 << 20;
/// The largest text file there can be.
const LARGEST: u32 = 64 << 20;
/// What every bundle of version 5 has for itself.
const OWN: &str = "strings.list";

/// A packed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packed {
    /// Its path, lower case.
    pub path: String,
    /// What tells one content of it from another.
    pub version: Version,
    /// What it is shown as, if not by its path.
    pub shown: Option<String>,
    /// Where it is in a bundle.
    pub stored: Option<Stored>,
}

/// Where a packed file is in its bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stored {
    at: u64,
    /// Its size there, and unpacked.
    size: u32,
    unpacked: u32,
    /// How it is compressed.
    way: u32,
}

/// The content of a packed file in the bundle at `path`.
///
/// # Errors
/// It can't be read, or is compressed in a way that isn't known.
pub fn content(path: &Path, stored: Stored) -> Result<Vec<u8>> {
    let broken = |why: String| Error::new(ErrorKind::InvalidData, why);
    if stored.size.max(stored.unpacked) > LARGEST {
        return Err(broken("it is too large".to_owned()));
    }
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(stored.at))?;
    let mut packed = Vec::new();
    file.take(u64::from(stored.size)).read_to_end(&mut packed)?;
    let content = match stored.way {
        0 => packed,
        1 => {
            let mut content = Vec::new();
            let most = u64::from(stored.unpacked) + 1;
            flate2::read::ZlibDecoder::new(&packed[..]).take(most).read_to_end(&mut content)?;
            content
        }
        4 | 5 => lz4_flex::block::decompress(&packed, stored.unpacked as usize).map_err(|e| broken(e.to_string()))?,
        way => return Err(broken(format!("compression {way} isn't known"))),
    };
    if content.len() == stored.unpacked as usize {
        Ok(content)
    } else {
        Err(broken("it has another length than it says".to_owned()))
    }
}

/// What tells one content of a packed file from another: its size and checksum.
pub type Version = (u32, u32);

/// The bundles that have a file, by their places, each with its version.
type Holders = Vec<(usize, Version)>;

/// A bundle as it was when it was read.
type Stamp = (PathBuf, Option<SystemTime>, u64);

/// What the bundles held when they were last read: they are looked at again after every change to the mod list.
static READ: LazyLock<Mutex<HashMap<Stamp, Arc<Vec<Packed>>>>> = LazyLock::new(Mutex::default);

/// What the bundle at `path` holds.
///
/// # Errors
/// It can't be read, or isn't laid out as those known.
pub fn read(path: &Path) -> Result<Vec<Packed>> {
    let broken = || Error::new(ErrorKind::InvalidData, "it isn't a bundle this version of Stroma knows");
    let mut file = File::open(path)?;
    let mut header = [0; HEADER];
    file.read_exact(&mut header)?;
    let number = |bytes: &[u8], at: usize| {
        bytes.get(at..at + 4).and_then(|four| four.try_into().ok()).map_or(0, u32::from_le_bytes)
    };
    let size = number(&header, 0x10);
    // (where a row has a file's place, its size, the size it is stored in, its checksum and its compression)
    let (row, [at, size_at, stored_at, sum_at, way_at]) = match header[0x14] {
        3 => (0x140, [0x11c, 0x114, 0x118, 0x138, 0x13c]),
        5 => (0x130, [0x110, 0x118, 0x11c, 0x120, 0x124]),
        _ => return Err(broken()),
    };
    if !header.starts_with(MAGIC) || size > MOST || !(size as usize).is_multiple_of(row) {
        return Err(broken());
    }
    let mut table = Vec::new();
    file.take(u64::from(size)).read_to_end(&mut table)?;
    if table.len() != size as usize {
        return Err(broken());
    }
    let entry = |row: &[u8]| {
        let path = row[..PATH].split(|&byte| byte == 0).next().unwrap_or_default();
        let path = String::from_utf8_lossy(path).to_lowercase().replace('/', "\\");
        let high = if header[0x14] == 5 { u64::from(number(row, at + 4)) << 32 } else { 0 };
        let stored = Stored {
            at: high | u64::from(number(row, at)),
            size: number(row, stored_at),
            unpacked: number(row, size_at),
            way: number(row, way_at),
        };
        Packed { path, version: (number(row, size_at), number(row, sum_at)), shown: None, stored: Some(stored) }
    };
    Ok(table.chunks_exact(row).map(entry).filter(|file| !file.path.is_empty() && file.path != OWN).collect())
}

/// Reads one kind of packed file.
pub(crate) type Reader = fn(&Path) -> Result<Vec<Packed>>;

/// How the file at `path`, lower case, is read; None: it holds nothing that is compared.
fn reader(path: &str) -> Option<Reader> {
    let name = path.rsplit('\\').next().unwrap_or(path);
    match name {
        "texture.cache" => Some(caches::textures),
        // (each language has the same texts by the same numbers, and a mod brings all of them)
        "en.w3strings" => Some(caches::texts),
        _ if name.ends_with(".bundle") => Some(read),
        _ => None,
    }
}

/// What the packed file at `path` holds; one that is broken holds nothing.
///
/// # Errors
/// It can't be read now: another program may have it.
pub(crate) fn known(path: &Path, reader: Reader) -> Result<Arc<Vec<Packed>>> {
    let facts = std::fs::metadata(path).ok();
    let stamp =
        (path.to_owned(), facts.as_ref().and_then(|facts| facts.modified().ok()), facts.map_or(0, |facts| facts.len()));
    let there = READ.lock().unwrap_or_else(PoisonError::into_inner).get(&stamp).cloned();
    if let Some(there) = there {
        return Ok(there);
    }
    let read = match reader(path) {
        Err(e) if ![ErrorKind::InvalidData, ErrorKind::UnexpectedEof].contains(&e.kind()) => return Err(e),
        read => Arc::new(read.unwrap_or_default()),
    };
    READ.lock().unwrap_or_else(PoisonError::into_inner).insert(stamp, Arc::clone(&read));
    Ok(read)
}

/// The packed files that differ between mods, by their paths; but for the `merged` ones.
pub fn contests(files: &[ModFile], merged: &BTreeSet<String>) -> Vec<Contest> {
    let places: HashMap<String, usize> =
        order::folders(files).iter().enumerate().map(|(at, folder)| (folder.name.to_lowercase(), at)).collect();
    // (each bundle with its folder's place; in one folder, by name)
    let mut bundles = Vec::new();
    for file in files {
        let Some(reader) = reader(&file.path.to_ascii_lowercase()) else { continue };
        let Some((folder, inside)) = split(file.path) else { continue };
        let (Some(&place), Some(copy)) = (places.get(&folder.to_lowercase()), file.copies.last()) else { continue };
        bundles.push((
            place,
            inside.to_lowercase(),
            file.path,
            copy.order,
            known(&copy.source, reader).unwrap_or_default(),
        ));
    }
    bundles.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let mut held: BTreeMap<&str, Holders> = BTreeMap::new();
    for (at, (.., packed)) in bundles.iter().enumerate() {
        for Packed { path, version, .. } in packed.iter().filter(|file| !merged.contains(&file.path)) {
            let by = held.entry(path).or_default();
            match by.last_mut().filter(|(other, _)| bundles[*other].0 == bundles[at].0) {
                // (a texture is in its folder's bundle by its description, in the texture cache as it is seen)
                Some(own) if bundles[at].1.ends_with("texture.cache") => *own = (at, *version),
                Some(_) => {}
                None => by.push((at, *version)),
            }
        }
    }
    let holder = |at: usize| {
        let (_, _, path, order, packed) = &bundles[at];
        Holder { path: (*path).to_owned(), order: *order, files: packed.len(), by: By::Order }
    };
    let contest = |(path, by): (&str, Holders)| {
        let (first, version) = by[0];
        let others: Vec<usize> = by[1..].iter().filter(|one| one.1 != version).map(|one| one.0).collect();
        let differs = others.iter().any(|&at| bundles[at].3 != bundles[first].3);
        // (only texts are shown as something else)
        let shown = || {
            let of = path.starts_with("text ").then(|| bundles[first].4.iter().find(|file| file.path == path));
            of.flatten()?.shown.clone()
        };
        differs.then(|| Contest {
            hash: hash(path),
            name: Some(shown().unwrap_or_else(|| path.to_owned())),
            archives: std::iter::once(first).chain(others).map(holder).collect(),
        })
    };
    let found: Vec<Contest> = held.into_iter().filter_map(contest).collect();
    // (a file's buffers, `a.w2mesh.1.buffer`, are a part of it: told where the file itself isn't)
    let names: HashSet<&str> = found.iter().filter_map(|contest| contest.name.as_deref()).collect();
    let is_part = |contest: &Contest| {
        let base = contest.name.as_deref().and_then(|name| name.strip_suffix(".buffer")?.rsplit_once('.'));
        base.is_some_and(|(base, _)| names.contains(base))
    };
    let keep: Vec<bool> = found.iter().map(|contest| !is_part(contest)).collect();
    found.into_iter().zip(keep).filter_map(|(contest, keep)| keep.then_some(contest)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use stroma_game_api::ModCopy;

    /// A bundle of `version` with these files: path, size, checksum.
    pub(crate) fn bundle(version: u8, files: &[(&str, u32, u32)]) -> Vec<u8> {
        let (row, size_at, sum_at) = if version == 3 { (0x140, 0x114, 0x138) } else { (0x130, 0x118, 0x120) };
        let mut all = MAGIC.to_vec();
        all.resize(HEADER, 0);
        all[0x10..0x14].copy_from_slice(&u32::try_from(row * files.len()).unwrap().to_le_bytes());
        all[0x14] = version;
        for (path, size, sum) in files {
            let mut entry = vec![0; row];
            entry[..path.len()].copy_from_slice(path.as_bytes());
            entry[size_at..size_at + 4].copy_from_slice(&size.to_le_bytes());
            entry[sum_at..sum_at + 4].copy_from_slice(&sum.to_le_bytes());
            all.extend(entry);
        }
        all
    }

    #[test]
    fn packed_files_that_differ_are_contested_and_the_first_folder_wins() {
        let tmp = tempfile::tempdir().unwrap();
        let put = |name: &str, bytes: &[u8]| {
            let path = tmp.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let own = ("strings.list", 1, 1);
        let one = put(
            "1",
            &bundle(
                3,
                &[(r"items\Sword.w2mesh", 10, 7), (r"items\sword.w2mesh.1.buffer", 3, 3), (r"items\same.xbm", 5, 5)],
            ),
        );
        let two = put(
            "2",
            &bundle(
                5,
                &[
                    own,
                    (r"items\sword.w2mesh", 10, 8),
                    (r"items\sword.w2mesh.1.buffer", 3, 4),
                    (r"items\same.xbm", 5, 5),
                ],
            ),
        );
        let three = put("3", b"no bundle");
        assert_eq!(read(&one).unwrap().len(), 3);
        assert!(read(&three).is_err());
        let file = |path, order, source: &PathBuf| ModFile {
            path,
            copies: vec![ModCopy { order, from: "Mod", source: source.clone(), over: &[] }],
        };
        let mods = [
            file(r"Mods\modA\content\blob0.bundle", 0, &one),
            file(r"Mods\modB\content\blob0.bundle", 1, &two),
            file(r"Mods\modC\content\blob0.bundle", 2, &three),
        ];
        let found = contests(&mods, &BTreeSet::new());
        assert_eq!(found.len(), 1, "a buffer goes with its file");
        assert_eq!(found[0].name.as_deref(), Some(r"items\sword.w2mesh"));
        assert_eq!(found[0].archives.iter().map(|a| (a.order, a.files)).collect::<Vec<_>>(), [(1, 3), (0, 3)]);
        // (the same mod in two folders is no conflict between mods)
        let alone = [file(r"Mods\modA\content\a.bundle", 0, &one), file(r"Mods\modB\content\a.bundle", 0, &two)];
        assert_eq!(contests(&alone, &BTreeSet::new()), []);
    }

    #[test]
    fn textures_and_texts_are_contested_too() {
        use crate::caches::tests::{cache, strings};
        let tmp = tempfile::tempdir().unwrap();
        let put = |name: &str, bytes: &[u8]| {
            let path = tmp.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let icon = r"icons\sword.png";
        // (the same description, another picture)
        let about = put("0", &bundle(5, &[(icon, 4, 4)]));
        let one = [put("1", &cache(&[(icon, b"one")])), put("2", &strings(&[(5, "Sword"), (6, "Axe")], 1))];
        let two = [put("3", &cache(&[(icon, b"two")])), put("4", &strings(&[(5, "Blade"), (6, "Axe")], 2))];
        let file = |path, order, source: &PathBuf| ModFile {
            path,
            copies: vec![ModCopy { order, from: "Mod", source: source.clone(), over: &[] }],
        };
        let found = contests(
            &[
                file(r"Mods\modA\content\blob0.bundle", 0, &about),
                file(r"Mods\modA\content\texture.cache", 0, &one[0]),
                file(r"Mods\modA\content\en.w3strings", 0, &one[1]),
                file(r"Mods\modB\content\blob0.bundle", 1, &about),
                file(r"Mods\modB\content\texture.cache", 1, &two[0]),
                file(r"Mods\modB\content\en.w3strings", 1, &two[1]),
                file(r"Mods\modB\content\de.w3strings", 1, &two[1]),
            ],
            &BTreeSet::new(),
        );
        let shown: Vec<_> = found.iter().map(|one| (one.name.as_deref().unwrap(), one.archives.len())).collect();
        assert_eq!(shown, [(icon, 2), ("Text 5: \u{201c}Blade\u{201d}", 2)]);
        assert!(found[0].archives[0].path.ends_with(r"modB\content\texture.cache"));
    }
}
