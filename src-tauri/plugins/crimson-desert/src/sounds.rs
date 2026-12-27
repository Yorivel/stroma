//! The game's sound banks (`.bnk`, Wwise's), fitted to the sounds mods replace.
//!
//! A sound with a number for a name (`sound\windows\media\english(us)\694728398.wem`) is played by way of the banks that name
//! it, and each says how long it is. Mods bring the sounds alone, so with one of another length the banks are wrong: it goes
//! silent or is cut short. Stroma makes the banks anew with what is true for the new one. Lines by name
//! (`sound\windows\english(us)\*.wem`) are in no bank.
//!
//! All of this is from the game's own files, where it holds for each of the 3450 banks and every sound they name:
//!
//! - A bank is a row of chunks (four letters, a length): `DIDX` (the sounds inside it: number, start in `DATA`, length), `DATA` (those,
//!   each at a multiple of 16) and `HIRC` (its objects). Of those a sound (kind 2) and a music track (kind 11) name sources: the
//!   plugin that plays it, a kind, the sound's number, a length, and whether it is one of the language's.
//! - **Where a source's file is:** `media\` beside the bank, or beside the languages' folders, with the bank's language in the
//!   path when it is one of its.
//! - **Kind 0** is played from memory: the length is the file's. When the sound is inside the bank there is no file; a mod's is
//!   put in there.
//! - **Kind 1** is played from its file, and begins with what the bank has of it: the file's own beginning, with the length of that.
//! - **Kind 2** is played from its file alone: the length isn't the file's, and stays.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use stroma_game_api::{io, Content, Made, Making, Result};

use crate::make::{read, Does, Places, Target};
use crate::packs::{self, Packed};

/// The banks, as they are looked up in the packs.
pub(crate) const BANKS: &str = "*.bnk";
/// The layout known, by the number it has in Wwise.
const VERSION: u32 = 150;
/// What each sound inside a bank starts at a multiple of.
const STEP: usize = 16;

/// Whether the packed file at `path` is a sound that banks name.
pub(crate) fn is_sound(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let number = path.rsplit('\\').next().and_then(|name| name.strip_suffix(".wem"));
    path.contains("\\media\\") && number.is_some_and(|n| n.parse::<u32>().is_ok())
}

/// The folder a bank's sounds are looked for from, and its language: `sound\windows\korean\1.bnk` is `sound\windows` and `korean`.
fn home(bank: &str) -> Option<(&str, Option<&str>)> {
    let folder = bank.rsplit_once('\\')?.0;
    let base = folder.find("\\windows").map(|at| at + "\\windows".len())?;
    let language = folder[base..].strip_prefix('\\');
    Some((&folder[..base], language))
}

