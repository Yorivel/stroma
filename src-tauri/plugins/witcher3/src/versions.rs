//! Earlier versions of the game's scripts, and mods made for one of them. A mod brings a whole copy of a script it changes;
//! once an update of the game has changed that script too, the copy takes the update out of it, and other scripts that need it
//! no longer compile: the game doesn't start.
//!
//! So a copy is compared with each version there was. Where it is closer to an earlier one than to the installed one, that is
//! what the mod was made from, and what the update changed is put into it ([`carried`]).
//!
//! What is known of a version is a number for each line of its scripts, enough to tell which lines are the same, and none of
//! the game's text. Versions from before Stroma came to a PC are in `versions\\`; each one a launch finds is kept in
//! `Generated\\Known Scripts\\` ([`remember`]) for the updates to come.

use std::collections::{HashMap, HashSet};
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use stroma_game_api::{io, packed::hash, Result};

use stroma_game_api::text::text_of;
use stroma_red_scripts::merge::{matches, merge_by, plain, Judge};
use stroma_red_scripts::whole::renamed;

/// The scripts that later versions changed, as they were in: 1.32 (the classic game), 4.04 (the last one before the Remaster)
/// and 5.01 (October 2026). Most mods were made for one of the first two.
const SHIPPED: &[u8] = include_bytes!("../versions/earlier.bin");
const MAGIC: &[u8] = b"W3LINES1";
/// Of a file with several versions, in which a script is told by what differs from the version before.
const SEVERAL: &[u8] = b"W3LINES2";
const FOLDER: &str = "Known Scripts";
/// How many versions are kept.
const MOST: usize = 8;

/// The lines of a version's scripts, by the scripts' paths (lower case).
type Version = HashMap<String, Vec<u32>>;

/// The versions there were.
pub struct Versions {
    all: Vec<Version>,
    /// What the files they were read from are known by.
    stamp: u64,
}

/// A line's number: what stands between its words doesn't count.
fn number(line: &str) -> u32 {
    let hash = hash(&plain(line));
    u32::try_from((hash ^ (hash >> 32)) & 0xFFFF_FFFF).unwrap_or_default()
}

/// What is left of a file's bytes.
struct Rest<'a>(&'a [u8]);

impl<'a> Rest<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, left) = self.0.split_at_checked(count)?;
        self.0 = left;
        Some(taken)
    }

    fn number(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?) as usize)
    }

    fn name(&mut self) -> Option<String> {
        let length = self.number()?;
        String::from_utf8(self.take(length)?.to_vec()).ok()
    }

    fn lines(&mut self) -> Option<Vec<u32>> {
        let count = self.number()?.checked_mul(4)?;
        Some(self.take(count)?.as_chunks::<4>().0.iter().map(|four| u32::from_le_bytes(*four)).collect())
    }
}

fn read(bytes: &[u8]) -> Option<Version> {
    let mut rest = Rest(bytes.strip_prefix(MAGIC)?);
    let mut version = HashMap::new();
    while !rest.0.is_empty() {
        version.insert(rest.name()?, rest.lines()?);
    }
    Some(version)
}

/// The versions in a file of several.
fn read_several(bytes: &[u8]) -> Option<Vec<Version>> {
    let mut rest = Rest(bytes.strip_prefix(SEVERAL)?);
    let mut all = vec![Version::new(); rest.number()?.min(MOST)];
    while !rest.0.is_empty() {
        let name = rest.name()?;
        let mut before: Vec<u32> = Vec::new();
        for _ in 0..rest.number()? {
            let version = all.get_mut(rest.number()?)?;
            let mut lines = Vec::new();
            // (each part: lines of the version before, by their place and number, and new ones)
            for _ in 0..rest.number()? {
                let (start, count) = (rest.number()?, rest.number()?);
                lines.extend(before.get(start..start.checked_add(count)?)?);
                lines.extend(rest.lines()?);
            }
            version.insert(name.clone(), lines.clone());
            before = lines;
        }
    }
    Some(all)
}

fn write<'a>(scripts: impl Iterator<Item = (&'a str, String)>) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    let put = |number: usize| u32::try_from(number).unwrap_or_default().to_le_bytes();
    for (name, text) in scripts {
        bytes.extend(put(name.len()));
        bytes.extend(name.as_bytes());
        bytes.extend(put(text.lines().count()));
        bytes.extend(text.lines().flat_map(|line| number(line).to_le_bytes()));
    }
    bytes
}

