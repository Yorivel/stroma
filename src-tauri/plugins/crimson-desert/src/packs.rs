//! Reading the game's own files out of its packs, to merge and patch them.
//!
//! The packs are in groups (`0000\` ..., a DLC's in `dlc\dlc_01\0000\` ...). A group's index, `0.pamt`:
//!
//! ```text
//! u32 x 3, 12 bytes per .paz     (the second: how many .paz files there are)
//! names of folders, of files     u32 bytes, then entries: how far back its beginning is (7 bits per byte, the top one
//!                                set on all but the last; 0: none), u8 length, text. A name is its beginnings' texts
//!                                and its own.
//! folders                        u32 count, then u32 x 4: hash, name, first file, files
//! files                          u32 count, then u32 x 4, u16 x 2: name, offset, size stored, size, .paz, flags
//! extensions                     u32 bytes, then texts ending in 0; a file's is the one its flags' high byte counts
//! ```
//!
//! A file's bytes lie in `<n>.paz`, LZ4-compressed (flag 2) and encrypted (flags 0x30: `ChaCha20`, the key made from the
//! file's name).
//!
//! Until version 2 of the game an index had no extensions (they were in the files' names), and its names were linked:
//! u32 where the beginning is (all bits set: none), u8 length, text. Mods' prebuilt packs still come so (`prebuilt.rs`).

use std::collections::{HashMap, HashSet};
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use stroma_game_api::{io, step, subfolders, Error, Progress, Result};

const COMPRESSED: u16 = 0x02;
const ENCRYPTED: u16 = 0x30;

/// The list of the pack groups: every game update writes it anew.
pub const GROUPS: &str = crate::place::PACK_LIST;

/// A file in the packs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packed {
    /// Its path in the packs, `\` between parts.
    pub path: String,
    /// The `.paz` it lies in.
    pub(crate) paz: PathBuf,
    pub(crate) offset: u32,
    pub(crate) stored: u32,
    pub(crate) size: u32,
    pub(crate) flags: u16,
}

/// Every packed file whose name (no folder, lower case) is one of `names`, by that name; of those with the same path
/// the one the game takes. A name with a `*` is for
/// every file that begins and ends so.
///
/// `progress` is told how far it is.
///
/// # Errors
/// An index that can't be read, or is laid out in a way this version doesn't know.
#[allow(clippy::implicit_hasher)] // (only ever asked by this crate)
pub fn find(game: &Path, names: &HashSet<String>, progress: Progress) -> Result<HashMap<String, Vec<Packed>>> {
    let mut found: HashMap<String, Vec<Packed>> = HashMap::new();
    if names.is_empty() {
        return Ok(found);
    }
    let groups = groups(game)?;
    let looked = AtomicUsize::new(0);
    let look = |group: &Path| {
        let index = group.join("0.pamt");
        let bytes = std::fs::read(&index).map_err(io("read", &index))?;
        let found = find_in(&bytes, group, names).ok_or_else(|| unknown(&index));
        step(progress, [0.0, 1.0], looked.fetch_add(1, Ordering::Relaxed) + 1, groups.len(), "")?;
        found
    };
    let each: Vec<Result<Vec<(String, Packed)>>> = std::thread::scope(|scope| {
        let looks: Vec<_> = groups.iter().map(|group| scope.spawn(|| look(group))).collect();
        looks.into_iter().map(|l| l.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))).collect()
    });
    for group in each {
        for (name, file) in group? {
            let same = found.entry(name).or_default();
            if !same.iter().any(|p| p.path == file.path) {
                same.push(file);
            }
        }
    }
    Ok(found)
}

