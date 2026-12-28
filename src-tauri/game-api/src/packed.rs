//! Games whose mods bring archives with the game's files packed inside: what is inside them, which one the game takes a
//! file from that several have, and the file that tells it another order (`[packed]` in a game's file,
//! [`described`](crate::described)).
//!
//! With an order file, the first archive wins. The order is the game's own: the names in its order file, then the other archives by name. Mods' authors name their
//! archives with it in mind (`!!_first.archive`), so the mod list's order isn't used; where the user lets a mod win
//! over another ([`ModCopy::over`]), only the archives of the two that differ trade places.
//!
//! Without one, the game's plugins say it (`[plugin-files]`): an archive loads with the plugin it is named after
//! (`Cat.bsa` and `Cat - Textures.bsa` with `Cat.esp`), a later plugin's wins, and a file that lies loose in the folder
//! wins over every archive.

mod bsa;
mod redengine;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use serde::Deserialize;

use crate::{Content, Made, ModCopy, ModFile};

/// Archives' formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Format {
    /// `REDengine` 4's `.archive` ([`redengine`]).
    Redengine,
    /// Bethesda's `.bsa` ([`bsa`]).
    Bsa,
}

/// What says which archive's copy the game takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Order {
    /// A file in the archives' folder that lists them, the first one first; the others follow by name.
    File(String),
    /// The game's plugins.
    Plugins,
}

/// What the archive of a plugin adds to its name, besides nothing.
const TEXTURES: &str = " - textures";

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
    /// (0: the file itself says it)
    unpacked: u32,
    way: Way,
}

/// How a piece is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// As it is, or as its first bytes say.
    Plain,
    /// In a [`bsa`].
    Bsa { compressed: bool, lz4: bool, path_first: bool },
}

/// An archive as it was when it was read: another one under its name has another date or size.
type Stamp = (PathBuf, Option<SystemTime>, u64);

type Compared = HashMap<(Stamp, Stamp, u64), bool>;

/// What the archives held when they were last read. Those not asked for any more are dropped.
static READ: LazyLock<Mutex<HashMap<Stamp, Arc<Contents>>>> = LazyLock::new(Mutex::default);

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
            Self::Bsa => bsa::read(path),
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
                Self::Bsa => bsa::same((a, x), (b, y))?,
            };
            if !same {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// The hash the files are compared by (the one `REDengine`'s archives index them by): of a path in lower case.
#[must_use]
pub fn hash(path: &str) -> u64 {
    path.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, b| (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// The packed files several mods have, in different versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contest {
    /// Its path's hash, as the archives index it.
    pub hash: u64,
    /// Its path inside the archives, when one of them says it; where a loose file can have the same place, the path in the
    /// game's folder.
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
    /// What brings it into the game, where that isn't an order of the archives.
    pub by: By,
}

/// What brings a file into the game, so that it can win over others.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum By {
    /// The archives' order.
    #[default]
    Order,
    /// The archive loads with this plugin: a later plugin's wins.
    Plugin(String),
    /// It isn't in an archive: it wins over all of them.
    Loose,
    /// The mod list's order: the game's plugin sees to it that the archives have it.
    List,
    /// The archive lies in the game's own folder: every mod's wins over it.
    There,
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
    pub(crate) order: Order,
    pub(crate) format: Format,
    /// The game's own paths, to name what the archives don't.
    pub(crate) names: Option<NameList>,
}

/// An archive of the mods'.
struct Archive<'a> {
    path: &'a str,
    copy: &'a ModCopy<'a>,
    contents: Arc<Contents>,
    stamp: Stamp,
    by: By,
}

/// The file of `copy` as it is now.
fn stamp(copy: &ModCopy) -> Stamp {
    let facts = std::fs::metadata(&copy.source).ok();
    let changed = facts.as_ref().and_then(|m| m.modified().ok());
    (copy.source.clone(), changed, facts.map_or(0, |m| m.len()))
}

