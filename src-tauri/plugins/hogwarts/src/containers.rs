//! What is in the packed files of Unreal Engine 4.27: the containers (`.utoc`, with the content in the `.ucas` beside it) and
//! the older `.pak`. Both list their files with a checksum of each, so nothing has to be unpacked to compare them.
//!
//! A container's list starts with a header of 144 bytes; then come the chunks' ids (12 bytes), places (10), the blocks, the
//! names of the ways of packing, the tree of folders with the files' names, and for each chunk a hash of its content (33).
//!
//! A `.pak` ends with where its list is. Up to version 9 the list has each file's name and checksum; from 10 on the names are in
//! a tree of folders, and the checksum is in front of the file's content.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom};
use std::path::Path;

use sha1::{Digest, Sha1};

const CONTAINER: &[u8] = b"-==--==--==--==-";
const PAK: u32 = 0x5A6F_12E1;
/// The largest list there can be, against a broken file.
const MOST: u64 = 512 << 20;
const NONE: u32 = u32::MAX;
/// The checksum's place in what is in front of a file's content: after its place and its two sizes, and how it is packed.
const SUM_AT: usize = 28;

/// A file in a packed one: its path as the game knows it, lower case (`phoenix/content/a/b.uasset`), and what tells its content
/// from another.
pub type Files = BTreeMap<String, u64>;

/// What the packed file at `path` has.
///
/// # Errors
/// It can't be read, or is broken, encrypted or of a kind the game doesn't take.
pub fn read(path: &Path) -> Result<Files> {
    let is_container = path.extension().is_some_and(|end| end.eq_ignore_ascii_case("utoc"));
    let found = if is_container { container(path)? } else { pak(path)? };
    let mut files = Files::new();
    for (name, sum) in found {
        // (what belongs to one asset is one file here: `b.uexp` and `b.ubulk` with `b.uasset`)
        let name = name.replace('\\', "/").to_lowercase();
        let name = name.trim_start_matches("../").trim_start_matches('/');
        let whole = match name.rsplit_once('.') {
            Some((stem, "uexp" | "ubulk" | "uptnl" | "umap")) => format!("{stem}.uasset"),
            _ => name.to_owned(),
        };
        let sum =
            sum.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, b| (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
        let all = files.entry(whole).or_default();
        *all = all.wrapping_add(sum);
    }
    Ok(files)
}

/// The bytes of a `.pak` with these files, each by its path as the game knows it (`Phoenix/Config/A.ini`): version 3, nothing in
/// it made smaller.
pub fn pak_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let text = |text: &str| {
        let size = u32::try_from(text.len() + 1).unwrap_or(u32::MAX);
        [&size.to_le_bytes()[..], text.as_bytes(), &[0]].concat()
    };
    // (its place, its two sizes, the way it is packed and its checksum, then that it isn't encrypted, and no blocks)
    let entry = |at: usize, bytes: &[u8]| {
        let size = (bytes.len() as u64).to_le_bytes();
        [&(at as u64).to_le_bytes()[..], &size, &size, &[0; 4], &Sha1::digest(bytes), &[0; 5]].concat()
    };
    let mut all = Vec::new();
    let mut list = text("../../../");
    list.extend(u32::try_from(files.len()).unwrap_or(u32::MAX).to_le_bytes());
    for (name, bytes) in files {
        list.extend(text(name));
        list.extend(entry(all.len(), bytes));
        all.extend(entry(0, bytes));
        all.extend(bytes);
    }
    let (at, size) = ((all.len() as u64).to_le_bytes(), (list.len() as u64).to_le_bytes());
    let end = [&PAK.to_le_bytes()[..], &3_u32.to_le_bytes(), &at, &size, &Sha1::digest(&list)].concat();
    all.extend(list);
    all.extend(end);
    all
}

/// Where a container says its id, and the kind of the chunk that has it in its own id, the list of its packages.
const ID_AT: usize = 56;
const PACKAGES: u8 = 10;