/// For each of `paths` that the packs of `game` have, a mark of the file's content: its size and a hash of its bytes as
/// they are stored.
///
/// # Errors
/// As [`find`], or a pack that can't be read.
pub fn marks(game: &Path, paths: &[String]) -> Result<HashMap<String, String>> {
    let name = |path: &str| path.rsplit('\\').next().unwrap_or(path).to_ascii_lowercase();
    let found = find(game, &paths.iter().map(|path| name(path)).collect(), &|_, _| Ok(()))?;
    let mut files: Vec<(&String, &Packed)> = Vec::new();
    for path in paths {
        let same = found.get(&name(path)).into_iter().flatten().find(|file| file.path.eq_ignore_ascii_case(path));
        files.extend(same.map(|file| (path, file)));
    }
    // (in the order they lie on the disk)
    files.sort_by(|(_, a), (_, b)| (&a.paz, a.offset).cmp(&(&b.paz, b.offset)));
    let mark = |(path, file): (&String, &Packed)| {
        Ok((path.clone(), format!("{} {:08x}", file.size, hash(&file.stored()?, SEED))))
    };
    files.into_iter().map(mark).collect()
}

/// What the game's packs hold.
#[derive(Debug, Clone, Default)]
pub struct Kinds {
    /// The folders at their top, lower case.
    pub tops: HashSet<String>,
    /// Their files' extensions, lower case, without the dot.
    pub extensions: HashSet<String>,
}

/// What the packs of `game` hold. Kept for this run, until the game changes.
///
/// # Errors
/// As [`find`].
pub fn kinds(game: &Path) -> Result<Kinds> {
    type Known = (PathBuf, Option<SystemTime>, Kinds);
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let written = std::fs::metadata(game.join(GROUPS)).and_then(|m| m.modified()).ok();
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((of, at, kinds)) = known.as_ref() {
        if of == game && *at == written {
            return Ok(kinds.clone());
        }
    }
    let mut kinds = Kinds::default();
    for group in groups(game)? {
        let index = group.join("0.pamt");
        let bytes = std::fs::read(&index).map_err(io("read", &index))?;
        kinds_in(&bytes, &mut kinds).ok_or_else(|| unknown(&index))?;
    }
    *known = Some((game.to_owned(), written, kinds.clone()));
    Ok(kinds)
}

/// Adds those of one group's `index` to `kinds`; None when it isn't laid out as known.
fn kinds_in(index: &[u8], kinds: &mut Kinds) -> Option<()> {
    let parts = Parts::of(index)?;
    for folder in 0..parts.folders {
        let mut path = String::new();
        spell(parts.folder_names, size(index, parts.folders_at + 4 + folder * 16 + 4)?, &mut path)?;
        let top = path.trim_start_matches('/').split('/').next().unwrap_or_default();
        kinds.tops.extend((!top.is_empty()).then(|| top.to_ascii_lowercase()));
    }
    let ends = parts.extensions.iter().filter_map(|end| end.rsplit('.').next().filter(|end| !end.is_empty()));
    kinds.extensions.extend(ends.map(str::to_ascii_lowercase));
    Some(())
}

fn unknown(path: &Path) -> Error {
    let reason = "it isn't laid out as this version of Stroma knows (a game update?), so the mods' changes to the \
                  game's files can't be made";
    Error::Refused { what: "Game file", name: path.display().to_string(), reason: reason.into() }
}

/// Whether the game in `game` has a DLC.
pub fn has_dlc(game: &Path) -> bool {
    subfolders(&game.join("dlc")).is_ok_and(|dlcs| dlcs.iter().any(|dlc| dlc.to_ascii_lowercase().starts_with("dlc")))
}

/// The groups in the order the game asks them: the DLCs', then its own, the newest first.
fn groups(game: &Path) -> Result<Vec<PathBuf>> {
    let dlcs = game.join("dlc");
    let mut homes: Vec<PathBuf> = subfolders(&dlcs)?.into_iter().map(|dlc| dlcs.join(dlc)).collect();
    homes.push(game.to_owned());
    let mut groups = Vec::new();
    for home in homes {
        let numbered = |n: &String| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit());
        let here = subfolders(&home)?.into_iter().filter(numbered).map(|n| home.join(n));
        groups.extend(here.rev().filter(|g| g.join("0.pamt").is_file()));
    }
    Ok(groups)
}

