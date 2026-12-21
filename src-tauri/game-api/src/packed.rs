//! Games whose mods bring archives with the game's files packed inside, where the first archive the game loads wins a
//! file that several have: what is inside them, which one wins, and the file that tells the game another order
//! (`[packed]` in a game's file, [`described`](crate::described)).
//!
//! The order is the game's own: the names in its order file, then the other archives by name. Mods' authors name their
//! archives with it in mind (`!!_first.archive`), so the mod list's order isn't used; where the user lets a mod win
//! over another ([`ModCopy::over`]), only the archives of the two that differ trade places.

mod redengine;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use serde::Deserialize;

use crate::{Content, Made, ModCopy, ModFile};

/// Archives' formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Format {
    /// `REDengine` 4's `.archive` ([`redengine`]).
    Redengine,
}

/// What tells one content of a file from another: the first of the archives that has it (its place among the mods').
type Version = usize;

/// A file in an archive: its path's hash and the pieces it is stored in.
#[derive(Debug)]
struct Packed {
    hash: u64,
    pieces: Vec<Piece>,
}

/// A piece of a packed file: where it is in the archive, its size there and unpacked.
#[derive(Debug, Clone, Copy)]
struct Piece {
    at: u64,
    size: u32,
    unpacked: u32,
}

/// An archive as it was when it was read: another one under its name has another date or size.
type Stamp = (PathBuf, Option<SystemTime>, u64);

type Compared = HashMap<(Stamp, Stamp, u64), bool>;

/// The packed files compared so far (two archives and the file's hash): whether they are the same. The conflicts are
/// looked for again after every change to the mod list, the archives seldom change.
static COMPARED: LazyLock<Mutex<Compared>> = LazyLock::new(Mutex::default);

/// A file in more than one archive: its path's hash, and the archives (their places among the mods'), each with its
/// version.
type Shared = (u64, Vec<(usize, Version)>);

/// What was compared, whatever happened to another thread that had it.
fn compared() -> MutexGuard<'static, Compared> {
    COMPARED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What an archive holds.
#[derive(Debug, Default)]
struct Contents {
    files: Vec<Packed>,
    /// The paths it has a list of, for names to the hashes.
    names: Vec<String>,
}

impl Format {
    fn read(self, path: &Path) -> std::io::Result<Contents> {
        match self {
            Self::Redengine => redengine::read(path),
        }
    }

    /// Whether two files have the same content, whatever way each is packed.
    fn same(self, (a, of_a): (&Path, &[Piece]), (b, of_b): (&Path, &[Piece])) -> std::io::Result<bool> {
        for (x, y) in of_a.iter().zip(of_b) {
            let same = match self {
                Self::Redengine => {
                    let (x_stored, y_stored) = (redengine::stored(a, x)?, redengine::stored(b, y)?);
                    x_stored == y_stored || redengine::unpacked(x_stored, x)? == redengine::unpacked(y_stored, y)?
                }
            };
            if !same {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn hash(self, path: &str) -> u64 {
        match self {
            Self::Redengine => redengine::hash(path),
        }
    }
}

/// The packed files several mods have, in different versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contest {
    /// Its path's hash, as the archives index it.
    pub hash: u64,
    /// Its path inside the archives, when one of them says it.
    pub name: Option<String>,
    /// The archive the game takes it from, then the others that have another version, in the order the game loads them.
    pub archives: Vec<Holder>,
}

/// An archive that has a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    /// Its game path.
    pub path: String,
    /// The mod's place in the load order ([`ModCopy::order`]).
    pub order: usize,
    /// How many files the archive holds (all of them losing: the game gets nothing from it).
    pub files: usize,
}

/// A list of the game's own paths inside its archives, with their hashes, for the files whose archive keeps no list:
/// fetched once (`url`, checked against `sha256`), a zip whose `file` has a line `path,hash` for each (the hash in
/// decimal, as the archives index it). Without it, such files have no names.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct NameList {
    /// Where it is (`https://`).
    pub url: String,
    /// Its SHA-256 (lowercase hex): a new list is a new pin.
    pub sha256: String,
    /// The list's name inside the zip.
    pub file: String,
    /// Where it comes from, for people ("red4lib (MIT)").
    pub source: String,
}

impl NameList {
    /// What is wrong with it.
    pub(crate) fn check(&self) -> std::result::Result<(), String> {
        if !self.url.starts_with("https://") {
            return Err(format!("\"{}\" isn't an https:// address", self.url));
        }
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            return Err(format!("\"{}\" isn't a SHA-256 in lowercase hex", self.sha256));
        }
        Ok(())
    }
}