/// The id of the container whose list is at `path`: the game takes only one of each.
///
/// # Errors
/// It can't be read, or is no container.
pub fn id(path: &Path) -> Result<u64> {
    let mut head = [0; ID_AT + 8];
    File::open(path)?.read_exact(&mut head)?;
    if !head.starts_with(CONTAINER) {
        return Err(broken("no container"));
    }
    Bytes(&head[ID_AT..]).u64()
}

/// The container's list at `path`, with another `id`. (Its content says the old one too, but the game doesn't look there.)
///
/// # Errors
/// It can't be read, or is no container.
pub fn with_id(path: &Path, id: u64) -> Result<Vec<u8>> {
    let old = self::id(path)?.to_le_bytes();
    let mut all = std::fs::read(path)?;
    let mut head = Bytes(&all[20..]);
    let (size, chunks) = (head.count()?, head.count()?);
    all[ID_AT..ID_AT + 8].copy_from_slice(&id.to_le_bytes());
    let end = chunks.checked_mul(12).and_then(|long| long.checked_add(size));
    let ids = end.and_then(|end| all.get_mut(size..end)).ok_or_else(|| broken("it ends too early"))?;
    for chunk in ids.as_chunks_mut::<12>().0.iter_mut().filter(|chunk| chunk[11] == PACKAGES && chunk[..8] == old) {
        chunk[..8].copy_from_slice(&id.to_le_bytes());
    }
    Ok(all)
}

fn broken(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, what)
}

/// Bytes read one after another.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let (its, rest) = self.0.split_at_checked(count).ok_or_else(|| broken("it ends too early"))?;
        self.0 = rest;
        Ok(its)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into().expect("(as many as were taken)"))
    }

    fn u32(&mut self) -> Result<u32> {
        self.array().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Result<u64> {
        self.array().map(u64::from_le_bytes)
    }

    fn count(&mut self) -> Result<usize> {
        Ok(self.u32()? as usize)
    }

    /// A text: its length with the zero at its end, less than 0 when each letter is 2 bytes.
    fn text(&mut self) -> Result<String> {
        let long = i32::from_le_bytes(self.array()?);
        let count = long.unsigned_abs() as usize;
        if long >= 0 {
            let its = self.take(count)?;
            return Ok(String::from_utf8_lossy(its.strip_suffix(b"\0").unwrap_or(its)).into_owned());
        }
        let its = self.take(count.checked_mul(2).ok_or_else(|| broken("a name is too long"))?)?;
        let letters: Vec<u16> = its.chunks(2).map(|two| u16::from_le_bytes([two[0], two[1]])).collect();
        Ok(String::from_utf16_lossy(letters.strip_suffix(&[0]).unwrap_or(&letters)))
    }

    /// `N` numbers for each of as many rows as the number before them says.
    fn rows<const N: usize>(&mut self) -> Result<Vec<[u32; N]>> {
        let count = self.count()?;
        let mut its = Bytes(self.take(count.checked_mul(4 * N).ok_or_else(|| broken("too many rows"))?)?);
        let mut all = Vec::with_capacity(count);
        for _ in 0..count {
            let mut row = [0; N];
            for number in &mut row {
                *number = its.u32()?;
            }
            all.push(row);
        }
        Ok(all)
    }
}