/// The number at `at`.
fn size(index: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(index.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn short(index: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(index.get(at..at + 2)?.try_into().ok()?))
}

/// An index's names, of its folders or files.
#[derive(Clone, Copy)]
struct Names<'a> {
    bytes: &'a [u8],
    /// Laid out as before version 2 of the game.
    linked: bool,
}

/// Where the parts of a group's index are (see the module notes).
struct Parts<'a> {
    folder_names: Names<'a>,
    file_names: Names<'a>,
    folders_at: usize,
    folders: usize,
    files_at: usize,
    extensions: Vec<&'a str>,
}

impl<'a> Parts<'a> {
    /// Those of the game's own `index`; None when it isn't laid out as known.
    fn of(index: &'a [u8]) -> Option<Self> {
        Self::and_rest(index).filter(|(parts, rest)| *rest == 0 && !parts.file_names.linked).map(|(parts, _)| parts)
    }

    /// Those of any `index`, an older one's too, and how many bytes come after them.
    fn and_rest(index: &'a [u8]) -> Option<(Self, usize)> {
        // (a count of things `each` bytes long, then those)
        let part = |at: usize, each: usize| index.get(at + 4..size(index, at)?.checked_mul(each)?.checked_add(at + 4)?);
        let at = size(index, 4)?.checked_mul(12)?.checked_add(12)?;
        let folder_names = part(at, 1)?;
        let at = at + 4 + folder_names.len();
        let file_names = part(at, 1)?;
        let folders_at = at + 4 + file_names.len();
        let folders = part(folders_at, 16)?.len() / 16;
        let files_at = folders_at + 4 + folders * 16;
        let files = part(files_at, 20)?.len() / 20;
        let end = files_at + 4 + files * 20;
        let linked = end == index.len();
        let extensions = if linked { &[][..] } else { part(end, 1)? };
        let rest = if linked { 0 } else { index.len() - (end + 4 + extensions.len()) };
        let extensions = std::str::from_utf8(extensions).ok()?.split('\0').collect();
        let names = |bytes| Names { bytes, linked };
        let (folder_names, file_names) = (names(folder_names), names(file_names));
        Some((Self { folder_names, file_names, folders_at, folders, files_at, extensions }, rest))
    }
}

/// [`find`] in one group's `index`; None when it isn't laid out as known.
fn find_in(index: &[u8], group: &Path, names: &HashSet<String>) -> Option<Vec<(String, Packed)>> {
    let mut found = Vec::new();
    let size = |at: usize| size(index, at);
    let short = |at: usize| short(index, at);
    let Parts { folder_names, file_names, folders_at, folders, files_at, extensions } = Parts::of(index)?;
    let patterns: Vec<_> = names.iter().filter_map(|n| n.split_once('*').map(|ends| (n, ends))).collect();
    let mut name = String::new();
    for folder in 0..folders {
        let folder = folders_at + 4 + folder * 16;
        let first = size(folder + 8)?;
        for file in first..first.checked_add(size(folder + 12)?)? {
            let file = files_at.checked_add(4 + file.checked_mul(20)?)?;
            let flags = short(file + 18)?;
            name.clear();
            spell(file_names, size(file)?, &mut name)?;
            name.push_str(extensions.get(usize::from(flags >> 8))?);
            name.make_ascii_lowercase();
            let fits = patterns.iter().filter(|(_, (start, end))| name.starts_with(start) && name.ends_with(end));
            let asked: Vec<&String> = names.get(&name).into_iter().chain(fits.map(|p| p.0)).collect();
            if asked.is_empty() {
                continue;
            }
            let mut path = String::new();
            spell(folder_names, size(folder + 4)?, &mut path)?;
            let path = format!("{}\\{name}", path.trim_matches('/').replace('/', "\\").to_ascii_lowercase());
            let file = record(index, file, path.trim_start_matches('\\'), group)?;
            found.extend(asked.into_iter().map(|asked| (asked.clone(), file.clone())));
        }
    }
    Some(found)
}