/// Those read last: there are up to [`MOST`] versions, each with a number for all lines of the game's scripts.
static READ: Mutex<Option<Arc<Versions>>> = Mutex::new(None);

impl Versions {
    /// Those read last, for who isn't told the folder; at least those that come with Stroma.
    pub fn at_hand() -> Arc<Self> {
        let last = READ.lock().unwrap_or_else(PoisonError::into_inner).clone();
        last.unwrap_or_else(|| Self::known(Path::new("")))
    }

    /// Those known on this PC; `kept`: the folder [`remember`] gets.
    pub fn known(kept: &Path) -> Arc<Self> {
        let there = std::fs::read_dir(kept.join(FOLDER)).into_iter().flatten().flatten().map(|entry| entry.path());
        let mut there: Vec<_> = there.map(|path| (path.to_string_lossy().into_owned(), path)).collect();
        there.sort();
        let stamp = stamp(&there);
        let mut last = READ.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(last) = last.as_ref().filter(|last| last.stamp == stamp) {
            return last.clone();
        }
        let there = there.iter().filter_map(|(_, path)| read(&std::fs::read(path).ok()?));
        let all = read_several(SHIPPED).into_iter().flatten().chain(there).collect();
        let now = Arc::new(Self { all, stamp });
        *last = Some(now.clone());
        now
    }

    /// Another one once there are other versions.
    pub fn stamp(&self) -> u64 {
        self.stamp
    }

    /// The script `name` in each.
    fn of(&self, name: &str) -> impl Iterator<Item = &[u32]> {
        let name = name.to_lowercase();
        self.all.iter().filter_map(move |version| version.get(&name)).map(Vec::as_slice)
    }

    /// Whether the game's script `name` had this line in one of them.
    pub fn had(&self, name: &str, line: &str) -> bool {
        let number = number(line);
        self.of(name).any(|version| version.contains(&number))
    }

    /// `copy`, a mod's of the script `name`, with what the game changed since the version it was made from; None when it was
    /// made from the installed one, `own`.
    ///
    /// Where the update changed the same lines as the mod, the mod's are used, unless they call something that `is_there` no
    /// more.
    pub fn carried(&self, name: &str, own: &str, copy: &str, is_there: &dyn Fn(&str) -> bool) -> Option<Carried> {
        let numbers = |text: &str| text.lines().map(number).collect::<Vec<_>>();
        let (now, its) = (numbers(own), numbers(copy));
        let apart = |version: &[u32]| version.len() + its.len() - 2 * matches(version, &its).len();
        let earlier = self.of(name).filter(|version| *version != now);
        let (old, distance) = earlier.map(|version| (version, apart(version))).min_by_key(|(_, distance)| *distance)?;
        if distance >= apart(&now) {
            return None;
        }
        // (the earlier version's text, by the lines that are still in one of the two; those that both changed are in neither)
        let (own_lines, its_lines): (Vec<&str>, Vec<&str>) = (own.lines().collect(), copy.lines().collect());
        let mut text: Vec<Option<&str>> = vec![None; old.len()];
        for (version, lines) in [(&its, &its_lines), (&now, &own_lines)] {
            for (at, there) in matches(old, version) {
                text[at] = Some(lines[there]);
            }
        }
        let moved: HashMap<u32, &str> =
            its.iter().copied().zip(its_lines).chain(now.iter().copied().zip(own_lines)).collect();
        let line = |(text, number): (Option<&str>, &u32)| match text.or_else(|| moved.get(number).copied()) {
            Some(line) => line.to_owned(),
            None => format!("\u{1}{number}"),
        };
        let old = text.into_iter().zip(old).map(line).collect::<Vec<_>>().join("\n");
        let copy = renamed(copy, &old, own, is_there);
        // (the game's lines in it, also those of another version than the one it is closest to)
        let known: HashSet<u32> = self.of(name).flatten().copied().collect();
        let games = copy.lines().filter(|line| known.contains(&number(line))).chain(old.lines());
        let games = games.collect::<Vec<_>>().join("\n");
        let gone = stroma_red_scripts::functions::called(&games).into_iter().filter(|name| !is_there(name)).collect();
        let merged = merge_by(&old, &[&copy, own], own, &Update { is_there, gone });
        let (mut both, mut without) = (Vec::new(), Vec::new());
        for clash in merged.clashes {
            let list = if clash.mods[0].0 == 0 { &mut both } else { &mut without };
            let function = match (clash.function, clash.line) {
                (Some(function), _) => function,
                (None, 0) => "all of it".to_owned(),
                (None, _) => "its first lines".to_owned(),
            };
            if !list.contains(&function) {
                list.push(function);
            }
        }
        Some(Carried { text: merged.text, both, without })
    }
}

