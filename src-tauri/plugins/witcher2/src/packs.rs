//! The mods' packed files (`.dzip`), and which of them the game takes a file from that several have.
//!
//! TESTED in the game: of those in [`FOLDER`] its own `pack0.dzip` comes first, then the others by their names in capitals, and the
//! last one wins. That is the game's last patch (`ZZ_UPatch.dzip`), unless a mod's name comes after it. User packages
//! ([`packages`]) win over all of these, the one listed last over the others. A file that lies loose in the folder wins over every
//! package in it. The mod list has no say in any of it.
//!
//! So Stroma gives those that have a file in common with another mod's names in the order of the mod list ([`for_the_list`]), and
//! keeps back a loose file where a mod further down has it packed. Before the patch they stay: mods from before it can have
//! files that no longer go with the game, which ends then. One whose own name comes after the patch was made to win over it: it
//! stays behind it, and those further down with the same file go there too. One that is further down than a user package with the same file
//! goes to the game as such a package too: nothing else wins over it. With a file of the patch it can't, and loses ([`contests`]
//! says so). All others stay as they are.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use stroma_game_api::order::arrange;
use stroma_game_api::packed::{hash, By, Contest, Holder};
use stroma_game_api::{stamp, Content, Made, Making, ModFile, Stamp};

use crate::dzip::{self, Listed};
use crate::packages::{self, As};
use crate::scripts::is_script;

/// Where the game has its packages, and single files that win over them.
const FOLDER: &str = "CookedPC";
/// The game's own files. A mod that brings it brings all of them, and loses to every other.
const GAMES: &str = "pack0.dzip";
/// The game's own scripts, which are merged ([`scripts`](crate::scripts)).
const SCRIPTS: &str = "base_scripts.dzip";

/// What the names begin with that say the order. They come behind those of the game's other packages, and before its patch.
const NAME: &str = "ZZ_Stroma";
/// The same for those that come after the patch ([`Found::behind`]).
const BEHIND: &str = "ZZ_ZStroma";

/// What a package lists, by the package as it was then: they are looked at again after every change to the mod list.
static READ: LazyLock<Mutex<HashMap<Stamp, Arc<Vec<Listed>>>>> = LazyLock::new(Mutex::default);
/// What a file has in it ([`dzip::content`]), by the package and its path there, or by the loose file itself.
static CONTENT: LazyLock<Mutex<HashMap<(Stamp, String), u64>>> = LazyLock::new(Mutex::default);

fn listed(path: &Path) -> std::io::Result<Arc<Vec<Listed>>> {
    let key = stamp(path);
    if let Some(known) = READ.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return Ok(Arc::clone(known));
    }
    let mut list = dzip::list(path)?;
    // (the game takes no scripts from these)
    list.retain(|file| !is_script(&file.name));
    let list = Arc::new(list);
    READ.lock().unwrap_or_else(PoisonError::into_inner).insert(key, Arc::clone(&list));
    Ok(list)
}

/// The kinds of files, each winning over those before it where they are one mod's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Package,
    UserPackage,
    Loose,
}

/// A mod's package, or its loose file.
struct One<'a> {
    file: &'a ModFile<'a>,
    kind: Kind,
    order: usize,
    over: &'a [usize],
    source: &'a Path,
    /// What a package has.
    list: Arc<Vec<Listed>>,
}

/// The path in [`FOLDER`].
fn inside(path: &str) -> Option<&str> {
    path.split_once('\\').filter(|(top, _)| top.eq_ignore_ascii_case(FOLDER)).map(|(_, rest)| rest)
}

fn kind(path: &str) -> Option<Kind> {
    if packages::name_of(path).is_some() {
        return Some(Kind::UserPackage);
    }
    let inside = inside(path)?;
    let is_package = inside.to_lowercase().ends_with(".dzip") && !inside.contains('\\');
    let is_games = [GAMES, SCRIPTS].iter().any(|its| inside.eq_ignore_ascii_case(its));
    match (is_package, is_games) {
        (true, true) => None,
        (true, false) => Some(Kind::Package),
        _ => Some(Kind::Loose),
    }
}

/// A file that several mods have: its path in the packages, and those that have it, the one the game is to take it from last.
type Shared = (String, Vec<usize>);

/// What the mods have for the game, and how it is to take it.
struct Found<'a> {
    /// The mods' packages, and the loose files that one of them has too, in the order of the mod list and the user's rules.
    all: Vec<One<'a>>,
    /// The packages among them that have to become user packages.
    lifted: BTreeSet<usize>,
    /// Those that come after the game's patch.
    behind: BTreeSet<usize>,
    /// What several mods have.
    shared: Vec<Shared>,
}