/// The file `path`, by its record at `at` in the index of `group`.
fn record(index: &[u8], at: usize, path: &str, group: &Path) -> Option<Packed> {
    let word = |at: usize| size(index, at).and_then(|v| u32::try_from(v).ok());
    Some(Packed {
        path: path.to_owned(),
        paz: group.join(format!("{}.paz", short(index, at + 16)?)),
        offset: word(at + 4)?,
        stored: word(at + 8)?,
        size: word(at + 12)?,
        flags: short(index, at + 18)? & 0xFF,
    })
}

/// Every file of the mod's pack in `group`, with `index`, whose `.paz` is there too (a changed copy of one of the
/// game's groups brings only the `.paz` it changed); None when the index isn't laid out in a way known.
pub(crate) fn list(index: &[u8], group: &Path) -> Option<Vec<Packed>> {
    let (parts, _) = Parts::and_rest(index)?;
    let mut there: HashMap<u16, bool> = HashMap::new();
    let mut files = Vec::new();
    for folder in (0..parts.folders).map(|folder| parts.folders_at + 4 + folder * 16) {
        let mut home = String::new();
        spell(parts.folder_names, size(index, folder + 4)?, &mut home)?;
        let first = size(index, folder + 8)?;
        for file in first..first.checked_add(size(index, folder + 12)?)? {
            let at = parts.files_at.checked_add(4 + file.checked_mul(20)?)?;
            let paz = short(index, at + 16)?;
            if !*there.entry(paz).or_insert_with(|| group.join(format!("{paz}.paz")).is_file()) {
                continue;
            }
            let mut path = format!("{home}/");
            spell(parts.file_names, size(index, at)?, &mut path)?;
            path.push_str(parts.extensions.get(usize::from(short(index, at + 18)? >> 8))?);
            files.push(record(
                index,
                at,
                &path.trim_start_matches('/').replace('/', "\\").to_ascii_lowercase(),
                group,
            )?);
        }
    }
    Some(files)
}

/// Appends the name at `at` in an index's `names` to `name`.
fn spell(names: Names, mut at: usize, name: &mut String) -> Option<()> {
    const DEEPEST: usize = 64;
    const NONE: usize = u32::MAX as usize;
    if at == NONE {
        return Some(()); // (the top folder)
    }
    let Names { bytes: names, linked } = names;
    let (mut texts, mut depth) = ([""; DEEPEST], 0);
    loop {
        if linked {
            let len = usize::from(*names.get(at + 4)?);
            *texts.get_mut(depth)? = std::str::from_utf8(names.get(at + 5..at + 5 + len)?).ok()?;
            depth += 1;
            at = size(names, at)?;
            if at == NONE {
                break;
            }
            continue;
        }
        let (mut back, mut shift, mut next) = (0, 0, at);
        loop {
            let byte = *names.get(next)?;
            next += 1;
            back |= usize::from(byte & 0x7F).checked_shl(shift)?;
            shift += 7;
            if byte & 0x80 == 0 {
                break;
            }
        }
        let len = usize::from(*names.get(next)?);
        *texts.get_mut(depth)? = std::str::from_utf8(names.get(next + 1..next + 1 + len)?).ok()?;
        depth += 1;
        if back == 0 {
            break;
        }
        at = at.checked_sub(back)?;
    }
    texts[..depth].iter().rev().for_each(|text| name.push_str(text));
    Some(())
}

impl Packed {
    /// Whether [`Self::read`] gives its whole content: some models are compressed in parts, a way not known here.
    pub(crate) fn is_whole(&self) -> bool {
        self.flags & COMPRESSED != 0 || self.size == self.stored
    }