/// A mod's copy of a script, brought to the installed version.
#[derive(Debug, PartialEq, Eq)]
pub struct Carried {
    /// The script.
    pub text: String,
    /// The functions in which the mod and the game's update changed the same lines: the mod's are in it.
    pub both: Vec<String>,
    /// Those that are the game's, as the mod's called what the game has no more.
    pub without: Vec<String>,
}

/// Judges between a mod and an update of the game.
struct Update<'a> {
    /// Whether there is a function of this name.
    is_there: &'a dyn Fn(&str) -> bool,
    /// The functions that earlier versions' scripts called and that are there no more.
    gone: HashSet<String>,
}

impl Judge for Update<'_> {
    fn is_stale(&self, function: &str) -> bool {
        !self.gone.is_empty() && !stroma_red_scripts::functions::called(function).is_disjoint(&self.gone)
    }

    fn fits(&self, function: &str) -> bool {
        stroma_red_scripts::functions::called(function).iter().all(|name| (self.is_there)(name))
    }
}

/// The scripts in `dir`, by their paths in it (lower case), sorted; and what they are known by ([`stamp`]).
pub(crate) fn scripts(dir: &Path) -> Result<(Vec<(String, PathBuf)>, u64)> {
    let (mut found, mut folders) = (Vec::new(), vec![dir.to_owned()]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).map_err(io("read", &folder))? {
            let entry = entry.map_err(io("read", &folder))?;
            let path = entry.path();
            if entry.file_type().map_err(io("read", &path))?.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|end| end.eq_ignore_ascii_case("ws")) {
                let name = path.strip_prefix(dir).unwrap_or(&path).to_string_lossy().to_lowercase();
                // (the folder's list has them already: asking each file takes ten times as long)
                found.push((name, path, entry.metadata().ok()));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let stamp = stamp_of(found.iter().map(|(name, _, facts)| (name.as_str(), facts.as_ref())));
    Ok((found.into_iter().map(|(name, path, _)| (name, path)).collect(), stamp))
}

/// What `files` are known by, their sizes and dates: an update writes them anew.
pub fn stamp(files: &[(String, PathBuf)]) -> u64 {
    let facts: Vec<_> = files.iter().map(|(_, path)| std::fs::metadata(path).ok()).collect();
    stamp_of(files.iter().zip(&facts).map(|((name, _), facts)| (name.as_str(), facts.as_ref())))
}

fn stamp_of<'a>(files: impl Iterator<Item = (&'a str, Option<&'a Metadata>)>) -> u64 {
    let each = files.map(|(name, facts)| {
        let changed = facts.and_then(|facts| facts.modified().ok()?.duration_since(UNIX_EPOCH).ok());
        format!("{name} {} {}", facts.map_or(0, Metadata::len), changed.map_or(0, |time| time.as_secs()))
    });
    hash(&each.collect::<Vec<_>>().join("\n"))
}