/// The banks that name a sound a mod replaces go into `making`, fitted to it.
///
/// # Errors
/// A mod's sound or one of the game's packs that can't be read.
pub(crate) fn fit(targets: &BTreeMap<String, Target>, places: &Places, making: &mut Making) -> Result<()> {
    let winner = |target: &Target| {
        let last = target.files.iter().rev().find(|f| matches!(f.2, Does::Replace));
        last.map(|f| f.0.source.clone())
    };
    let sounds: HashMap<&str, PathBuf> =
        targets.iter().filter(|(key, _)| is_sound(key)).filter_map(|(k, t)| Some((k.as_str(), winner(t)?))).collect();
    let folders: HashSet<&str> = sounds.keys().filter_map(|key| Some(key.rsplit_once('\\')?.0)).collect();
    let (mut packs, mut strange) = (HashMap::new(), false);
    for bank in places.named_so(BANKS) {
        let Some((base, language)) = home(&bank.path) else { continue };
        let folder = |own: bool| match language.filter(|_| own) {
            Some(language) => format!("{base}\\media\\{language}"),
            None => format!("{base}\\media"),
        };
        if !folders.contains(folder(true).as_str()) && !folders.contains(folder(false).as_str()) {
            continue;
        }
        let new =
            |source: &Source| sounds.get(format!("{}\\{}.wem", folder(source.of_language), source.sound).as_str());
        // (a mod may bring the bank too, for its own sounds: those of others are fitted into that)
        let target = targets.get(&bank.path);
        // (and what is made of it already, by a mod's byte patches, stays)
        let path = target.map_or(&bank.path, |target| &target.path);
        let there = making.made.iter().position(|made| made.path.eq_ignore_ascii_case(path));
        let brought = match there.map(|at| &making.made[at].content) {
            Some(Content::Bytes(bytes)) => Some(bytes.clone()),
            Some(Content::Same(from) | Content::Copy(from)) => Some(read(from)?),
            Some(Content::Made(_)) | None => target.and_then(winner).map(|from| read(&from)).transpose()?,
        };
        // (most banks name none of them, and what is in them is large: that is read only for the others)
        let head = if brought.is_some() { None } else { Some(head(bank, &mut packs)?) };
        let sources = |bytes: &[u8]| Some(Bank::of(bytes)?.sources().iter().any(|s| new(s).is_some()));
        match sources(brought.as_deref().or(head.as_deref()).unwrap_or_default()) {
            None => strange = true,
            Some(false) => {}
            Some(true) => {
                let from_game = brought.is_none();
                let bytes = brought.map_or_else(|| bank.read(), Ok)?;
                let Some(made) = fitted(&bytes, &new)? else { continue };
                if let Some(at) = there {
                    making.made[at].content = Content::Bytes(made);
                    continue;
                }
                making.made.push(Made {
                    path: path.clone(),
                    content: Content::Bytes(made),
                    from: if from_game { vec![packs::GROUPS.to_owned()] } else { Vec::new() },
                });
            }
        }
    }
    if strange {
        making.notes.push(
            "Sounds of another length than the game's may be cut short or silent: some of its sound banks are laid out in a way this \
             version of Stroma doesn't know"
                .into(),
        );
    }
    Ok(())
}

