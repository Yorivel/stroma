//! The mods' packed files, and which of them the game takes an asset from that several have.
//!
//! TESTED in the game (build 26707981):
//!
//! - `_P` at the end of the name wins over a name without it, and `_2_P` over `_P`: the higher number wins, whatever the names;
//! - of the same number the first path in the alphabet wins where the mod is a container (`.utoc`), the last where it is a
//!   single `.pak`;
//! - mods in `Phoenix\Mods`, where the game's own browser puts them, lose to every one in `Paks`, and among themselves the last
//!   one's name wins;
//! - of two containers with one id the game takes only one: the other mod's files aren't there at all. Another id in the
//!   `.utoc` alone puts that right.
//!
//! So Stroma gives those that have an asset in common numbers in the order of the mod list ([`make`]); all others keep their
//! names. Blueprint mods (`LogicMods`) keep theirs too: UE4SS finds them by it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use stroma_game_api::order::arrange;
use stroma_game_api::packed::{hash, By, Contest, Holder};
use stroma_game_api::{is_under, Content, Made, Making, ModFile, Unfit};

use crate::containers::{self, Files};
use crate::place::{LOGIC, PAKS, PLUGINS};

/// What a packed file held when it was read, by the file as it was then: they are looked at again after every change to the mod
/// list.
type Stamp = (PathBuf, Option<SystemTime>, u64);
static READ: LazyLock<Mutex<HashMap<Stamp, Arc<Files>>>> = LazyLock::new(Mutex::default);

/// What the packed file at `path` holds; one that can't be read holds nothing.
fn known(path: &Path) -> Arc<Files> {
    let facts = std::fs::metadata(path).ok();
    let changed = facts.as_ref().and_then(|facts| facts.modified().ok());
    let stamp = (path.to_owned(), changed, facts.map_or(0, |facts| facts.len()));
    let there = READ.lock().unwrap_or_else(PoisonError::into_inner).get(&stamp).cloned();
    there.unwrap_or_else(|| {
        let read = Arc::new(containers::read(path).unwrap_or_default());
        READ.lock().unwrap_or_else(PoisonError::into_inner).insert(stamp, Arc::clone(&read));
        read
    })
}

/// Where a packed mod is: what is further down wins over all before it, whatever their numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    /// The game's own mods' folder.
    Plugins,
    /// UE4SS's blueprint mods'.
    Logic,
    /// Any other in `Paks`.
    Paks,
}

/// A packed mod: a container (`.utoc`, with its `.ucas` and `.pak`), or a single `.pak`.
#[derive(Debug, Clone)]
struct Pack<'a> {
    /// The game path of the file that lists what it holds.
    path: &'a str,
    source: &'a Path,
    is_container: bool,
    place: Place,
    /// The mod it is of ([`stroma_game_api::ModCopy::order`]), and those that the user's rules let it win over.
    order: usize,
    over: &'a [usize],
}

/// The game path without the file's ending, and the ending.
fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('.').unwrap_or((path, ""))
}

/// The number the game gives a name (`a_2_P`: 3), and the name without it.
fn number(stem: &str) -> (u64, &str) {
    let Some(rest) = stem.len().checked_sub(2).and_then(|end| stem.get(end..).filter(|p| p.eq_ignore_ascii_case("_p")))
    else {
        return (0, stem);
    };
    let stem = &stem[..stem.len() - rest.len()];
    match stem.rsplit_once('_') {
        Some((name, digits)) if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) => {
            (digits.parse::<u64>().unwrap_or(0).saturating_add(1), name)
        }
        _ => (1, stem),
    }
}