/// Keeps the installed version's scripts (in `dir`) in `kept`, unless it is there: for the mods made from them, once the game
/// is updated.
///
/// # Errors
/// A script that can't be read, or the file not written.
pub fn remember(dir: &Path, kept: &Path) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let (scripts, stamp) = scripts(dir)?;
    let folder = kept.join(FOLDER);
    let file = folder.join(format!("{stamp:016x}.bin"));
    if file.is_file() {
        return Ok(());
    }
    let read =
        |(name, path): &(String, PathBuf)| Ok((name.clone(), text_of(&std::fs::read(path).map_err(io("read", path))?)));
    let texts = scripts.iter().map(read).collect::<Result<Vec<_>>>()?;
    std::fs::create_dir_all(&folder).map_err(io("create", &folder))?;
    let new = file.with_extension("new");
    let bytes = write(texts.iter().map(|(name, text)| (name.as_str(), text.clone())));
    std::fs::write(&new, bytes).map_err(io("write", &new))?;
    std::fs::rename(&new, &file).map_err(io("write", &file))?;
    // (the oldest ones go)
    let there = std::fs::read_dir(&folder).map_err(io("read", &folder))?.flatten();
    let mut there: Vec<_> =
        there.filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path()))).collect();
    there.sort();
    for (_, old) in there.iter().rev().skip(MOST) {
        let _ = std::fs::remove_file(old);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "class A\n{\n\tvar a : int;\n\n\tfunction One()\n\t{\n\t\tx = 1;\n\t\ty = 2;\n\t}\n\n\tfunction Two()\n\t{\n\t\tz = 3;\n\t}\n}\n";

    fn versions(text: &str) -> Versions {
        Versions { all: vec![read(&write([(r"game\a.ws", text.to_owned())].into_iter())).unwrap()], stamp: 0 }
    }

    #[test]
    fn a_mod_for_an_earlier_version_gets_what_the_update_changed() {
        let known = versions(OLD);
        let new = OLD.replace("a : int;\n", "a : int;\n\tvar b : int;\n").replace("z = 3", "z = 4");
        let of_mod = OLD.replace("x = 1;", "x = 100;");
        let carried = known.carried(r"Game\A.ws", &new, &of_mod, &|_| true).unwrap();
        assert_eq!(carried.text.replace("\r\n", "\n"), new.replace("x = 1;", "x = 100;"));
        assert_eq!(carried.both, Vec::<String>::new());
        // (one made for the installed version, a script that isn't known, and one no update changed)
        assert_eq!(known.carried(r"game\a.ws", &new, &new.replace("x = 1;", "x = 100;"), &|_| true), None);
        assert_eq!(known.carried(r"game\b.ws", &new, &of_mod, &|_| true), None);
        assert_eq!(known.carried(r"game\a.ws", OLD, &of_mod, &|_| true), None);
    }

    #[test]
    fn where_both_changed_a_line_the_mods_is_used_and_told() {
        let new = OLD.replace("z = 3", "z = 4").replace("a : int;\n", "a : int;\n\tvar b : int;\n");
        let carried = versions(OLD).carried(r"game\a.ws", &new, &OLD.replace("z = 3", "z = 5"), &|_| true).unwrap();
        assert_eq!(carried.text.replace("\r\n", "\n"), new.replace("z = 4", "z = 5"));
        assert_eq!(carried.both, ["Two"]);
        // (the mod calls what the update took out: the function stays the game's)
        let new = OLD.replace("z = 3;", "New();").replace("a : int;", "a : float; // now");
        let there = |name: &str| name != "Gone";
        let copy = OLD.replace("z = 3;", "Gone();").replace("x = 1", "x = 9");
        let carried = versions(OLD).carried(r"game\a.ws", &new, &copy, &there).unwrap();
        assert_eq!(carried.text.replace("\r\n", "\n"), new.replace("x = 1", "x = 9"));
        assert_eq!((carried.both.len(), carried.without), (0, vec!["Two".to_owned()]));
    }

    #[test]
    fn each_version_a_launch_finds_is_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, kept) = (tmp.path().join("scripts"), tmp.path().join("Generated"));
        std::fs::create_dir_all(dir.join("game")).unwrap();
        let keep = |text: &str| {
            std::fs::write(dir.join(r"game\A.ws"), text).unwrap();
            remember(&dir, &kept).unwrap();
            remember(&dir, &kept).unwrap();
            std::fs::read_dir(kept.join(FOLDER)).unwrap().count()
        };
        assert_eq!((keep(OLD), keep(&OLD.replace("z = 3", "z = 44"))), (1, 2));
        let copy = OLD.replace("x = 1;", "x = 100;");
        let carried =
            Versions::known(&kept).carried(r"game\a.ws", &OLD.replace("z = 3", "z = 44"), &copy, &|_| true).unwrap();
        assert!(carried.text.contains("z = 44") && carried.text.contains("x = 100"));
        remember(&tmp.path().join("none"), &kept).unwrap();
    }

    #[test]
    fn the_versions_that_ship_can_be_read() {
        let shipped = read_several(SHIPPED).unwrap();
        let actor = |version: &Version| version[r"game\actor.ws"].len();
        assert_eq!(shipped.iter().map(|version| actor(version) > 5000).collect::<Vec<_>>(), [true; 3]);
        assert!(read(b"W3LINES1\x05\0\0\0ab").is_none(), "cut short");
        assert!(read_several(&SHIPPED[..SHIPPED.len() - 1]).is_none(), "cut short");
        assert!(read(b"something else").is_none());
    }

    /// The scripts `name` of several versions, the oldest first, as [`read_several`] reads them.
    fn write_several(name: &str, versions: &[(usize, Vec<u32>)]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let put = |bytes: &mut Vec<u8>, number: usize| bytes.extend(u32::try_from(number).unwrap().to_le_bytes());
        put(&mut bytes, name.len());
        bytes.extend(name.as_bytes());
        put(&mut bytes, versions.len());
        let mut before: &[u32] = &[];
        for (which, lines) in versions {
            let mut parts: Vec<(usize, usize, Vec<u32>)> = vec![(0, 0, Vec::new())];
            let mut same = matches(before, lines).into_iter().peekable();
            for (at, line) in lines.iter().enumerate() {
                let Some((from, _)) = same.next_if(|(_, there)| *there == at) else {
                    parts.last_mut().unwrap().2.push(*line);
                    continue;
                };
                match parts.last_mut() {
                    Some((start, count, new)) if new.is_empty() && *start + *count == from => *count += 1,
                    _ => parts.push((from, 1, Vec::new())),
                }
            }
            put(&mut bytes, *which);
            put(&mut bytes, parts.len());
            for (start, count, new) in parts {
                put(&mut bytes, start);
                put(&mut bytes, count);
                put(&mut bytes, new.len());
                bytes.extend(new.iter().flat_map(|line| line.to_le_bytes()));
            }
            before = lines;
        }
        bytes
    }

    #[test]
    fn several_versions_are_told_by_what_differs() {
        let versions = [(0, vec![1, 2, 3, 4, 5]), (1, vec![1, 2, 9, 4, 5, 6]), (2, vec![4, 5])];
        let mut bytes = SEVERAL.to_vec();
        bytes.extend(3_u32.to_le_bytes());
        bytes.extend(write_several("a.ws", &versions));
        bytes.extend(write_several("b.ws", &versions[1..2]));
        let read = read_several(&bytes).unwrap();
        for (which, lines) in &versions {
            assert_eq!(read[*which]["a.ws"], *lines);
        }
        assert_eq!((read[0].len(), read[1]["b.ws"].len()), (1, 6));
    }

    /// Writes `STROMA_W3_OUT`: the scripts in the folders `STROMA_W3_OLD` (the oldest version first, `;` between them) whose
    /// code is another in `STROMA_W3_NEW`, as [`SHIPPED`] has them.
    #[test]
    #[ignore = "needs earlier versions of the game's scripts"]
    fn write_versions() {
        let new = PathBuf::from(std::env::var_os("STROMA_W3_NEW").unwrap());
        let old = std::env::var("STROMA_W3_OLD").unwrap();
        let text = |path: &Path| std::fs::read(path).map(|bytes| text_of(&bytes)).ok();
        let code = |text: &str| -> Vec<String> {
            let lines = stroma_red_scripts::functions::code_lines(text);
            lines.iter().map(|line| plain(line)).filter(|line| !line.is_empty()).collect()
        };
        let mut all: std::collections::BTreeMap<String, Vec<(usize, Vec<u32>)>> = std::collections::BTreeMap::new();
        for (which, folder) in old.split(';').enumerate() {
            for (name, path) in scripts(Path::new(folder)).unwrap().0 {
                let (its, Some(now)) = (text(&path).unwrap(), text(&new.join(&name))) else {
                    println!("{which}: {name} is gone");
                    continue;
                };
                if code(&its) != code(&now) {
                    all.entry(name).or_default().push((which, its.lines().map(number).collect()));
                }
            }
        }
        let mut bytes = SEVERAL.to_vec();
        bytes.extend(u32::try_from(old.split(';').count()).unwrap().to_le_bytes());
        bytes.extend(all.iter().flat_map(|(name, versions)| write_several(name, versions)));
        println!("{} scripts, {} bytes", all.len(), bytes.len());
        std::fs::write(std::env::var_os("STROMA_W3_OUT").unwrap(), bytes).unwrap();
    }
}
