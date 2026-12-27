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

use std::collections::HashMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

use stroma_game_api::{io, packed::hash, Result};

use crate::merge::{matches, merge_by, plain, text_of, Clash, Judge};

/// The scripts that later updates changed, as they were in: the build of October 2026.
const SHIPPED: &[&[u8]] = &[include_bytes!("../versions/2026-10.bin")];
const MAGIC: &[u8] = b"W3LINES1";
const FOLDER: &str = "Known Scripts";
/// How many versions are kept.
const MOST: usize = 8;

/// The lines of a version's scripts, by the scripts' paths (lower case).
type Version = HashMap<String, Vec<u32>>;

/// The versions there were.
pub struct Versions(Vec<Version>);

/// A line's number: what stands between its words doesn't count.
fn number(line: &str) -> u32 {
    let hash = hash(&plain(line));
    u32::try_from((hash ^ (hash >> 32)) & 0xFFFF_FFFF).unwrap_or_default()
}

fn read(bytes: &[u8]) -> Option<Version> {
    let mut rest = bytes.strip_prefix(MAGIC)?;
    let mut version = HashMap::new();
    let mut take = |count: usize| {
        let (taken, left) = rest.split_at_checked(count)?;
        rest = left;
        Some(taken)
    };
    while let Some(length) = take(4) {
        let length = u32::from_le_bytes(length.try_into().ok()?) as usize;
        let name = String::from_utf8(take(length)?.to_vec()).ok()?;
        let lines = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
        let lines = take(lines.checked_mul(4)?)?.as_chunks::<4>().0.iter().map(|four| u32::from_le_bytes(*four));
        version.insert(name, lines.collect());
    }
    Some(version)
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

impl Versions {
    /// Those known on this PC; `kept`: the folder [`remember`] gets.
    pub fn known(kept: &Path) -> Self {
        let there = std::fs::read_dir(kept.join(FOLDER)).into_iter().flatten().flatten();
        let there = there.filter_map(|entry| read(&std::fs::read(entry.path()).ok()?));
        Self(SHIPPED.iter().filter_map(|bytes| read(bytes)).chain(there).collect())
    }

    /// The script `name` in each.
    fn of(&self, name: &str) -> impl Iterator<Item = &[u32]> {
        let name = name.to_lowercase();
        self.0.iter().filter_map(move |version| version.get(&name)).map(Vec::as_slice)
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
        let merged = merge_by(&old, &[copy, own], &Update { is_there });
        let (mut both, mut without) = (Vec::new(), Vec::new());
        for clash in merged.clashes {
            let list = if clash.mods[0].0 == 0 { &mut both } else { &mut without };
            let function = clash.function.unwrap_or_else(|| "all of it".to_owned());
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
}

impl Judge for Update<'_> {
    fn whole(&self, clash: &Clash) -> bool {
        !self.fits(&clash.mods[0].1)
    }

    fn fits(&self, function: &str) -> bool {
        crate::functions::called(function).iter().all(|name| (self.is_there)(name))
    }
}

/// The scripts in `dir`, by their paths in it (lower case), sorted.
pub(crate) fn scripts(dir: &Path) -> Result<Vec<(String, std::path::PathBuf)>> {
    let (mut found, mut folders) = (Vec::new(), vec![dir.to_owned()]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).map_err(io("read", &folder))? {
            let entry = entry.map_err(io("read", &folder))?;
            let path = entry.path();
            if entry.file_type().map_err(io("read", &path))?.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|end| end.eq_ignore_ascii_case("ws")) {
                let name = path.strip_prefix(dir).unwrap_or(&path).to_string_lossy().to_lowercase();
                found.push((name, path));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// What `scripts` are known by, their files' sizes and dates: an update writes them anew.
pub fn stamp(scripts: &[(String, std::path::PathBuf)]) -> u64 {
    let each = scripts.iter().map(|(name, path)| {
        let facts = std::fs::metadata(path).ok();
        let changed = facts.as_ref().and_then(|facts| facts.modified().ok()?.duration_since(UNIX_EPOCH).ok());
        format!("{name} {} {}", facts.map_or(0, |facts| facts.len()), changed.map_or(0, |time| time.as_secs()))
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
    let scripts = scripts(dir)?;
    let folder = kept.join(FOLDER);
    let file = folder.join(format!("{:016x}.bin", stamp(&scripts)));
    if file.is_file() {
        return Ok(());
    }
    let read = |(name, path): &(String, std::path::PathBuf)| {
        Ok((name.clone(), text_of(&std::fs::read(path).map_err(io("read", path))?)))
    };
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
        Versions(vec![read(&write([(r"game\a.ws", text.to_owned())].into_iter())).unwrap()])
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
        for bytes in SHIPPED {
            assert!(read(bytes).unwrap().len() > 50);
        }
        assert!(read(b"W3LINES1\x05\0\0\0ab").is_none(), "cut short");
        assert!(read(b"something else").is_none());
    }

    /// Writes `STROMA_W3_OUT`: the scripts in `STROMA_W3_OLD` that are others in `STROMA_W3_NEW`, as [`SHIPPED`] has them.
    #[test]
    #[ignore = "needs an earlier version of the game's scripts"]
    fn write_version() {
        let folder = |name: &str| std::path::PathBuf::from(std::env::var_os(name).unwrap());
        let (old, new) = (folder("STROMA_W3_OLD"), folder("STROMA_W3_NEW"));
        let text = |path: &Path| text_of(&std::fs::read(path).unwrap_or_default());
        let same = |a: &str, b: &str| a.lines().map(plain).eq(b.lines().map(plain));
        let all: Vec<(String, String)> =
            scripts(&old).unwrap().into_iter().map(|(name, path)| (name, text(&path))).collect();
        let changed: Vec<_> = all.iter().filter(|(name, its)| !same(its, &text(&new.join(name)))).collect();
        println!("{} of {} scripts", changed.len(), all.len());
        std::fs::write(folder("STROMA_W3_OUT"), write(changed.into_iter().map(|(n, t)| (n.as_str(), t.clone()))))
            .unwrap();
    }
}