/// The files of a container, each with its content's hash.
fn container(path: &Path) -> Result<Vec<(String, Vec<u8>)>> {
    const ENCRYPTED: u8 = 2;
    const SIGNED: u8 = 4;
    const NAMED: u8 = 8;
    if std::fs::metadata(path)?.len() > MOST {
        return Err(broken("its list is too long"));
    }
    let all = std::fs::read(path)?;
    let mut head = Bytes(&all);
    if head.take(16)? != CONTAINER {
        return Err(broken("no container"));
    }
    let version = head.take(4)?[0];
    let [size, chunks, blocks, block_size, ways, way_size, _, names, _] = head_numbers(&mut head)?;
    let flags = *all.get(80).ok_or_else(|| broken("it ends too early"))?;
    if !(1..=3).contains(&version) || flags & (ENCRYPTED | SIGNED) != 0 {
        return Err(broken("a kind of container the game's mods don't come in"));
    }
    let mut rest = Bytes(all.get(size..).ok_or_else(|| broken("it ends too early"))?);
    let long = |count: usize, each: usize| count.checked_mul(each).ok_or_else(|| broken("too many rows"));
    rest.take(long(chunks, 12 + 10)?)?;
    rest.take(long(blocks, block_size)?)?;
    rest.take(long(ways, way_size)?)?;
    let tree = rest.take(names)?;
    let sums = rest.take(long(chunks, 33)?)?;
    if flags & NAMED == 0 || tree.is_empty() {
        return Ok(Vec::new()); // (it says no names)
    }
    let sum = |chunk: u32| sums.get(chunk as usize * 33..).and_then(|sum| sum.get(..20)).map(<[u8]>::to_vec);
    let files = named(tree)?;
    files
        .into_iter()
        .map(|(name, chunk)| Ok((name, sum(chunk).ok_or_else(|| broken("a file it doesn't have"))?)))
        .collect()
}

fn head_numbers(head: &mut Bytes) -> Result<[usize; 9]> {
    let mut all = [0; 9];
    for number in &mut all {
        *number = head.count()?;
    }
    Ok(all)
}

/// The files in a container's tree of folders, each with its chunk's place.
fn named(tree: &[u8]) -> Result<Vec<(String, u32)>> {
    let mut tree = Bytes(tree);
    let top = tree.text()?;
    // (a folder: its name, its first folder, the next one beside it, its first file; a file: its name, the next one, its chunk)
    let (folders, files) = (tree.rows::<4>()?, tree.rows::<3>()?);
    let count = tree.count()?;
    let names: Vec<String> = (0..count).map(|_| tree.text()).collect::<Result<_>>()?;
    let name = |at: u32| names.get(at as usize).ok_or_else(|| broken("a name it doesn't have"));
    let (mut found, mut todo, mut seen) = (Vec::new(), vec![(0, top)], 0);
    while let Some((at, above)) = todo.pop() {
        seen += 1;
        let &[own, mut child, _, mut file] =
            folders.get(at as usize).ok_or_else(|| broken("a folder it doesn't have"))?;
        if seen > folders.len() {
            return Err(broken("its folders go in a circle"));
        }
        let here = if own == NONE { above } else { format!("{above}{}/", name(own)?) };
        while file != NONE {
            let &[its, next, chunk] = files.get(file as usize).ok_or_else(|| broken("a file it doesn't have"))?;
            if found.len() >= files.len() {
                return Err(broken("its files go in a circle"));
            }
            found.push((format!("{here}{}", name(its)?), chunk));
            file = next;
        }
        while child != NONE {
            if todo.len() > folders.len() {
                return Err(broken("its folders go in a circle"));
            }
            todo.push((child, here.clone()));
            child = folders.get(child as usize).ok_or_else(|| broken("a folder it doesn't have"))?[2];
        }
    }
    Ok(found)
}