fn found<'a>(game: &Path, files: &'a [ModFile<'a>]) -> Found<'a> {
    let one = |file: &'a ModFile<'a>| {
        let (kind, copy) = (kind(file.path)?, file.copies.last()?);
        let list = if kind == Kind::Loose { Arc::default() } else { listed(&copy.source).unwrap_or_default() };
        Some(One { file, kind, order: copy.order, over: copy.over, source: &copy.source, list })
    };
    let mut all: Vec<One> = files.iter().filter_map(one).collect();
    let packed: HashSet<String> = all.iter().flat_map(|one| one.list.iter().map(|file| file.name.clone())).collect();
    let path = |one: &One| inside(one.file.path).unwrap_or_default().to_lowercase();
    all.retain(|one| one.kind != Kind::Loose || packed.contains(&path(one)));
    let orders: Vec<usize> = BTreeSet::from_iter(all.iter().map(|one| one.order)).into_iter().collect();
    let over: BTreeMap<usize, &[usize]> = all.iter().map(|one| (one.order, one.over)).collect();
    let arranged = arrange(orders.len(), |a, b| over[&orders[a]].contains(&orders[b]));
    let rank: BTreeMap<usize, usize> = arranged.into_iter().enumerate().map(|(at, mod_)| (orders[mod_], at)).collect();
    all.sort_by_cached_key(|one| (rank[&one.order], one.kind, one.file.path.to_uppercase()));
    let mut by: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (at, one) in all.iter().enumerate() {
        if one.kind == Kind::Loose {
            by.entry(path(one)).or_default().push(at);
        }
        for file in one.list.iter() {
            by.entry(file.name.clone()).or_default().push(at);
        }
    }
    let is_shared = |by: &[usize]| by.iter().any(|&at| all[at].order != all[by[0]].order);
    by.retain(|_, by| is_shared(by));
    let (patched, last) = patched(game);
    let is_after = |one: &One| inside(one.file.path).unwrap_or_default().to_uppercase() > last;
    let is_patched = |one: &One| one.list.iter().any(|file| patched.contains(&file.name));
    let of_packages = |is: &dyn Fn(&One) -> bool| -> BTreeSet<usize> {
        (0..all.len()).filter(|&at| all[at].kind == Kind::Package && is(&all[at])).collect()
    };
    let stays = of_packages(&|one| is_patched(one) && !is_after(one));
    let users = (0..all.len()).filter(|&at| all[at].kind == Kind::UserPackage).collect();
    let lifted = below(&all, &by, &users, &stays);
    let first: BTreeSet<usize> =
        of_packages(&|one| is_patched(one) && is_after(one)).difference(&lifted).copied().collect();
    let mut behind = below(&all, &by, &first, &stays.union(&lifted).copied().collect());
    behind.extend(first);
    // (the game takes what its patch has from there, and not from what stays before it)
    for (_, by) in by.iter_mut().filter(|(name, _)| patched.contains(*name)) {
        by.retain(|at| all[*at].kind != Kind::Package || lifted.contains(at) || behind.contains(at));
    }
    // (and from user packages before those that stay, and from those behind the patch before those that come before it)
    for by in by.values_mut() {
        let is_user = |at: usize| all[at].kind == Kind::UserPackage || lifted.contains(&at);
        if by.iter().any(|&at| is_user(at) || behind.contains(&at)) {
            by.sort_by_key(|&at| match all[at].kind {
                Kind::Package if !is_user(at) => u8::from(behind.contains(&at)),
                _ => 2,
            });
        }
    }
    // (loose files alone are told by their paths)
    let is_packed = |by: &[usize]| by.iter().any(|&at| all[at].kind != Kind::Loose);
    let shared = by.into_iter().filter(|(_, by)| !by.is_empty() && is_shared(by) && is_packed(by)).collect();
    Found { all, lifted, behind, shared }
}

/// The packages among `all` that are further down than one of `first` with the same file (`by`: who has each), and those further
/// down than these. Without those that `stay`, as they have a file of the game's patch: it has to stay the patch's.
fn below(
    all: &[One],
    by: &BTreeMap<String, Vec<usize>>,
    first: &BTreeSet<usize>,
    stay: &BTreeSet<usize>,
) -> BTreeSet<usize> {
    let mut below = BTreeSet::new();
    loop {
        let before = below.len();
        for by in by.values() {
            let mut is_above = false;
            for &at in by {
                if is_above && all[at].kind == Kind::Package && !stay.contains(&at) && !first.contains(&at) {
                    below.insert(at);
                }
                is_above |= first.contains(&at) || below.contains(&at);
            }
        }
        if below.len() == before {
            return below;
        }
    }
}

/// The files of the `game`'s packages that come after the mods' with a [`NAME`], and the last one's name.
fn patched(game: &Path) -> (HashSet<String>, String) {
    let entries = std::fs::read_dir(game.join(FOLDER)).into_iter().flatten().flatten();
    let named = entries.map(|entry| (entry.file_name().to_string_lossy().to_uppercase(), entry.path()));
    let after = named.filter(|(name, _)| *name > NAME.to_uppercase() && name.rsplit('.').next() == Some("DZIP"));
    let (mut files, mut last) = (HashSet::new(), String::new());
    for (name, path) in after {
        files.extend(listed(&path).iter().flat_map(|list| list.iter().map(|file| file.name.clone())));
        last = last.max(name);
    }
    (files, last)
}

/// What a `one` has as `name`.
fn content(one: &One, name: &str) -> Option<u64> {
    let key = (stamp(one.source), name.to_owned());
    if let Some(known) = CONTENT.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return Some(*known);
    }
    let packed = one.list.iter().find(|file| file.name == name);
    let content = dzip::content(one.source, packed).ok()?;
    CONTENT.lock().unwrap_or_else(PoisonError::into_inner).insert(key, content);
    Some(content)
}