    /// Its bytes as they lie in the pack.
    fn stored(&self) -> Result<Vec<u8>> {
        let mut pack = std::fs::File::open(&self.paz).map_err(io("open", &self.paz))?;
        let there = pack.metadata().map_err(io("read", &self.paz))?.len();
        // (LZ4 makes at most 255 bytes of one: a size beyond that is damaged, and would only take memory)
        let too_large = self.flags & COMPRESSED != 0 && u64::from(self.size) > u64::from(self.stored) * 255;
        if u64::from(self.offset) + u64::from(self.stored) > there || too_large {
            return Err(unknown(Path::new(&self.path)));
        }
        let mut bytes = vec![0; self.stored as usize];
        pack.seek(SeekFrom::Start(u64::from(self.offset)))
            .and_then(|_| pack.read_exact(&mut bytes))
            .map_err(io("read", &self.paz))?;
        Ok(bytes)
    }

    /// Its bytes, as the game gets them.
    ///
    /// # Errors
    /// The pack can't be read, or the file isn't stored as this version knows.
    pub fn read(&self) -> Result<Vec<u8>> {
        let mut bytes = self.stored()?;
        if self.flags & ENCRYPTED != 0 {
            let name = self.path.rsplit('\\').next().unwrap_or_default();
            decrypt(&mut bytes, hash(name.as_bytes(), SEED));
        }
        if self.flags & COMPRESSED != 0 {
            bytes =
                lz4_flex::block::decompress(&bytes, self.size as usize).map_err(|_| unknown(Path::new(&self.path)))?;
        }
        Ok(bytes)
    }
}

/// Decrypts (or encrypts) a packed file: `ChaCha20`, key, counter and nonce all made from its name's hash.
fn decrypt(bytes: &mut [u8], name: u32) {
    const KEY: [u32; 8] =
        [0, 0x0A0A_0A0A, 0x0C0C_0C0C, 0x0606_0606, 0x0E0E_0E0E, 0x0A0A_0A0A, 0x0606_0606, 0x0202_0202];
    let mut start = [name; 16];
    start[..4].copy_from_slice(&[0x6170_7865, 0x3320_646E, 0x7962_2D32, 0x6B20_6574]);
    for (word, key) in start[4..12].iter_mut().zip(KEY) {
        *word = name ^ 0x6061_6263 ^ key;
    }
    for block in bytes.chunks_mut(64) {
        let mut x = start;
        for _ in 0..10 {
            for [a, b, c, d] in [
                [0, 4, 8, 12],
                [1, 5, 9, 13],
                [2, 6, 10, 14],
                [3, 7, 11, 15],
                [0, 5, 10, 15],
                [1, 6, 11, 12],
                [2, 7, 8, 13],
                [3, 4, 9, 14],
            ] {
                for (left, right) in [(16, 12), (8, 7)] {
                    x[a] = x[a].wrapping_add(x[b]);
                    x[d] = (x[d] ^ x[a]).rotate_left(left);
                    x[c] = x[c].wrapping_add(x[d]);
                    x[b] = (x[b] ^ x[c]).rotate_left(right);
                }
            }
        }
        let stream = x.iter().zip(start).flat_map(|(x, start)| x.wrapping_add(start).to_le_bytes());
        block.iter_mut().zip(stream).for_each(|(byte, key)| *byte ^= key);
        start[12] = start[12].wrapping_add(1);
    }
}

/// The seed the game's files hash names with.
pub const SEED: u32 = 0x000C_5EDE;

