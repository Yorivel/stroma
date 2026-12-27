//! The game's packed files (`.bundle`): which of them several mods have in different versions, and whose the game takes. A
//! bundle's table has each file's path, its size and a checksum of its content, so nothing has to be unpacked.
//!
//! The table's rows are 0x140 bytes in version 3 and 0x130 in version 5 (the Remaster's tools), a path of 0x100 before the
//! numbers. Size and checksum are at 0x114 and 0x138, or at 0x118 and 0x120.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use stroma_game_api::packed::{hash, By, Contest, Holder};
use stroma_game_api::ModFile;

use crate::order::{self, split};

const MAGIC: &[u8] = b"POTATO70";
const HEADER: usize = 0x20;
const PATH: usize = 0x100;
/// The largest table there can be, against a broken file.
const MOST: u32 = 256 << 20;
/// What every bundle of version 5 has for itself.
const OWN: &str = "strings.list";

/// A packed file: its path (lower case), its size and its content's checksum.
pub type Packed = (String, u32, u32);

/// What tells one content of a packed file from another: its size and checksum.
type Version = (u32, u32);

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
    let (row, size_at, sum_at) = match header[0x14] {
        3 => (0x140, 0x114, 0x138),
        5 => (0x130, 0x118, 0x120),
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
        (path, number(row, size_at), number(row, sum_at))
    };
    Ok(table.chunks_exact(row).map(entry).filter(|(path, ..)| !path.is_empty() && path != OWN).collect())
}

/// What the bundle at `path` holds; one that can't be read holds nothing.
fn known(path: &Path) -> Arc<Vec<Packed>> {
    let facts = std::fs::metadata(path).ok();
    let stamp =
        (path.to_owned(), facts.as_ref().and_then(|facts| facts.modified().ok()), facts.map_or(0, |facts| facts.len()));
    let there = READ.lock().unwrap_or_else(PoisonError::into_inner).get(&stamp).cloned();
    there.unwrap_or_else(|| {
        let read = Arc::new(read(path).unwrap_or_default());
        READ.lock().unwrap_or_else(PoisonError::into_inner).insert(stamp, Arc::clone(&read));
        read
    })
}

/// The packed files that differ between mods, by their paths.
pub fn contests(files: &[ModFile]) -> Vec<Contest> {
    let places: HashMap<String, usize> =
        order::folders(files).iter().enumerate().map(|(at, folder)| (folder.name.to_lowercase(), at)).collect();
    // (each bundle with its folder's place; in one folder, by name)
    let mut bundles = Vec::new();
    for file in files.iter().filter(|file| file.path.to_ascii_lowercase().ends_with(".bundle")) {
        let Some((folder, inside)) = split(file.path) else { continue };
        let (Some(&place), Some(copy)) = (places.get(&folder.to_lowercase()), file.copies.last()) else { continue };
        bundles.push((place, inside.to_lowercase(), file.path, copy.order, known(&copy.source)));
    }
    bundles.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let mut held: BTreeMap<&str, Holders> = BTreeMap::new();
    for (at, (.., packed)) in bundles.iter().enumerate() {
        for (path, size, sum) in packed.iter() {
            held.entry(path).or_default().push((at, (*size, *sum)));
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
        differs.then(|| Contest {
            hash: hash(path),
            name: Some(path.to_owned()),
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
    fn bundle(version: u8, files: &[(&str, u32, u32)]) -> Vec<u8> {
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
        let found = contests(&mods);
        assert_eq!(found.len(), 1, "a buffer goes with its file");
        assert_eq!(found[0].name.as_deref(), Some(r"items\sword.w2mesh"));
        assert_eq!(found[0].archives.iter().map(|a| (a.order, a.files)).collect::<Vec<_>>(), [(1, 3), (0, 3)]);
        // (the same mod in two folders is no conflict between mods)
        let alone = [file(r"Mods\modA\content\a.bundle", 0, &one), file(r"Mods\modB\content\a.bundle", 0, &two)];
        assert_eq!(contests(&alone), []);
    }
}