/// The files that differ between mods, with those that have them, the one the game takes first.
pub fn contests(game: &Path, files: &[ModFile]) -> Vec<Contest> {
    let Found { all, shared, .. } = found(game, files);
    let size = |at: usize, name: &str| match all[at].kind {
        Kind::Loose => std::fs::metadata(all[at].source).ok().map(|facts| facts.len()),
        _ => all[at].list.iter().find(|file| file.name == name).map(|file| file.size),
    };
    // (only of the same size they have to be read; what can't be counts as another)
    let is_same = |a: usize, b: usize, name: &str| {
        size(a, name) == size(b, name)
            && content(&all[a], name).zip(content(&all[b], name)).is_some_and(|(one, other)| one == other)
    };
    let holder = |at: usize, by: By| Holder {
        path: all[at].file.path.to_owned(),
        order: all[at].order,
        files: all[at].list.len().max(1),
        by,
    };
    let contest = |(name, by): Shared| {
        let won = by[by.len() - 1];
        let others = by.iter().rev().skip(1).filter(|&&at| all[at].order != all[won].order);
        let others: Vec<Holder> =
            others.filter(|&&at| !is_same(at, won, &name)).map(|&at| holder(at, By::List)).collect();
        // (not by the list where one further down has to stay before it)
        let by_list = by.iter().all(|&at| at <= won);
        let archives =
            std::iter::once(holder(won, if by_list { By::List } else { By::Order })).chain(others).collect::<Vec<_>>();
        (archives.len() > 1).then(|| {
            let path = format!(r"{FOLDER}\{name}");
            Contest { hash: hash(&path), name: Some(path), archives }
        })
    };
    shared.into_iter().filter_map(contest).collect()
}