/// The game's `bank` without the sounds in it. `packs`: those that are open.
fn head(bank: &Packed, packs: &mut HashMap<PathBuf, File>) -> Result<Vec<u8>> {
    if bank.flags != 0 || bank.stored != bank.size {
        return bank.read();
    }
    let failed = || io("read", &bank.paz);
    if !packs.contains_key(&bank.paz) {
        packs.insert(bank.paz.clone(), File::open(&bank.paz).map_err(io("open", &bank.paz))?);
    }
    let Some(pack) = packs.get_mut(&bank.paz) else { return bank.read() };
    let (mut at, end) = (u64::from(bank.offset), u64::from(bank.offset) + u64::from(bank.size));
    let mut head = Vec::new();
    while at + 8 <= end {
        let mut start = [0; 8];
        pack.seek(SeekFrom::Start(at)).and_then(|_| pack.read_exact(&mut start)).map_err(failed())?;
        let len = u64::from(number(&start, 4).unwrap_or_default());
        if at + 8 + len > end {
            break; // (not laid out so: what is there says it)
        }
        if &start[..4] != b"DATA" {
            head.extend(start);
            pack.by_ref().take(len).read_to_end(&mut head).map_err(failed())?;
        }
        at += 8 + len;
    }
    Ok(head)
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// A sound as one of a bank's objects names it.
#[derive(Debug, Clone, Copy)]
struct Source {
    /// Where its length is in `HIRC`.
    length_at: usize,
    sound: u32,
    kind: u8,
    of_language: bool,
}

/// A bank's chunks.
struct Bank<'a>(Vec<(&'a [u8], &'a [u8])>);

impl<'a> Bank<'a> {
    /// None when it isn't laid out as known.
    fn of(bytes: &'a [u8]) -> Option<Self> {
        let (mut at, mut chunks) = (0, Vec::new());
        while at < bytes.len() {
            let len = number(bytes, at + 4)? as usize;
            chunks.push((&bytes[at..at + 4], bytes.get(at + 8..(at + 8).checked_add(len)?)?));
            at += 8 + len;
        }
        let bank = Self(chunks);
        (number(bank.chunk(b"BKHD"), 0)? == VERSION && bank.objects().is_some()).then_some(bank)
    }

    fn chunk(&self, name: &[u8]) -> &'a [u8] {
        self.0.iter().find(|c| c.0 == name).map_or(&[], |c| c.1)
    }

    /// The sounds inside: number, start in `DATA`, length.
    fn inside(&self) -> Vec<(u32, usize, usize)> {
        let (entries, _) = self.chunk(b"DIDX").as_chunks::<12>();
        entries.iter().filter_map(|e| Some((number(e, 0)?, number(e, 4)? as usize, number(e, 8)? as usize))).collect()
    }

    fn sources(&self) -> Vec<Source> {
        self.objects().unwrap_or_default()
    }

    /// The sources its objects name; None when they aren't laid out as known.
    fn objects(&self) -> Option<Vec<Source>> {
        const SOUND: u8 = 2;
        const TRACK: u8 = 11;
        const EACH: usize = 14;
        let all = self.chunk(b"HIRC");
        let mut sources = Vec::new();
        if all.is_empty() {
            return Some(sources);
        }
        let mut at = 4;
        for _ in 0..number(all, 0)? {
            let (kind, len) = (*all.get(at)?, number(all, at + 1)? as usize);
            let object = at + 5;
            let end = object.checked_add(len).filter(|end| *end <= all.len())?;
            // (a sound: its own number, then its source; a track: its number, a byte, how many, then them)
            let (first, count) = match kind {
                SOUND => (object + 4, 1),
                TRACK => (object + 9, number(all, object + 5)? as usize),
                _ => (object, 0),
            };
            for source in (0..count).map(|n| first + n * EACH) {
                if source + EACH > end {
                    return None;
                }
                sources.push(Source {
                    length_at: source + 9,
                    sound: number(all, source + 5)?,
                    kind: all[source + 4],
                    of_language: all[source + 13] & 1 != 0,
                });
            }
            at = end;
        }
        Some(sources)
    }
}

/// `bank` with what is true for the sounds that `new` has another file for; None when nothing in it has to change.
fn fitted<'n>(bank: &[u8], new: &dyn Fn(&Source) -> Option<&'n PathBuf>) -> Result<Option<Vec<u8>>> {
    let Some(parts) = Bank::of(bank) else { return Ok(None) };
    let (inside, data) = (parts.inside(), parts.chunk(b"DATA"));
    let had = |sound: u32| {
        let (_, at, len) = inside.iter().find(|i| i.0 == sound)?;
        data.get(*at..at.checked_add(*len)?)
    };
    let mut objects = parts.chunk(b"HIRC").to_vec();
    let mut put: HashMap<u32, Vec<u8>> = HashMap::new();
    for source in parts.sources() {
        let Some(from) = new(&source) else { continue };
        let length = match (source.kind, had(source.sound)) {
            (0, None) => std::fs::metadata(from).map_err(io("read", from))?.len(),
            (0 | 1, Some(old)) => {
                if let std::collections::hash_map::Entry::Vacant(place) = put.entry(source.sound) {
                    place.insert(in_bank(read(from)?, (source.kind == 1).then_some(old)));
                }
                put[&source.sound].len() as u64
            }
            _ => continue,
        };
        // (no sound is that long)
        let Ok(length) = u32::try_from(length) else { continue };
        objects[source.length_at..source.length_at + 4].copy_from_slice(&length.to_le_bytes());
    }
    let (mut index, mut sounds) = (Vec::new(), Vec::new());
    for (sound, at, len) in &inside {
        let old = data.get(*at..at.saturating_add(*len)).unwrap_or_default();
        let content = put.get(sound).map_or(old, Vec::as_slice);
        sounds.resize(sounds.len().next_multiple_of(STEP), 0);
        let (Ok(start), Ok(len)) = (u32::try_from(sounds.len()), u32::try_from(content.len())) else { return Ok(None) };
        index.extend([*sound, start, len].map(u32::to_le_bytes).concat());
        sounds.extend(content);
    }
    let mut made = Vec::with_capacity(bank.len());
    for (name, chunk) in &parts.0 {
        let chunk = match *name {
            b"HIRC" => &objects,
            b"DIDX" if !put.is_empty() => &index,
            b"DATA" if !put.is_empty() => &sounds,
            _ => *chunk,
        };
        let Ok(len) = u32::try_from(chunk.len()) else { return Ok(None) };
        made.extend(*name);
        made.extend(len.to_le_bytes());
        made.extend(chunk);
    }
    Ok((made != bank).then_some(made))
}