/// The mods' packed files, the one the game takes an asset from last.
fn packs<'a>(files: &'a [ModFile<'a>]) -> Vec<Pack<'a>> {
    let lists: HashSet<String> = files
        .iter()
        .filter_map(|file| Some(split(file.path)).filter(|(_, end)| end.eq_ignore_ascii_case("utoc")))
        .map(|(stem, _)| stem.to_lowercase())
        .collect();
    let mut all = Vec::new();
    for file in files {
        let (stem, end) = split(file.path);
        let is_container = end.eq_ignore_ascii_case("utoc");
        // (a container's `.pak` holds nothing the game's mods use)
        let is_pak = end.eq_ignore_ascii_case("pak") && !lists.contains(&stem.to_lowercase());
        let place = if is_under(file.path, PLUGINS) {
            Place::Plugins
        } else if is_under(file.path, LOGIC) {
            Place::Logic
        } else if is_under(file.path, PAKS) {
            Place::Paks
        } else {
            continue;
        };
        let Some(copy) = file.copies.last().filter(|_| is_container || is_pak) else { continue };
        let (path, source, order, over) = (file.path, copy.source.as_path(), copy.order, copy.over);
        all.push(Pack { path, source, is_container, place, order, over });
    }
    // (one mod's as the game takes them, by their names)
    let own = |a: &Pack, b: &Pack| {
        let (x, y) = (split(a.path).0, split(b.path).0);
        let names = x.to_lowercase().cmp(&y.to_lowercase());
        let first_wins = a.is_container && b.is_container && a.place != Place::Plugins;
        number(x).0.cmp(&number(y).0).then(if first_wins { names.reverse() } else { names })
    };
    all.sort_by(|a, b| (a.place, a.is_container).cmp(&(b.place, b.is_container)).then_with(|| own(a, b)));
    let orders: Vec<usize> = BTreeSet::from_iter(all.iter().map(|pack| pack.order)).into_iter().collect();
    let over: BTreeMap<usize, &[usize]> = all.iter().map(|pack| (pack.order, pack.over)).collect();
    let arranged = arrange(orders.len(), |a, b| over[&orders[a]].contains(&orders[b]));
    let rank: BTreeMap<usize, usize> = arranged.into_iter().enumerate().map(|(at, mod_)| (orders[mod_], at)).collect();
    // (the numbers are only for those in Paks: the list says nothing in the other two places)
    all.sort_by_key(|pack| (pack.place, if pack.place == Place::Paks { rank[&pack.order] } else { 0 }));
    all
}

/// An asset that mods have in different versions: its path, and the packs (their places among all) that have it, the lowest
/// first, each with its version.
type Shared = (String, Vec<(usize, u64)>);

/// The assets that `packs` have in different versions.
fn shared(packs: &[Pack]) -> Vec<Shared> {
    let mut held: BTreeMap<(bool, String), Vec<(usize, u64)>> = BTreeMap::new();
    for (at, pack) in packs.iter().enumerate() {
        for (asset, version) in known(pack.source).iter() {
            held.entry((pack.is_container, asset.clone())).or_default().push((at, *version));
        }
    }
    let differ = |by: &[(usize, u64)]| {
        by.iter().any(|(_, version)| *version != by[0].1)
            && by.iter().any(|(at, _)| packs[*at].order != packs[by[0].0].order)
    };
    held.into_iter().filter(|(_, by)| differ(by)).map(|((_, asset), by)| (asset, by)).collect()
}

/// The assets that differ between mods, with the packs that have them, the one the game takes first.
pub fn contests(files: &[ModFile]) -> Vec<Contest> {
    let packs = packs(files);
    let holder = |at: usize| Holder {
        path: packs[at].path.to_owned(),
        order: packs[at].order,
        files: known(packs[at].source).len(),
        by: By::Order,
    };
    let contest = |(asset, by): Shared| {
        let (won, version) = by[by.len() - 1];
        let mut archives = vec![holder(won)];
        archives.extend(by.iter().rev().filter(|one| one.1 != version).map(|one| holder(one.0)));
        // (nothing lost between mods where only the winner's own have another version)
        let differs = archives.iter().any(|one| one.order != packs[won].order);
        differs.then(|| Contest { hash: hash(&asset), name: Some(asset), archives })
    };
    shared(&packs).into_iter().filter_map(contest).collect()
}

/// The packs among the game's own mods, and those that lie in its folder though Stroma has nothing to do with them.
fn in_the_game(game: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let paks = game.join(PAKS);
    let inside = stroma_game_api::subfolders(&paks).unwrap_or_default().into_iter().map(|name| paks.join(name));
    let mut folders: Vec<PathBuf> = inside.chain([game.join(PLUGINS)]).collect();
    while let Some(dir) = folders.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|end| end.eq_ignore_ascii_case("utoc")) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Gives the packs that have an asset in common numbers by the mod list's order, and containers that have another's id one of
/// their own.
///
/// # Errors
/// None: a file that can't be read keeps its name, and what it is.
pub fn make(game: &Path, files: &[ModFile], making: &mut Making) {
    let packs = packs(files);
    let numbered: BTreeSet<usize> = shared(&packs)
        .into_iter()
        .flat_map(|(_, by)| by.into_iter().map(|(at, _)| at))
        .filter(|&at| packs[at].place == Place::Paks)
        .collect();
    let mut names: BTreeMap<usize, String> = BTreeMap::new();
    for (number_, &at) in numbered.iter().enumerate() {
        let stem = split(packs[at].path).0;
        let with_number = |base: &str| format!("{base}_{}_P", number_ + 1);
        // (`a_2_P` may be there beside `a_P`)
        let is_others = |name: &str| packs.iter().any(|other| split(other.path).0.eq_ignore_ascii_case(name));
        let plain = with_number(number(stem).1);
        let taken = is_others(&plain) && !plain.eq_ignore_ascii_case(stem);
        names.insert(at, if taken { with_number(stem) } else { plain });
    }
    let by_path: HashMap<String, &ModFile> = files.iter().map(|file| (file.path.to_lowercase(), file)).collect();
    let mut ids: HashSet<u64> = in_the_game(game).iter().filter_map(|path| containers::id(path).ok()).collect();
    for (at, pack) in packs.iter().enumerate() {
        let (stem, _) = split(pack.path);
        let new_id = containers::id(pack.source).ok().filter(|_| pack.is_container).filter(|id| !ids.insert(*id));
        let name = names.get(&at).map_or(stem, String::as_str);
        for end in ["pak", "ucas", "utoc"] {
            let Some(file) = by_path.get(&format!("{stem}.{end}").to_lowercase()) else { continue };
            let list = new_id.filter(|_| end == "utoc").and_then(|_| {
                let id = hash(&name.to_lowercase());
                ids.insert(id);
                containers::with_id(file.source(), id).ok()
            });
            let content = match list {
                Some(bytes) => Content::Bytes(bytes),
                None if name == stem => continue,
                None => Content::Same(file.source().to_owned()),
            };
            if name != stem {
                making.unused.extend(file.copies.iter().map(|copy| copy.source.clone()));
            }
            making.made.push(Made { path: format!("{name}.{end}"), content, from: Vec::new() });
        }
    }
}

/// The packed files that the game can't use: a container's list without its content, or the other way round, and those that are
/// broken.
pub fn unfit(files: &[ModFile]) -> Vec<Unfit> {
    let there: HashSet<String> = files.iter().map(|file| file.path.to_lowercase()).collect();
    let mut all = Vec::new();
    for file in files {
        let (stem, end) = split(file.path);
        let is = |kind: &str| end.eq_ignore_ascii_case(kind);
        if !is_under(file.path, r"Phoenix") || !["pak", "utoc", "ucas"].iter().any(|kind| is(kind)) {
            continue;
        }
        let has = |kind: &str| there.contains(&format!("{stem}.{kind}").to_lowercase());
        let needs: Vec<&str> =
            if is("pak") { vec![] } else { ["pak", "ucas", "utoc"].into_iter().filter(|kind| !has(kind)).collect() };
        // (told with its list; a container's `.pak` holds nothing)
        let told = !is("utoc") && has("utoc");
        let Some(copy) = file.copies.last().filter(|_| !told) else { continue };
        let why = match &needs[..] {
            [] if is("ucas") => continue,
            [] => match containers::read(&copy.source) {
                Err(e) if e.kind() == std::io::ErrorKind::InvalidData => format!("can't be read by the game: {e}"),
                _ => continue,
            },
            needs => {
                let names: Vec<String> = needs.iter().map(|kind| format!(".{kind}")).collect();
                format!("needs the {} of the same name beside it, and the mod doesn't have it", names.join(" and the "))
            }
        };
        let file = file.path.rsplit('\\').next().unwrap_or(file.path).to_owned();
        all.push(Unfit { order: Some(copy.order), file, why, needed: String::new() });
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::containers::tests::{container, pak};
    use stroma_game_api::ModCopy;

    /// A test's mods: the files, each by its game path, its mod's place and what is in it.
    struct Mods(tempfile::TempDir, Vec<(&'static str, usize, PathBuf)>);

    impl Mods {
        fn new(files: &[(&'static str, usize, Vec<u8>)]) -> Self {
            let tmp = tempfile::tempdir().unwrap();
            let put = |(at, (path, order, bytes)): (usize, &(&'static str, usize, Vec<u8>))| {
                let source = tmp.path().join(format!("{at}.{}", split(path).1));
                std::fs::write(&source, bytes).unwrap();
                (*path, *order, source)
            };
            let files = files.iter().enumerate().map(put).collect();
            Self(tmp, files)
        }

        fn files(&self) -> Vec<ModFile<'_>> {
            let copy = |order, source: &PathBuf| ModCopy { order, from: "Mod", source: source.clone(), over: &[] };
            self.1.iter().map(|(path, order, source)| ModFile { path, copies: vec![copy(*order, source)] }).collect()
        }

        fn made(&self) -> Vec<(String, Content)> {
            let mut making = Making::default();
            make(self.0.path(), &self.files(), &mut making);
            making.made.into_iter().map(|made| (made.path, made.content)).collect()
        }
    }

    const ROBE: &str = "phoenix/content/robe.uasset";

    #[test]
    fn a_names_number_is_the_games() {
        for (name, is) in [
            ("a", (0, "a")),
            ("a_P", (1, "a")),
            ("a_p", (1, "a")),
            ("a_2_P", (3, "a")),
            ("a-10_P", (1, "a-10")),
            ("_P", (1, "")),
        ] {
            assert_eq!(number(name), is, "{name}");
        }
    }

    #[test]
    fn the_lower_mod_wins_whatever_the_files_are_called() {
        let mods = Mods::new(&[
            (r"Phoenix\Content\Paks\~mods\a_P.utoc", 0, container(1, &[(ROBE, 1), ("phoenix/content/own.uasset", 5)])),
            (r"Phoenix\Content\Paks\~mods\a_P.ucas", 0, vec![]),
            (r"Phoenix\Content\Paks\~mods\a_P.pak", 0, vec![]),
            (r"Phoenix\Content\Paks\~mods\z.utoc", 1, container(2, &[(ROBE, 2)])),
            (r"Phoenix\Content\Paks\~mods\z.ucas", 1, vec![]),
            (r"Phoenix\Content\Paks\~mods\other_P.utoc", 2, container(3, &[("phoenix/content/other.uasset", 1)])),
        ]);
        let found = contests(&mods.files());
        let [one] = &found[..] else { panic!("{found:?}") };
        assert_eq!(one.name.as_deref(), Some(ROBE));
        assert_eq!(one.archives.iter().map(|a| (a.order, a.files)).collect::<Vec<_>>(), [(1, 1), (0, 2)]);
        let made = mods.made();
        let names: Vec<&str> = made.iter().map(|(path, _)| path.rsplit('\\').next().unwrap()).collect();
        assert_eq!(names, ["a_1_P.pak", "a_1_P.ucas", "a_1_P.utoc", "z_2_P.ucas", "z_2_P.utoc"]);
        assert_eq!(made[0].1, Content::Same(mods.1[2].2.clone()));
    }

    #[test]
    fn single_paks_and_the_games_own_places_have_their_order() {
        let sound = "phoenix/content/wwiseaudio/1.wem";
        let mods = Mods::new(&[
            (r"Phoenix\Content\Paks\~mods\x_P.pak", 0, pak(&[(sound, 1)])),
            (r"Phoenix\Content\Paks\~mods\x_2_P.pak", 1, pak(&[("phoenix/content/2.wem", 1)])),
            (r"Phoenix\Content\Paks\~mods\b_P.pak", 2, pak(&[(sound, 2)])),
            (r"Phoenix\Mods\B\Content\Paks\WindowsNoEditor\B.utoc", 4, container(1, &[(ROBE, 1)])),
            (r"Phoenix\Mods\A\Content\Paks\WindowsNoEditor\A.utoc", 5, container(2, &[(ROBE, 2)])),
            (r"Phoenix\Content\Paks\LogicMods\L.utoc", 6, container(3, &[(ROBE, 3)])),
            (r"Phoenix\Content\Paks\~mods\c.utoc", 3, container(4, &[(ROBE, 4)])),
        ]);
        let found = contests(&mods.files());
        let won: Vec<Vec<usize>> = found.iter().map(|one| one.archives.iter().map(|a| a.order).collect()).collect();
        assert_eq!(won, [vec![2, 0], vec![3, 6, 4, 5]]);
        let made = mods.made();
        let names: Vec<&str> = made.iter().map(|(path, _)| path.rsplit('\\').next().unwrap()).collect();
        assert_eq!(names, ["x_1_P.pak", "b_2_P.pak", "c_3_P.utoc"]);
    }

    #[test]
    fn a_containers_id_is_its_own() {
        let mods = Mods::new(&[
            (r"Phoenix\Content\Paks\~mods\a_P.utoc", 0, container(7, &[(ROBE, 1)])),
            (r"Phoenix\Content\Paks\~mods\b_P.utoc", 1, container(7, &[("phoenix/content/other.uasset", 1)])),
        ]);
        let made = mods.made();
        let [(path, Content::Bytes(list))] = &made[..] else { panic!("{made:?}") };
        assert!(path.ends_with(r"~mods\b_P.utoc"));
        let file = mods.0.path().join("list.utoc");
        std::fs::write(&file, list).unwrap();
        assert_ne!(containers::id(&file).unwrap(), 7);
        assert_eq!(containers::read(&file).unwrap(), containers::read(&mods.1[1].2).unwrap());
        assert!(
            !list.windows(8).any(|eight| eight == 7_u64.to_le_bytes()),
            "the list of its packages has the new one too"
        );
    }

    #[test]
    fn a_mod_without_one_of_its_files_is_told() {
        let mods = Mods::new(&[
            (r"Phoenix\Content\Paks\~mods\a_P.utoc", 0, container(1, &[(ROBE, 1)])),
            (r"Phoenix\Content\Paks\~mods\a_P.pak", 0, vec![]),
            (r"Phoenix\Content\Paks\~mods\b_P.ucas", 1, vec![]),
            (r"Phoenix\Content\Paks\~mods\c.pak", 2, pak(&[("a.wem", 1)])),
            (r"Phoenix\Content\Paks\~mods\d.pak", 3, b"none".to_vec()),
        ]);
        let told: Vec<String> =
            unfit(&mods.files()).into_iter().map(|one| format!("{} {}", one.file, one.why)).collect();
        assert_eq!(told.len(), 3, "{told:?}");
        assert!(told[0].starts_with("a_P.utoc needs the .ucas of the same name"), "{told:?}");
        assert!(told[1].starts_with("b_P.ucas needs the .pak and the .utoc"), "{told:?}");
        assert!(told[2].starts_with("d.pak can't be read"), "{told:?}");
    }
}