/// Where a game has its mods' archives, and how it orders them.
#[derive(Debug)]
pub struct Archives {
    pub(crate) folder: &'static str,
    /// What their names end in (`.archive`).
    pub(crate) ending: String,
    /// The file in `folder` that lists them in the order they load.
    pub(crate) order_file: String,
    pub(crate) format: Format,
    /// The game's own paths, to name what the archives don't.
    pub(crate) names: Option<NameList>,
}

/// An archive of the mods'.
struct Archive<'a> {
    path: &'a str,
    copy: &'a ModCopy<'a>,
    contents: Contents,
    stamp: Stamp,
}

impl Archive<'_> {
    /// Whether its `file` has the same content as `theirs` in the archive `other`. One that can't be read counts as
    /// different: better a conflict too many than one that is hidden.
    fn same(&self, file: &Packed, other: &Archive, theirs: &Packed, format: Format) -> bool {
        if !file.pieces.iter().map(|p| p.unpacked).eq(theirs.pieces.iter().map(|p| p.unpacked)) {
            return false;
        }
        let key = (self.stamp.clone(), other.stamp.clone(), file.hash);
        if let Some(&same) = compared().get(&key) {
            return same;
        }
        let same = format.same((&self.stamp.0, &file.pieces), (&other.stamp.0, &theirs.pieces)).unwrap_or(false);
        compared().insert(key, same);
        same
    }
}

/// The name in game path `path`, when it lies right in `folder`.
fn name_in<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    crate::is_under(path, folder).then(|| &path[folder.len() + 1..]).filter(|name| !name.contains('\\'))
}

impl Archives {
    /// Where the order file is in the game's folder.
    pub(crate) fn order_path(&self) -> String {
        format!("{}\\{}", self.folder, self.order_file)
    }

    fn is_archive(&self, name: &str) -> bool {
        name.to_ascii_lowercase().ends_with(&self.ending)
    }

    /// The names of the archives the game loads, in its order: the mods' and those in its own folder.
    fn names(&self, game: &Path, files: &[ModFile]) -> Vec<String> {
        let ours = files.iter().filter_map(|f| name_in(f.path, self.folder)).map(str::to_owned);
        let own = std::fs::read_dir(game.join(self.folder)).into_iter().flatten().flatten();
        let mut names: Vec<String> = ours.chain(own.map(|e| e.file_name().to_string_lossy().into_owned())).collect();
        names.retain(|name| self.is_archive(name));
        let listed = files
            .iter()
            .find(|f| name_in(f.path, self.folder).is_some_and(|n| n.eq_ignore_ascii_case(&self.order_file)))
            .map_or_else(|| game.join(self.folder).join(&self.order_file), |f| f.source().to_owned());
        let listed = std::fs::read(listed).map_or_default(|b| String::from_utf8_lossy(&b).to_lowercase());
        let mut places = HashMap::new();
        for (at, line) in listed.trim_start_matches('\u{feff}').lines().enumerate() {
            places.entry(line.trim()).or_insert(at);
        }
        names.sort_by_cached_key(|name| {
            (places.get(name.to_lowercase().as_str()).copied().unwrap_or(usize::MAX), name.clone())
        });
        let mut seen = BTreeSet::new();
        names.retain(|name| seen.insert(name.to_lowercase()));
        names
    }