/// What a bank has of `sound`: all of it, or, where it had only the beginning `old` of the one before, as much of this one's.
fn in_bank(mut sound: Vec<u8>, old: Option<&[u8]>) -> Vec<u8> {
    if let Some(old) = old {
        let played = old.len() - data_at(old).unwrap_or(0).min(old.len());
        sound.truncate(data_at(&sound).unwrap_or(0) + played);
    }
    sound
}

/// Where what is played starts in a `.wem` (a RIFF file).
fn data_at(sound: &[u8]) -> Option<usize> {
    let mut at = 12;
    while sound.get(at..at + 4)? != b"data" {
        let len = number(sound, at + 4)? as usize;
        at = (at + 8).checked_add(len)?.checked_next_multiple_of(2)?;
    }
    Some(at + 8)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A bank with `inside`, and an object for each of `sources`: the sound, its kind, its length, whether it is the language's.
    /// The last one is a music track's.
    pub(crate) fn bank(inside: &[(u32, &[u8])], sources: &[(u32, u8, usize, bool)]) -> Vec<u8> {
        let len = |bytes: &[u8]| u32::try_from(bytes.len()).unwrap().to_le_bytes();
        let chunk = |name: &[u8], bytes: &[u8]| [name, &len(bytes), bytes].concat();
        let (mut index, mut data) = (Vec::new(), Vec::new());
        for (sound, bytes) in inside {
            data.resize(data.len().next_multiple_of(STEP), 0);
            index.extend([sound.to_le_bytes(), len(&data), len(bytes)].concat());
            data.extend(*bytes);
        }
        let count = u32::try_from(sources.len() + 1).unwrap();
        // (an object of another kind first)
        let mut objects = [&count.to_le_bytes()[..], &[7, 3, 0, 0, 0, 9, 9, 9]].concat();
        for (n, (sound, kind, length, own)) in sources.iter().enumerate() {
            let length = u32::try_from(*length).unwrap().to_le_bytes();
            let source =
                [&[1, 0, 4, 0, *kind][..], &sound.to_le_bytes(), &length, &[u8::from(*own)], b"the rest"].concat();
            let track = n + 1 == sources.len();
            let start: &[u8] = if track { &[5, 5, 5, 5, 0, 1, 0, 0, 0] } else { &[5, 5, 5, 5] };
            let object = [start, &source].concat();
            objects.extend([&[if track { 11 } else { 2 }][..], &len(&object), &object].concat());
        }
        let held = [chunk(b"DIDX", &index), chunk(b"DATA", &data)].concat();
        let held = if inside.is_empty() { Vec::new() } else { held };
        [chunk(b"BKHD", &[&VERSION.to_le_bytes()[..], b"more"].concat()), held, chunk(b"HIRC", &objects)].concat()
    }

    /// A sound: a head of `head` bytes, then what is played.
    fn sound(head: usize, played: &[u8]) -> Vec<u8> {
        let len = |n: usize| u32::try_from(n).unwrap().to_le_bytes();
        let of = [&b"RIFF____WAVEfmt "[..], &len(head), &vec![1; head], b"data", &len(played.len()), played];
        of.concat()
    }

    fn fit_all(bank: &[u8], new: &[(u32, bool, Vec<u8>)]) -> Option<Vec<u8>> {
        let tmp = tempfile::tempdir().unwrap();
        let new: Vec<(u32, bool, PathBuf)> = new
            .iter()
            .map(|(id, own, bytes)| {
                let path = tmp.path().join(format!("{own}{id}.wem"));
                std::fs::write(&path, bytes).unwrap();
                (*id, *own, path)
            })
            .collect();
        fitted(bank, &|s| new.iter().find(|n| (n.0, n.1) == (s.sound, s.of_language)).map(|n| &n.2)).unwrap()
    }

    #[test]
    fn a_bank_says_what_is_true_for_a_mods_sounds() {
        let (whole, start) = (sound(4, b"all of it"), sound(4, b"its start"));
        let old = bank(
            &[(2, &whole), (3, &start), (4, b"stays")],
            &[
                (1, 0, 500, true),
                (1, 0, 600, false),
                (2, 0, whole.len(), false),
                (3, 1, start.len(), false),
                (4, 0, 5, false),
                (5, 2, 70, false),
                (1, 0, 500, true),
            ],
        );
        let (long, other) = (sound(6, &[7; 90]), sound(20, &[8; 90]));
        let made = fit_all(
            &old,
            &[(1, true, vec![0; 1234]), (2, false, long.clone()), (3, false, other.clone()), (5, false, vec![0; 99])],
        );
        let begins = &other[..data_at(&other).unwrap() + b"its start".len()];
        let new = bank(
            &[(2, &long), (3, begins), (4, b"stays")],
            &[
                (1, 0, 1234, true),
                (1, 0, 600, false),
                (2, 0, long.len(), false),
                (3, 1, begins.len(), false),
                (4, 0, 5, false),
                (5, 2, 70, false),
                (1, 0, 1234, true),
            ],
        );
        assert_eq!(made.unwrap(), new);

        assert_eq!(fit_all(&old, &[(1, true, vec![0; 500])]), None, "the same length");
        let short = sound(4, b"it");
        let made = fit_all(&old, &[(3, false, short.clone())]).unwrap();
        assert_eq!(Bank::of(&made).unwrap().inside()[1].2, short.len(), "all there is of it");
    }

    #[test]
    fn a_bank_laid_out_otherwise_is_left_alone() {
        let good = bank(&[], &[(1, 0, 500, true)]);
        assert!(Bank::of(&good).is_some());
        assert!(Bank::of(&good[..good.len() - 3]).is_none(), "cut short");
        let mut newer = good.clone();
        newer[8] += 1;
        assert!(Bank::of(&newer).is_none(), "another version");
        let mut odd = good.clone();
        let objects = good.len() - 5 - 9 - 14 - 8;
        odd[objects + 5 + 5] = 200;
        assert!(Bank::of(&odd).is_none(), "more sources than there is room for");
        assert_eq!(fit_all(&odd, &[(1, true, vec![0; 9])]), None);
    }

    #[test]
    fn what_banks_name_is_told_from_other_files() {
        assert!(is_sound(r"Sound\windows\media\english(us)\694728398.WEM"));
        assert!(is_sound(r"soundcommon\windows\media\1.wem"));
        assert!(!is_sound(r"sound\windows\english(us)\unique_kliff_0001.wem"));
        assert_eq!(home(r"sound\windows\korean\1.bnk"), Some((r"sound\windows", Some("korean"))));
        assert_eq!(home(r"soundcommon\windows\1.bnk"), Some((r"soundcommon\windows", None)));
    }
}