/// Gives the packages that have files in common names by the mod list's order, and keeps back what the game isn't to see beside them.
/// Back come those that have to go to it as user packages.
pub fn for_the_list<'a>(game: &Path, files: &'a [ModFile<'a>], making: &mut Making) -> Vec<As<'a>> {
    let Found { all, lifted, behind, shared } = found(game, files);
    let mut goes: BTreeSet<usize> = BTreeSet::new();
    for (_, by) in &shared {
        let last_packed = by.iter().rposition(|&at| all[at].kind != Kind::Loose).unwrap_or(0);
        goes.extend(by[..last_packed].iter().filter(|&&at| all[at].kind == Kind::Loose));
        goes.extend(by.iter().filter(|&&at| all[at].kind == Kind::Package));
    }
    goes.extend(&lifted);
    let mut more = Vec::new();
    for (number, at) in goes.into_iter().enumerate() {
        let one = &all[at];
        making.unused.extend(one.file.copies.iter().map(|copy| copy.source.clone()));
        let name = inside(one.file.path).unwrap_or_default();
        if lifted.contains(&at) {
            let name = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
            more.push(As { name: format!("stroma_{name}"), source: one.source, order: one.order, over: one.over });
        } else if one.kind == Kind::Package {
            let start = if behind.contains(&at) { BEHIND } else { NAME };
            let path = format!(r"{FOLDER}\{start}_{number:05}_{name}");
            making.made.push(Made { path, content: Content::Same(one.source.to_owned()), from: Vec::new() });
        }
    }
    more
}

/// The mods' packages that can't be read, and why: what they have is missing in the conflicts and the order.
pub fn unread(files: &[ModFile]) -> Vec<String> {
    let is_package = |file: &&ModFile| matches!(kind(file.path), Some(Kind::Package | Kind::UserPackage));
    let why = |file: &ModFile| {
        let copy = file.copies.last()?;
        listed(&copy.source).err().map(|e| format!("{}: {}: can't be read: {e}", copy.from, file.path))
    };
    files.iter().filter(is_package).filter_map(why).collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use stroma_game_api::ModCopy;

    use super::*;
    use crate::dzip::{write, Entry};

    fn package(files: &[(&str, &str)]) -> Vec<u8> {
        let entry = |(name, text): &(&str, &str)| Entry { name: (*name).to_owned(), time: 1, content: (*text).into() };
        write(&files.iter().map(entry).collect::<Vec<_>>()).unwrap()
    }

    /// A test's mods: the files, each by its game path, its mod's place and what is in it.
    struct Mods(tempfile::TempDir, Vec<(&'static str, usize, PathBuf)>, Vec<usize>);

    impl Mods {
        fn new(files: &[(&'static str, usize, Vec<u8>)]) -> Self {
            let tmp = tempfile::tempdir().unwrap();
            let put = |(at, (path, order, bytes)): (usize, &(&'static str, usize, Vec<u8>))| {
                let source = tmp.path().join(at.to_string());
                std::fs::write(&source, bytes).unwrap();
                (*path, *order, source)
            };
            let files = files.iter().enumerate().map(put).collect();
            Self(tmp, files, Vec::new())
        }

        /// The mod at 0 wins over that at 1 by a rule.
        fn with_a_rule(mut self) -> Self {
            self.2 = vec![1];
            self
        }

        fn files(&self) -> Vec<ModFile<'_>> {
            let copy = |order, source: &PathBuf| {
                let over = if order == 0 { &self.2[..] } else { &[] };
                ModCopy { order, from: "Mod", source: source.clone(), over }
            };
            self.1.iter().map(|(path, order, source)| ModFile { path, copies: vec![copy(*order, source)] }).collect()
        }

        /// The packages that get a place, in the order the game takes them, and the files it doesn't get, by their places.
        fn made(&self) -> (Vec<String>, Vec<usize>) {
            let (files, mut making) = (self.files(), Making::default());
            let more = for_the_list(self.0.path(), &files, &mut making);
            packages::make(&files, &more, &mut making);
            for made in &making.made {
                assert!(matches!(&made.content, Content::Same(source) if making.unused.contains(source)), "{made:?}");
            }
            let list = making.outside.first().map_or("", |(_, list)| std::str::from_utf8(list).unwrap());
            let mut packed: Vec<&str> = making.made.iter().map(|made| &made.path[..]).collect();
            packed.retain(|path| path.starts_with(r"CookedPC\ZZ_"));
            packed.sort_unstable_by_key(|path| path.to_uppercase());
            let mut names: Vec<String> =
                packed.iter().map(|path| path.splitn(4, '_').last().unwrap().to_owned()).collect();
            names.extend(list.lines().filter_map(|line| line.strip_prefix("Mount=")).map(str::to_owned));
            let unused = self.1.iter().enumerate().filter(|(_, one)| making.unused.contains(&one.2));
            (names, unused.map(|(at, _)| at).collect())
        }

        /// Who has each file that differs, the winner first.
        fn contests(&self) -> Vec<(String, Vec<usize>)> {
            let all = contests(self.0.path(), &self.files());
            all.into_iter().map(|one| (one.name.unwrap(), one.archives.iter().map(|a| a.order).collect())).collect()
        }
    }

    #[test]
    fn the_lower_mod_wins_whatever_its_package_is_called() {
        let mods = || {
            Mods::new(&[
                (r"CookedPC\z.dzip", 0, package(&[(r"items\a.xml", "1"), (r"items\same.xml", "1")])),
                (r"CookedPC\a.dzip", 1, package(&[(r"Items\a.xml", "2"), (r"items\same.xml", "1")])),
                (r"CookedPC\alone.dzip", 2, package(&[(r"items\b.xml", "1")])),
            ])
        };
        assert_eq!(mods().made(), (vec!["z.dzip".to_owned(), "a.dzip".to_owned()], vec![0, 1]));
        assert_eq!(mods().contests(), [(r"CookedPC\items\a.xml".to_owned(), vec![1, 0])]);
        assert_eq!(mods().with_a_rule().made().0, ["a.dzip", "z.dzip"]);
        assert_eq!(mods().with_a_rule().contests()[0].1, [0, 1]);
    }

    #[test]
    fn every_kind_of_file_follows_the_mod_list() {
        let text = |text: &str| package(&[(r"items\a.xml", text)]);
        let mods = Mods::new(&[
            (r"CookedPC\items\a.xml", 0, b"0".to_vec()),
            (r"UserContent\one\pack0.dzip", 1, text("1")),
            (r"CookedPC\two.dzip", 2, text("2")),
        ]);
        assert_eq!(mods.made(), (vec!["one".to_owned(), "stroma_two".to_owned()], vec![0, 2]));
        assert_eq!(mods.contests()[0].1, [2, 1, 0]);
        // (a loose one further down wins by itself)
        let mods = Mods::new(&[(r"CookedPC\two.dzip", 0, text("2")), (r"CookedPC\Items\a.xml", 1, b"0".to_vec())]);
        assert_eq!(mods.made().1, [0]);
        assert_eq!(mods.contests()[0].1, [1, 0]);
    }

    #[test]
    fn what_is_below_one_that_became_a_user_package_becomes_one_too() {
        let mods = Mods::new(&[
            (r"CookedPC\up.dzip", 0, package(&[("a.xml", "0"), ("b.xml", "0")])),
            (r"UserContent\one\pack0.dzip", 1, package(&[("a.xml", "1")])),
            (r"CookedPC\two.dzip", 2, package(&[("a.xml", "2"), ("b.xml", "2")])),
            (r"CookedPC\three.dzip", 3, package(&[("b.xml", "3")])),
        ]);
        assert_eq!(mods.made().0, ["up.dzip", "one", "stroma_two", "stroma_three"]);
    }

    #[test]
    fn the_games_patch_keeps_its_files() {
        let text = |text: &str| package(&[("a.xml", text)]);
        let of = |files: &[(&'static str, usize, Vec<u8>)]| {
            let mods = Mods::new(files);
            let folder = mods.0.path().join(FOLDER);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("winter.dzip"), text("0")).unwrap();
            std::fs::write(folder.join("ZZ_UPatch.dzip"), text("0")).unwrap();
            mods
        };
        let mods = of(&[(r"CookedPC\a.dzip", 0, text("1")), (r"CookedPC\b.dzip", 1, text("2"))]);
        assert_eq!(mods.made(), (vec![], vec![]), "the game uses neither");
        assert_eq!(mods.contests(), []);
        let both = |text: &str| package(&[("a.xml", text), ("b.xml", text)]);
        let mods = of(&[(r"UserContent\a\pack0.dzip", 0, both("1")), (r"CookedPC\b.dzip", 1, both("2"))]);
        assert_eq!(mods.made().0, ["b.dzip", "a"]);
        assert_eq!(mods.contests(), [(r"CookedPC\b.xml".to_owned(), vec![0, 1])]);
        let all = contests(mods.0.path(), &mods.files());
        assert_eq!(all[0].archives[0].by, By::Order, "not as the list says");

        // (made to win over the patch, by their names: they do, in the order of the list)
        let mods = of(&[(r"CookedPC\_b.dzip", 0, text("1")), (r"CookedPC\_a.dzip", 1, text("2"))]);
        assert_eq!(mods.made().0, ["_b.dzip", "_a.dzip"]);
        assert_eq!(mods.contests(), [(r"CookedPC\a.xml".to_owned(), vec![1, 0])]);
        let mods = of(&[
            (r"CookedPC\_a.dzip", 0, both("1")),
            (r"CookedPC\c.dzip", 1, package(&[("b.xml", "2")])),
            (r"CookedPC\d.dzip", 2, both("3")),
        ]);
        assert_eq!(
            mods.made().0,
            ["d.dzip", "_a.dzip", "c.dzip"],
            "the one below goes behind the patch too, if it may"
        );
        assert_eq!(mods.contests(), [(r"CookedPC\b.xml".to_owned(), vec![1, 0, 2])]);
    }

    #[test]
    fn a_broken_package_is_told() {
        let mods = Mods::new(&[
            (r"CookedPC\a.dzip", 0, b"none".to_vec()),
            (r"CookedPC\b.dzip", 1, package(&[("a.xml", "1")])[..40].to_vec()),
            (r"CookedPC\c.dzip", 2, package(&[("a.xml", "1")])),
        ]);
        let told = unread(&mods.files());
        assert!(
            told.len() == 2 && told[0].starts_with(r"Mod: CookedPC\a.dzip: can't be read: it is damaged"),
            "{told:?}"
        );
    }
}