impl Archive<'_> {
    /// Whether its `file` has the same content as `theirs` in the archive `other`. One that can't be read counts as
    /// different: better a conflict too many than one that is hidden.
    fn same(&self, file: &Packed, other: &Archive, theirs: &Packed, format: Format) -> bool {
        let sizes = |f: &Packed| f.pieces.iter().map(|p| p.unpacked).collect::<Vec<_>>();
        if format == Format::Redengine && sizes(file) != sizes(theirs) {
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
    /// Where the order file is in the game's folder, if it has one.
    pub(crate) fn order_path(&self) -> Option<String> {
        match &self.order {
            Order::File(name) => Some(format!("{}\\{name}", self.folder)),
            Order::Plugins => None,
        }
    }

    fn is_archive(&self, name: &str) -> bool {
        name.to_ascii_lowercase().ends_with(&self.ending)
    }

    /// The names of the archives that load with `plugins` (those that are on, in their order), the ones that win first,
    /// each with its plugin.
    fn with_plugins(&self, plugins: &[String]) -> Vec<(String, By)> {
        let of = |plugin: &String| {
            let stem = plugin.rsplit_once('.').map_or(plugin.as_str(), |(stem, _)| stem).to_owned();
            ["", TEXTURES].map(|more| (format!("{stem}{more}{}", self.ending), By::Plugin(plugin.clone())))
        };
        plugins.iter().rev().flat_map(of).collect()
    }

    /// The names of the archives the game loads, in the order of its file: the mods' and those in its own folder.
    fn names(&self, order_file: &str, game: &Path, files: &[ModFile]) -> Vec<String> {
        let ours = files.iter().filter_map(|f| name_in(f.path, self.folder)).map(str::to_owned);
        let own = std::fs::read_dir(game.join(self.folder)).into_iter().flatten().flatten();
        let mut names: Vec<String> = ours.chain(own.map(|e| e.file_name().to_string_lossy().into_owned())).collect();
        names.retain(|name| self.is_archive(name));
        let listed = files
            .iter()
            .find(|f| name_in(f.path, self.folder).is_some_and(|n| n.eq_ignore_ascii_case(order_file)))
            .map_or_else(|| game.join(self.folder).join(order_file), |f| f.source().to_owned());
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

    /// The mods' archives in the order of `names`, each with what brings it in. One that can't be read holds nothing.
    fn read<'a>(&self, names: &[(String, By)], files: &'a [ModFile<'a>]) -> Vec<Archive<'a>> {
        let mut place: HashMap<String, usize> = HashMap::new();
        for (at, (name, _)) in names.iter().enumerate() {
            place.entry(name.to_lowercase()).or_insert(at);
        }
        let known = std::mem::take(&mut *READ.lock().unwrap_or_else(PoisonError::into_inner));
        let mut all: Vec<(usize, Archive)> = files
            .iter()
            .filter_map(|f| {
                let at = *place.get(&name_in(f.path, self.folder)?.to_lowercase())?;
                let copy = f.copies.last()?;
                let stamp = stamp(copy);
                let read = || Arc::new(self.format.read(&copy.source).unwrap_or_default());
                let contents = known.get(&stamp).map_or_else(read, Arc::clone);
                Some((at, Archive { path: f.path, copy, contents, stamp, by: names[at].1.clone() }))
            })
            .collect();
        let now = all.iter().map(|(_, a)| (a.stamp.clone(), a.contents.clone()));
        READ.lock().unwrap_or_else(PoisonError::into_inner).extend(now);
        all.sort_by_key(|(at, _)| *at);
        all.into_iter().map(|(_, archive)| archive).collect()
    }

    /// The mods' files that lie loose where one of `archives` has a file too, each as an archive of its own.
    fn loose<'a>(&self, archives: &[Archive], files: &'a [ModFile<'a>]) -> Vec<Archive<'a>> {
        let packed: BTreeSet<u64> = archives.iter().flat_map(|a| &a.contents.files).map(|f| f.hash).collect();
        let lie = files.iter().filter(|f| crate::is_under(f.path, self.folder)).filter_map(|f| {
            let hash = hash(&f.path[self.folder.len() + 1..].to_lowercase());
            let copy = f.copies.last().filter(|_| packed.contains(&hash))?;
            let stamp = stamp(copy);
            let size = u32::try_from(stamp.2).ok()?;
            let piece = Piece { at: 0, size, unpacked: size, way: Way::Plain };
            let contents = Contents { files: vec![Packed { hash, pieces: vec![piece] }], names: Vec::new() };
            Some(Archive { path: f.path, copy, contents: Arc::new(contents), stamp, by: By::Loose })
        });
        lie.collect()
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

    /// The files inside the mods' archives that differ between mods, in the order of their names, with these `plugins` on.
    pub(crate) fn contests(&self, game: &Path, files: &[ModFile], plugins: &[String]) -> Vec<Contest> {
        let (archives, shared, order) = match &self.order {
            Order::File(name) => {
                let names: Vec<_> = self.names(name, game, files).into_iter().map(|n| (n, By::Order)).collect();
                let archives = self.read(&names, files);
                let shared = self.shared(&archives);
                let order = Self::chosen(&archives, &shared);
                (archives, shared, order)
            }
            Order::Plugins => {
                let packed = self.read(&self.with_plugins(plugins), files);
                let mut archives = self.loose(&packed, files);
                archives.extend(packed);
                let shared = self.shared(&archives);
                (archives, shared, None)
            }
        };
        let order = order.unwrap_or_else(|| (0..archives.len()).collect());
        let mut rank = vec![0; order.len()];
        for (at, &archive) in order.iter().enumerate() {
            rank[archive] = at;
        }
        // (a loose file may have the same place: both go by the path in the game's folder)
        let place = if self.order == Order::Plugins { format!("{}\\", self.folder) } else { String::new() };
        let names: HashMap<u64, &String> =
            archives.iter().flat_map(|a| &a.contents.names).map(|name| (hash(name), name)).collect();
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
                        by: archives[a].by.clone(),
                    })
                    .collect();
                Contest { hash, name: names.get(&hash).map(|name| format!("{place}{name}")), archives }
            })
            .collect();
        contests.sort_by(|a, b| (a.name.is_none(), &a.name).cmp(&(b.name.is_none(), &b.name)));
        contests
    }

    /// The order file for the user's choices: every archive by name, as the game has no say on one it leaves out. None
    /// when the game's own order is what they want.
    pub(crate) fn order_for_choices(&self, game: &Path, files: &[ModFile]) -> Option<Made> {
        let Order::File(order_file) = &self.order else { return None };
        if !files.iter().flat_map(|f| &f.copies).any(|c| !c.over.is_empty()) {
            return None;
        }
        let mut names = self.names(order_file, game, files);
        let archives = self.read(&names.iter().map(|n| (n.clone(), By::Order)).collect::<Vec<_>>(), files);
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
        Some(Made {
            path: format!("{}\\{order_file}", self.folder),
            content: Content::Bytes(text.into_bytes()),
            from: Vec::new(),
        })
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
            order: Order::File("modlist.txt".into()),
            format: Format::Redengine,
            names: None,
        };
        test(&archives, tmp.path(), &files)
    }

    /// Each contest: the file, and its mods, the winner first.
    fn contests(mods: Mods, list: Option<&str>) -> Vec<(String, Vec<usize>)> {
        let all = with(mods, list, |archives, game, files| archives.contests(game, files, &[]));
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
    fn a_later_plugins_archive_wins_and_a_loose_file_over_all() {
        let tmp = tempfile::tempdir().unwrap();
        let archives =
            Archives { folder: "Data", ending: ".bsa".into(), order: Order::Plugins, format: Format::Bsa, names: None };
        let sources = ["a", "b", "loose"].map(|name| tmp.path().join(name));
        bsa::write(&sources[0], &[("meshes\\cat.nif", b"a", false), ("meshes\\dog.nif", b"a", true)], false);
        bsa::write(&sources[1], &[("meshes\\cat.nif", b"b", false), ("meshes\\dog.nif", b"a", false)], false);
        std::fs::write(&sources[2], "loose").unwrap();
        let paths = [r"Data\A.bsa", r"Data\B - Textures.bsa", r"data\Meshes\DOG.nif"];
        let copy = |order: usize| ModCopy { order, from: "", source: sources[order].clone(), over: &[] };
        let files: Vec<ModFile> =
            paths.iter().enumerate().map(|(i, path)| ModFile { path, copies: vec![copy(i)] }).collect();
        let found = |plugins: &[&str]| -> Vec<(String, Vec<By>)> {
            let plugins: Vec<String> = plugins.iter().map(|&p| p.to_owned()).collect();
            let all = archives.contests(tmp.path(), &files, &plugins).into_iter();
            all.map(|c| (c.name.unwrap(), c.archives.into_iter().map(|h| h.by).collect())).collect()
        };
        let plugin = |name: &str| By::Plugin(name.to_owned());
        let (cat, dog) = (r"Data\meshes\cat.nif".to_owned(), r"Data\meshes\dog.nif".to_owned());
        assert_eq!(
            found(&["a.esm", "B.esp"]),
            [
                (cat.clone(), vec![plugin("B.esp"), plugin("a.esm")]),
                (dog.clone(), vec![By::Loose, plugin("B.esp"), plugin("a.esm")])
            ]
        );
        assert_eq!(found(&["B.esp", "a.esm"])[0], (cat, vec![plugin("a.esm"), plugin("B.esp")]));
        assert_eq!(found(&["B.esp"]), [(dog, vec![By::Loose, plugin("B.esp")])], "a's plugin is off");
        assert_eq!(archives.order_for_choices(tmp.path(), &files), None);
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