/// Bob Jenkins' `hashlittle` (lookup3, public domain), which the game's files use for names.
#[allow(clippy::many_single_char_names)] // (as lookup3 names them)
pub fn hash(bytes: &[u8], seed: u32) -> u32 {
    let start = 0xDEAD_BEEF_u32.wrapping_add(u32::try_from(bytes.len()).unwrap_or(u32::MAX)).wrapping_add(seed);
    let (mut a, mut b, mut c) = (start, start, start);
    // (the `i`th word of 12 bytes, what is missing at the end zero)
    let word = |part: &[u8], i: usize| {
        (0..4).fold(0, |all, k| all | u32::from(part.get(i * 4 + k).copied().unwrap_or(0)) << (8 * k))
    };
    let mut rest = bytes;
    while rest.len() > 12 {
        let (part, after) = rest.split_at(12);
        a = a.wrapping_add(word(part, 0));
        b = b.wrapping_add(word(part, 1));
        c = c.wrapping_add(word(part, 2));
        for rotate in [[4, 6, 8], [16, 19, 4]] {
            a = a.wrapping_sub(c) ^ c.rotate_left(rotate[0]);
            c = c.wrapping_add(b);
            b = b.wrapping_sub(a) ^ a.rotate_left(rotate[1]);
            a = a.wrapping_add(c);
            c = c.wrapping_sub(b) ^ b.rotate_left(rotate[2]);
            b = b.wrapping_add(a);
        }
        rest = after;
    }
    if rest.is_empty() {
        return c;
    }
    a = a.wrapping_add(word(rest, 0));
    b = b.wrapping_add(word(rest, 1));
    c = c.wrapping_add(word(rest, 2));
    c = (c ^ b).wrapping_sub(b.rotate_left(14));
    a = (a ^ c).wrapping_sub(c.rotate_left(11));
    b = (b ^ a).wrapping_sub(a.rotate_left(25));
    c = (c ^ b).wrapping_sub(b.rotate_left(16));
    a = (a ^ c).wrapping_sub(c.rotate_left(4));
    b = (b ^ a).wrapping_sub(a.rotate_left(14));
    (c ^ b).wrapping_sub(b.rotate_left(24))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn names_hash_as_the_game_does() {
        // (lookup3's own examples)
        assert_eq!(hash(b"", 0), 0xDEAD_BEEF);
        assert_eq!(hash(b"Four score and seven years ago", 0), 0x1777_0551);
        assert_eq!(hash(b"Four score and seven years ago", 1), 0xCD62_8161);
    }

    /// A group with these files, each stored as `flags` say.
    pub(crate) fn group(dir: &Path, files: &[(&str, &[u8], u16)]) {
        fn names(texts: &[&str]) -> (Vec<u8>, Vec<u32>) {
            let (mut bytes, mut at) = (Vec::new(), Vec::new());
            for text in texts {
                // (in two pieces, the second pointing back at the first)
                let (first, second) = text.split_at(text.len() / 2);
                bytes.extend([0, u8::try_from(first.len()).unwrap()]);
                bytes.extend(first.bytes());
                at.push(u32::try_from(bytes.len()).unwrap());
                bytes.extend([u8::try_from(first.len() + 2).unwrap(), u8::try_from(second.len()).unwrap()]);
                bytes.extend(second.bytes());
            }
            (bytes, at)
        }
        let len = |v: usize| u32::try_from(v).unwrap();
        std::fs::create_dir_all(dir).unwrap();
        let split: Vec<(&str, &str)> = files.iter().map(|(p, ..)| p.rsplit_once('/').unwrap()).collect();
        let (folder_names, folder_at) = names(&split.iter().map(|s| s.0).collect::<Vec<_>>());
        let stems: Vec<(&str, &str)> = split.iter().map(|s| s.1.split_at(s.1.find('.').unwrap())).collect();
        let (file_names, file_at) = names(&stems.iter().map(|s| s.0).collect::<Vec<_>>());
        let (mut paz, mut folders, mut records, mut extensions) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (i, (_, content, flags)) in files.iter().enumerate() {
            let mut stored = content.to_vec();
            if flags & COMPRESSED != 0 {
                stored = lz4_flex::block::compress(content);
            }
            if flags & ENCRYPTED != 0 {
                decrypt(&mut stored, hash(split[i].1.to_ascii_lowercase().as_bytes(), SEED));
            }
            folders.extend([0, folder_at[i], len(i), 1].map(u32::to_le_bytes).concat());
            let record = [file_at[i], len(paz.len()), len(stored.len()), len(content.len())];
            records.extend(record.map(u32::to_le_bytes).concat());
            records.extend([0, flags | u16::try_from(i << 8).unwrap()].map(u16::to_le_bytes).concat());
            extensions.extend(stems[i].1.bytes().chain([0]));
            paz.extend(stored);
        }
        let mut index = [[0; 4], 1_u32.to_le_bytes(), [0; 4], [0; 4], [0; 4], [0; 4]].concat();
        for (part, each) in [(folder_names, 1), (file_names, 1), (folders, 16), (records, 20), (extensions, 1)] {
            index.extend(len(part.len() / each).to_le_bytes());
            index.extend(part);
        }
        std::fs::write(dir.join("0.pamt"), index).unwrap();
        std::fs::write(dir.join("0.paz"), paz).unwrap();
    }

    /// [`group`] as packs were laid out before version 2 of the game, a folder's name in two pieces.
    pub(crate) fn old_group(dir: &Path, files: &[(&str, &[u8], u16)]) {
        let len = |v: usize| u32::try_from(v).unwrap();
        let entry = |names: &mut Vec<u8>, from: u32, text: &str| {
            let at = len(names.len());
            names.extend(from.to_le_bytes());
            names.push(u8::try_from(text.len()).unwrap());
            names.extend(text.bytes());
            at
        };
        std::fs::create_dir_all(dir).unwrap();
        let (mut folder_names, mut file_names, mut folders, mut records) = (vec![], vec![], vec![], vec![]);
        let mut paz = Vec::new();
        for (i, (path, content, flags)) in files.iter().enumerate() {
            let (folder, name) = path.rsplit_once('/').unwrap();
            let (first, second) = folder.split_at(folder.len() / 2);
            let first = entry(&mut folder_names, u32::MAX, first);
            let folder = entry(&mut folder_names, first, second);
            let mut stored =
                if flags & COMPRESSED == 0 { content.to_vec() } else { lz4_flex::block::compress(content) };
            if flags & ENCRYPTED != 0 {
                decrypt(&mut stored, hash(name.as_bytes(), SEED));
            }
            let name = entry(&mut file_names, u32::MAX, name);
            folders.extend([0, folder, len(i), 1].map(u32::to_le_bytes).concat());
            let record = [name, len(paz.len()), len(stored.len()), len(content.len())];
            records.extend(record.map(u32::to_le_bytes).concat());
            records.extend([0, *flags].map(u16::to_le_bytes).concat());
            paz.extend(stored);
        }
        let mut index = [[0; 4], 1_u32.to_le_bytes(), [0; 4], [0; 4], [0; 4], [0; 4]].concat();
        for (part, each) in [(folder_names, 1), (file_names, 1), (folders, 16), (records, 20)] {
            index.extend(len(part.len() / each).to_le_bytes());
            index.extend(part);
        }
        std::fs::write(dir.join("0.pamt"), index).unwrap();
        std::fs::write(dir.join("0.paz"), paz).unwrap();
    }

    #[test]
    fn a_file_is_found_by_its_name_and_read() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path();
        let text = b"a {}\r\n".repeat(50);
        group(&game.join("0001"), &[("ui/Menu/Hud.css", b"old", 0), ("ui/x.xml", &text, COMPRESSED | 0x30)]);
        group(&game.join("0002"), &[("ui/menu/hud.css", b"new", 0), ("gamedata/hud.css", &text, COMPRESSED)]);
        group(&game.join(r"dlc\dlc_01\0000"), &[("ui/x.xml", b"the DLC's", 0x30)]);
        let find = |names: &[&str]| {
            super::find(game, &names.iter().map(ToString::to_string).collect(), &|_, _| Ok(())).unwrap()
        };
        assert_eq!((find(&["*.css"])["*.css"].len(), find(&["h*.css"]).len(), find(&["x*.css"]).len()), (2, 1, 0));
        assert_eq!(find(&["*.css", "hud.css"]).len(), 2, "one asked for twice");
        let found = find(&["hud.css", "gone.xml"]);
        assert_eq!(found.len(), 1);
        let read = |name: &str| {
            let files = find(&[name]).remove(name).unwrap().into_iter();
            files.map(|p| (p.path.clone(), p.read().unwrap())).collect::<Vec<_>>()
        };
        assert_eq!(
            read("hud.css"),
            [(r"ui\menu\hud.css".into(), b"new".to_vec()), (r"gamedata\hud.css".into(), text.clone())]
        );
        assert_eq!(read("x.xml"), [(r"ui\x.xml".into(), b"the DLC's".to_vec())]);
        std::fs::remove_dir_all(game.join("dlc")).unwrap();
        assert_eq!(read("x.xml"), [(r"ui\x.xml".into(), text)]);

        std::fs::write(game.join(r"0001\0.pamt"), b"another layout").unwrap();
        let error = super::find(game, &HashSet::from(["x.xml".into()]), &|_, _| Ok(())).unwrap_err();
        assert!(error.to_string().contains("laid out"), "{error}");
    }

    /// How long the marks of all files that mods bring take: `STROMA_GAME_EXE` names the game's exe, `STROMA_MODS` a folder
    /// of mods.
    #[test]
    #[ignore = "needs the game and mods"]
    fn marks_of_what_real_mods_bring() {
        let exe = std::env::var("STROMA_GAME_EXE").expect("STROMA_GAME_EXE names the game's exe");
        let game = Path::new(&exe).ancestors().nth(2).expect("(in bin64)");
        let mods = std::env::var("STROMA_MODS").expect("STROMA_MODS names a folder of mods");
        let mut paths = Vec::new();
        for folder in std::fs::read_dir(mods).unwrap() {
            let folder = folder.unwrap().path();
            let mut open = vec![folder.clone()];
            while let Some(dir) = open.pop() {
                for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        open.push(path);
                    } else {
                        paths.push(path.strip_prefix(&folder).unwrap().to_string_lossy().into_owned());
                    }
                }
            }
        }
        for _ in 0..2 {
            let start = std::time::Instant::now();
            let marks = marks(game, &paths).unwrap();
            println!("{} of {} files in {:?}", marks.len(), paths.len(), start.elapsed());
        }
    }

    /// On the game itself: `STROMA_GAME_EXE` names its exe. Run after each game update (`--ignored`).
    #[test]
    #[ignore = "needs the game"]
    fn the_installed_games_packs_are_known() {
        let exe = std::env::var("STROMA_GAME_EXE").expect("STROMA_GAME_EXE names the game's exe");
        let game = Path::new(&exe).ancestors().nth(2).expect("(in bin64)");
        let names = ["hudoverpanel.css", "phm_description_player_kliff.xml", "common_lower_branchset.paac"];
        let start = std::time::Instant::now();
        let found = find(game, &names.iter().map(ToString::to_string).collect(), &|_, _| Ok(())).unwrap();
        println!("found in {:?}", start.elapsed());
        let start = std::time::Instant::now();
        let tops = kinds(game).unwrap().tops;
        println!("tops in {:?}: {tops:?}", start.elapsed());
        for known in crate::dmm::GAME_ROOTS {
            assert!(tops.contains(*known), "{known}");
        }
        for name in names {
            for file in found.get(name).expect(name) {
                let bytes = file.read().unwrap();
                println!("{} {} {}", file.path, bytes.len(), String::from_utf8_lossy(&bytes[..40]).escape_debug());
                assert!(file.flags & COMPRESSED == 0 || bytes.len() == file.size as usize);
            }
        }
    }
}