    /// The mods' archives in the order of `names`. One that can't be read holds nothing.
    fn read<'a>(&self, names: &[String], files: &'a [ModFile<'a>]) -> Vec<Archive<'a>> {
        let place: HashMap<String, usize> = names.iter().enumerate().map(|(i, n)| (n.to_lowercase(), i)).collect();
        let mut all: Vec<(usize, Archive)> = files
            .iter()
            .filter_map(|f| {
                let at = *place.get(&name_in(f.path, self.folder)?.to_lowercase())?;
                let copy = f.copies.last()?;
                let facts = std::fs::metadata(&copy.source).ok();
                let changed = facts.as_ref().and_then(|m| m.modified().ok());
                let stamp = (copy.source.clone(), changed, facts.map_or(0, |m| m.len()));
                let contents = self.format.read(&copy.source).unwrap_or_default();
                Some((at, Archive { path: f.path, copy, contents, stamp }))
            })
            .collect();
        all.sort_by_key(|(at, _)| *at);
        all.into_iter().map(|(_, archive)| archive).collect()
    }

    /// The files more than one of `archives` has, in different versions.
    fn shared(&self, archives: &[Archive]) -> Vec<Shared> {
        let mut held: HashMap<u64, Vec<(usize, &Packed)>> = HashMap::new();
        for (at, archive) in archives.iter().enumerate() {
            for file in &archive.contents.files {
                held.entry(file.hash).or_default().push((at, file));
            }
        }
        let versions = |by: Vec<(usize, &Packed)>| {
            let mut first_of: Vec<(usize, &Packed)> = Vec::new();
            by.into_iter()
                .map(|(at, file)| {
                    let known = first_of
                        .iter()
                        .find(|&&(first, its)| archives[first].same(its, &archives[at], file, self.format))
                        .map(|&(first, _)| first);
                    if known.is_none() {
                        first_of.push((at, file));
                    }
                    (at, known.unwrap_or(at))
                })
                .collect::<Vec<(usize, Version)>>()
        };
        let several = held.into_iter().filter(|(_, by)| by.len() > 1);
        several
            .map(|(hash, by)| (hash, versions(by)))
            .filter(|(_, by)| by.iter().any(|(_, version)| *version != by[0].1))
            .collect()
    }

    /// The places in `archives` in the order they have to load for the user's choices; None when the game's order does.
    /// Two archives that differ in a file keep their order unless the user let the later one's mod win.
    fn chosen(archives: &[Archive], shared: &[Shared]) -> Option<Vec<usize>> {
        let over = |a: usize, b: usize| archives[a].copy.over.contains(&archives[b].copy.order);
        // (for each archive, those that go before it, and whether the user said so)
        let mut before: Vec<BTreeSet<(usize, bool)>> = vec![BTreeSet::new(); archives.len()];
        let mut turned = false;
        for (_, by) in shared {
            for (i, &(a, of_a)) in by.iter().enumerate() {
                for &(b, _) in by[i + 1..].iter().filter(|(_, of_b)| *of_b != of_a) {
                    if over(b, a) && !over(a, b) {
                        before[a].insert((b, true));
                        turned = true;
                    } else {
                        before[b].insert((a, over(a, b)));
                    }
                }
            }
        }
        if !turned {
            return None;
        }
        let mut left: Vec<usize> = (0..archives.len()).collect();
        let mut order = Vec::with_capacity(left.len());
        while !left.is_empty() {
            let free = |chosen_only: bool| {
                let waits = |&(b, chosen): &(usize, bool)| (chosen || !chosen_only) && left.contains(&b);
                left.iter().position(|&a| !before[a].iter().any(waits))
            };
            // (choices that go in a circle: what they leave of the game's order, then the game's order)
            let next = free(false).or_else(|| free(true)).unwrap_or(0);
            order.push(left.remove(next));
        }
        Some(order)
    }

    /// The files inside the mods' archives that differ between mods, in the order of their names.
    pub(crate) fn contests(&self, game: &Path, files: &[ModFile]) -> Vec<Contest> {
        let archives = self.read(&self.names(game, files), files);
        let shared = self.shared(&archives);
        let order = Self::chosen(&archives, &shared).unwrap_or_else(|| (0..archives.len()).collect());
        let mut rank = vec![0; order.len()];
        for (at, &archive) in order.iter().enumerate() {
            rank[archive] = at;
        }
        let names: HashMap<u64, &String> =
            archives.iter().flat_map(|a| &a.contents.names).map(|name| (self.format.hash(name), name)).collect();
        let mut contests: Vec<Contest> = shared
            .into_iter()
            .map(|(hash, mut by)| {
                by.sort_by_key(|&(a, _)| rank[a]);
                let first = by[0];
                let archives = by
                    .into_iter()
                    .filter(|&(a, version)| a == first.0 || version != first.1)
                    .map(|(a, _)| Holder {
                        path: archives[a].path.to_owned(),
                        order: archives[a].copy.order,
                        files: archives[a].contents.files.len(),
                    })
                    .collect();
                Contest { hash, name: names.get(&hash).map(|&name| name.clone()), archives }
            })
            .collect();
        contests.sort_by(|a, b| (a.name.is_none(), &a.name).cmp(&(b.name.is_none(), &b.name)));
        contests
    }

    /// The order file for the user's choices: every archive by name, as the game has no say on one it leaves out. None
    /// when the game's own order is what they want.
    pub(crate) fn order_for_choices(&self, game: &Path, files: &[ModFile]) -> Option<Made> {
        if !files.iter().flat_map(|f| &f.copies).any(|c| !c.over.is_empty()) {
            return None;
        }
        let mut names = self.names(game, files);
        let archives = self.read(&names, files);
        let order = Self::chosen(&archives, &self.shared(&archives))?;
        // (the mods' archives trade places among themselves; one of the game's own folder stays where it is)
        let is_ours = |name: &String| {
            archives
                .iter()
                .any(|a| name_in(a.path, self.folder).is_some_and(|n| n.to_lowercase() == name.to_lowercase()))
        };
        let places: Vec<usize> = (0..names.len()).filter(|&i| is_ours(&names[i])).collect();
        for (place, archive) in places.into_iter().zip(order) {
            archives[archive].path[self.folder.len() + 1..].clone_into(&mut names[place]);
        }
        let text: String = names.iter().flat_map(|name| [name, "\r\n"]).collect();
        Some(Made { path: self.order_path(), content: Content::Bytes(text.into_bytes()), from: Vec::new() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = r"archive\mod";

    /// Mods in load order, each with one archive: its name, the files in it, and the mods it is to win over.
    type Mods<'a> = &'a [(&'a str, &'a [(&'a str, u8)], &'a [usize])];

    /// What `test` makes of the game with these mods (and `list` as its order file).
    fn with<T>(mods: Mods, list: Option<&str>, test: impl Fn(&Archives, &Path, &[ModFile]) -> T) -> T {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join(FOLDER);
        std::fs::create_dir_all(&folder).unwrap();
        if let Some(list) = list {
            std::fs::write(folder.join("modlist.txt"), list).unwrap();
        }
        let paths: Vec<String> = mods.iter().map(|(name, ..)| format!("{FOLDER}\\{name}")).collect();
        let mut files = Vec::new();
        for (order, (name, inside, over)) in mods.iter().enumerate() {
            let source = tmp.path().join(name);
            redengine::write(&source, inside, true);
            files.push(ModFile { path: &paths[order], copies: vec![ModCopy { order, from: name, source, over }] });
        }
        let archives = Archives {
            folder: FOLDER,
            ending: ".archive".into(),
            order_file: "modlist.txt".into(),
            format: Format::Redengine,
            names: None,
        };
        test(&archives, tmp.path(), &files)
    }

    /// Each contest: the file, and its mods, the winner first.
    fn contests(mods: Mods, list: Option<&str>) -> Vec<(String, Vec<usize>)> {
        let all = with(mods, list, Archives::contests);
        all.into_iter().map(|c| (c.name.unwrap(), c.archives.iter().map(|h| h.order).collect())).collect()
    }

    fn order_file(mods: Mods, list: Option<&str>) -> Option<String> {
        let made = with(mods, list, Archives::order_for_choices)?;
        assert_eq!(made.path, r"archive\mod\modlist.txt");
        let Content::Bytes(bytes) = made.content else { panic!() };
        Some(String::from_utf8(bytes).unwrap().replace("\r\n", " ").replace(".archive", ""))
    }

    #[test]
    fn the_first_archive_by_name_or_in_the_games_list_wins() {
        let mods: Mods = &[
            ("b.archive", &[("same", 1), ("cat", 1)], &[]),
            ("a.archive", &[("same", 1), ("cat", 2)], &[]),
            ("B.archive2", &[("cat", 3)], &[]), // (not an archive)
        ];
        assert_eq!(
            contests(mods, None),
            [("cat".into(), vec![1, 0])],
            "an identical copy is no conflict, another content is one"
        );
        assert_eq!(contests(mods, Some("B.ARCHIVE\r\n")), [("cat".into(), vec![0, 1])]);
        assert_eq!(order_file(mods, None), None, "no choice: the game's order stays");
    }

    #[test]
    fn a_mod_let_win_goes_first_and_the_others_stay() {
        let mods: Mods = &[
            ("a.archive", &[("cat", 1)], &[]),
            ("b.archive", &[("dog", 1)], &[]),
            ("c.archive", &[("cat", 2), ("dog", 2)], &[0]),
            ("d.archive", &[], &[]),
        ];
        assert_eq!(contests(mods, None), [("cat".into(), vec![2, 0]), ("dog".into(), vec![1, 2])]);
        assert_eq!(order_file(mods, None).unwrap(), "b c a d ");
        let wins_already: Mods = &[("a.archive", &[("cat", 1)], &[1]), ("b.archive", &[("cat", 2)], &[])];
        assert_eq!(order_file(wins_already, None), None);
    }

    #[test]
    fn choices_hold_before_the_games_order_when_they_go_in_a_circle() {
        // (a before b before c; c is let win over a: b can't be between them as it was)
        let mods: Mods = &[
            ("a.archive", &[("x", 1), ("z", 1)], &[]),
            ("b.archive", &[("x", 2), ("y", 2)], &[]),
            ("c.archive", &[("y", 3), ("z", 3)], &[0]),
        ];
        let found = contests(mods, None);
        assert_eq!(found[2], ("z".into(), vec![2, 0]), "{found:?}");
    }
}