/// The files of a `.pak`, each with its content's checksum.
fn pak(path: &Path) -> Result<Vec<(String, Vec<u8>)>> {
    // (what the end has in the newest version, and more)
    const END: u64 = 400;
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut end = Vec::new();
    file.seek(SeekFrom::Start(size.saturating_sub(END)))?;
    file.read_to_end(&mut end)?;
    let at = end.windows(4).rposition(|four| four == PAK.to_le_bytes()).ok_or_else(|| broken("no pak"))?;
    let is_encrypted = at > 0 && end[at - 1] == 1;
    let mut tail = Bytes(&end[at + 4..]);
    let (version, list_at, list_size) = (tail.u32()?, tail.u64()?, tail.u64()?);
    if is_encrypted && version >= 4 {
        return Err(broken("its list is encrypted"));
    }
    let mut part = |at: u64, count: u64| -> Result<Vec<u8>> {
        if count > MOST || at.checked_add(count).is_none_or(|end| end > size) {
            return Err(broken("its list is somewhere else"));
        }
        let mut its = vec![0; usize::try_from(count).map_err(|_| broken("its list is too long"))?];
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(&mut its)?;
        Ok(its)
    };
    let list = part(list_at, list_size)?;
    let mut list = Bytes(&list);
    let top = list.text()?;
    let count = list.count()?;
    if version < 10 {
        let mut all = Vec::new();
        for _ in 0..count {
            let name = format!("{top}{}", list.text()?);
            list.take(24)?;
            // (between version 8's two forms the way of packing went from 1 byte to 4: the first is known by its shorter end)
            let way = if version == 8 && size - (size.saturating_sub(END) + at as u64) < 4 + 4 + 16 + 20 + 160 {
                u32::from(list.array::<1>()?[0])
            } else {
                list.u32()?
            };
            let sum = list.take(20)?.to_vec();
            if version >= 3 {
                if way != 0 {
                    let blocks = list.count()?;
                    list.take(blocks.checked_mul(16).ok_or_else(|| broken("too many blocks"))?)?;
                }
                list.take(1 + 4)?;
            }
            all.push((name, sum));
        }
        return Ok(all);
    }
    list.u64()?;
    if list.u32()? != 0 {
        list.take(8 + 8 + 20)?;
    }
    if list.u32()? == 0 {
        return Ok(Vec::new()); // (it says no names)
    }
    let (tree_at, tree_size) = (list.u64()?, list.u64()?);
    list.take(20)?;
    let count = list.count()?;
    let entries = list.take(count)?;
    let tree = part(tree_at, tree_size)?;
    let mut tree = Bytes(&tree);
    let mut all = Vec::new();
    for _ in 0..tree.count()? {
        let folder = tree.text()?;
        for _ in 0..tree.count()? {
            let (name, entry) = (tree.text()?, i32::from_le_bytes(tree.array()?));
            let Ok(entry) = usize::try_from(entry) else { continue }; // (one of the few in a list of their own)
            let mut entry = Bytes(entries.get(entry..).ok_or_else(|| broken("a file it doesn't have"))?);
            let flags = entry.u32()?;
            if flags & 0x3F == 0x3F {
                entry.u32()?; // (the blocks' size, where it isn't one of the usual)
            }
            let at = if flags >> 31 == 1 { u64::from(entry.u32()?) } else { entry.u64()? };
            let sum = part(at, SUM_AT as u64 + 20)?[SUM_AT..].to_vec();
            all.push((format!("{top}{}{name}", folder.trim_start_matches('/')), sum));
        }
    }
    Ok(all)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn text(text: &str) -> Vec<u8> {
        let mut all = u32::try_from(text.len() + 1).unwrap().to_le_bytes().to_vec();
        all.extend(text.bytes().chain([0]));
        all
    }

    /// The list of a container with this `id` and these files, each with what its content's hash starts with.
    pub(crate) fn container(id: u64, files: &[(&str, u8)]) -> Vec<u8> {
        let count = u32::try_from(files.len()).unwrap();
        let mut tree = text("../../../");
        // (one folder, the top; each file with its whole path as its name)
        for number in [1, NONE, NONE, NONE, 0, count] {
            tree.extend(number.to_le_bytes());
        }
        for at in 0..count {
            for number in [at, if at + 1 == count { NONE } else { at + 1 }, at] {
                tree.extend(number.to_le_bytes());
            }
        }
        tree.extend(count.to_le_bytes());
        tree.extend(files.iter().flat_map(|(name, _)| text(name)));
        let mut all = CONTAINER.to_vec();
        all.extend([3, 0, 0, 0]);
        for number in [144, count + 1, 0, 12, 0, 32, 65536, u32::try_from(tree.len()).unwrap(), 1] {
            all.extend(number.to_le_bytes());
        }
        all.extend(id.to_le_bytes());
        all.resize(144, 0);
        all[80] = 8;
        for at in 0..count {
            all.extend([&at.to_le_bytes()[..], &[1; 7], &[2]].concat());
        }
        all.extend([&id.to_le_bytes()[..], &[0, 0, 0, PACKAGES]].concat());
        all.resize(all.len() + 10 * (files.len() + 1), 0);
        all.extend(tree);
        for (_, sum) in files.iter().chain([&("", 0)]) {
            all.extend([&[*sum][..], &[0; 32]].concat());
        }
        all
    }

    /// A `.pak` of version 3 with these files, each with what its checksum starts with.
    pub(crate) fn pak(files: &[(&str, u8)]) -> Vec<u8> {
        let mut list = text("../../../");
        list.extend(u32::try_from(files.len()).unwrap().to_le_bytes());
        for (name, sum) in files {
            list.extend(text(name));
            list.extend([&[0; 24][..], &[0; 4], &[*sum], &[0; 19], &[0; 5]].concat());
        }
        let mut all = list.clone();
        all.extend([PAK.to_le_bytes(), 3_u32.to_le_bytes()].concat());
        all.extend(0_u64.to_le_bytes());
        all.extend((list.len() as u64).to_le_bytes());
        all.extend([0; 20]);
        all
    }

    #[test]
    fn both_kinds_say_what_they_hold() {
        let tmp = tempfile::tempdir().unwrap();
        let (toc, single) = (tmp.path().join("a.utoc"), tmp.path().join("a.pak"));
        let files = [("Phoenix/Content/A.uasset", 1), ("Phoenix/Content/A.ubulk", 2), ("Phoenix/Content/B.wem", 3)];
        std::fs::write(&toc, container(1, &files)).unwrap();
        std::fs::write(&single, pak(&files)).unwrap();
        for file in [&toc, &single] {
            let found = read(file).unwrap();
            assert_eq!(found.keys().collect::<Vec<_>>(), ["phoenix/content/a.uasset", "phoenix/content/b.wem"]);
        }
        for cut in [0, 10, 60, 150, 200] {
            std::fs::write(&toc, &container(1, &files)[..cut]).unwrap();
            assert!(read(&toc).is_err(), "{cut}");
        }
    }

    /// `STROMA_PAKS`: a folder with packed mods.
    #[test]
    #[ignore = "reads real mods"]
    fn real_mods() {
        fn walk(dir: &Path, all: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, all);
                } else if path.extension().is_some_and(|end| end == "utoc" || end == "pak") {
                    all.push(path);
                }
            }
        }
        let (start, mut all) = (std::time::Instant::now(), Vec::new());
        for dir in std::env::var("STROMA_PAKS").unwrap().split(';') {
            walk(Path::new(dir), &mut all);
        }
        let mut held: BTreeMap<String, Vec<(String, u64)>> = BTreeMap::new();
        for path in &all {
            let is_companion = path.extension().unwrap() == "pak" && path.with_extension("utoc").exists();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            match read(path) {
                Ok(files) => {
                    println!("{name}: {}{}", files.len(), if is_companion { " (companion)" } else { "" });
                    for (file, sum) in files.into_iter().filter(|_| !is_companion) {
                        held.entry(file).or_default().push((name.clone(), sum));
                    }
                }
                Err(e) => println!("!! {name}: {e}"),
            }
        }
        for (file, by) in held.iter().filter(|(_, by)| by.iter().any(|one| one.1 != by[0].1)) {
            println!("{file}: {by:?}");
        }
        println!("{} packed files, {} files, {:?}", all.len(), held.len(), start.elapsed());
    }
}
