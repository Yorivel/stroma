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
//! names. Those in `Phoenix\Mods` and blueprint mods (`LogicMods`) are found by their place and name: they stay, and are there a
//! second time among the others, with a number. What lies in the game's own folder loses to all of them.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use stroma_game_api::order::arrange;
use stroma_game_api::packed::{hash, By, Contest, Holder};
use stroma_game_api::{is_under, Content, Made, Making, ModFile, Unfit};

use crate::containers::{self, Files};
use crate::place::{LOGIC, MODS, PAKS, PLUGINS};

/// What a packed file held when it was read, by the file as it was then: they are looked at again after every change to the mod
/// list.
type Stamp = (PathBuf, Option<SystemTime>, u64);
static READ: LazyLock<Mutex<HashMap<Stamp, Arc<Files>>>> = LazyLock::new(Mutex::default);

/// What the packed file at `path` holds; one that is broken holds nothing, and so does one that can't be read now ([`unread`]).
fn known(path: &Path) -> Arc<Files> {
    try_known(path).unwrap_or_default()
}

/// What the packed file at `path` holds.
fn try_known(path: &Path) -> std::io::Result<Arc<Files>> {
    let facts = std::fs::metadata(path).ok();
    let changed = facts.as_ref().and_then(|facts| facts.modified().ok());
    let stamp = (path.to_owned(), changed, facts.map_or(0, |facts| facts.len()));
    let there = READ.lock().unwrap_or_else(PoisonError::into_inner).get(&stamp).cloned();
    if let Some(there) = there {
        return Ok(there);
    }
    let read = match containers::read(path) {
        // (another program has it for a moment: that says nothing about the file, so it is read again the next time)
        Err(e) if !matches!(e.kind(), ErrorKind::InvalidData | ErrorKind::UnexpectedEof) => return Err(e),
        read => Arc::new(read.unwrap_or_default()),
    };
    READ.lock().unwrap_or_else(PoisonError::into_inner).insert(stamp, Arc::clone(&read));
    Ok(read)
}

/// The mods' packed files that can't be read now, and why: what they hold is missing in the conflicts and the order.
pub fn unread(files: &[ModFile]) -> Vec<String> {
    let lists = lists(files.iter().map(|file| file.path));
    let packs = files.iter().filter(|file| place_of(file.path, &lists).is_some());
    let why = |file: &ModFile| {
        let from = file.copies.last()?.from;
        try_known(file.source()).err().map(|e| format!("{from}: {}: can't be read now: {e}", file.path))
    };
    packs.filter_map(why).collect()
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

/// A packed file that lies in the game's folder: its game path, and the file.
type There = (String, PathBuf);

/// A packed mod: a container (`.utoc`, with its `.ucas` and `.pak`), or a single `.pak`.
#[derive(Debug, Clone)]
struct Pack<'a> {
    /// The game path of the file that lists what it holds.
    path: &'a str,
    source: &'a Path,
    is_container: bool,
    place: Place,
    /// It lies in the game's folder, and is none of Stroma's mods.
    is_there: bool,
    /// The mod it is of ([`stroma_game_api::ModCopy::order`]), and those that the user's rules let it win over.
    order: usize,
    over: &'a [usize],
}

/// The game path without the file's ending, and the ending.
pub(crate) fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('.').unwrap_or((path, ""))
}

/// The number the game gives a name (`a_2_P`: 3), and the name without it.
pub(crate) fn number(stem: &str) -> (u64, &str) {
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

/// The place of the packed file at `path`, where it is one: a container's list, or a single `.pak` (`lists`: the containers').
fn place_of(path: &str, lists: &HashSet<String>) -> Option<Place> {
    let (stem, end) = split(path);
    // (a container's `.pak` holds nothing the game's mods use)
    let is_pack =
        end.eq_ignore_ascii_case("utoc") || end.eq_ignore_ascii_case("pak") && !lists.contains(&stem.to_lowercase());
    [(PLUGINS, Place::Plugins), (LOGIC, Place::Logic), (PAKS, Place::Paks)]
        .into_iter()
        .find(|(folder, _)| is_pack && is_under(path, folder))
        .map(|(_, place)| place)
}

/// The containers among `paths`, without their ending.
fn lists<'a>(paths: impl Iterator<Item = &'a str>) -> HashSet<String> {
    let stems = paths.map(split).filter(|(_, end)| end.eq_ignore_ascii_case("utoc"));
    stems.map(|(stem, _)| stem.to_lowercase()).collect()
}

/// The packed files of the mods and those that are `there` already, the one the game takes an asset from last.
fn packs<'a>(game: &Path, files: &'a [ModFile<'a>], there: &'a [There]) -> Vec<Pack<'a>> {
    let (of_mods, of_game) = (lists(files.iter().map(|file| file.path)), lists(there.iter().map(|one| one.0.as_str())));
    let mut all = Vec::new();
    for file in files {
        let Some((place, copy)) = place_of(file.path, &of_mods).zip(file.copies.last()) else { continue };
        let is_there = copy.source.starts_with(game);
        let (path, source, order, over) = (file.path, copy.source.as_path(), copy.order, copy.over);
        all.push(Pack { path, source, is_container: is_list(path), place, is_there, order, over });
    }
    for (path, source) in there {
        let Some(place) = place_of(path, &of_game) else { continue };
        let is_container = is_list(path);
        all.push(Pack { path, source, is_container, place, is_there: true, order: usize::MAX, over: &[] });
    }
    all.sort_by(|a, b| as_the_game(a, b));
    let orders: Vec<usize> = BTreeSet::from_iter(all.iter().map(|pack| pack.order)).into_iter().collect();
    let over: BTreeMap<usize, &[usize]> = all.iter().map(|pack| (pack.order, pack.over)).collect();
    let arranged = arrange(orders.len(), |a, b| over[&orders[a]].contains(&orders[b]));
    let rank: BTreeMap<usize, usize> = arranged.into_iter().enumerate().map(|(at, mod_)| (orders[mod_], at)).collect();
    // (the list says nothing of those in the game's folder)
    all.sort_by_key(|pack| if pack.is_there { (0, 0) } else { (1, rank[&pack.order]) });
    all
}

fn is_list(path: &str) -> bool {
    split(path).1.eq_ignore_ascii_case("utoc")
}

/// Which of two the game takes an asset from, by their places and names: the later one.
fn as_the_game(a: &Pack, b: &Pack) -> std::cmp::Ordering {
    let (x, y) = (split(a.path).0, split(b.path).0);
    let names = x.to_lowercase().cmp(&y.to_lowercase());
    let first_wins = a.is_container && b.is_container && a.place != Place::Plugins;
    let by_name = number(x).0.cmp(&number(y).0).then(if first_wins { names.reverse() } else { names });
    // (blueprint mods are among the others to the game: only their folder's name counts)
    let place = |pack: &Pack| pack.place != Place::Plugins;
    (place(a), a.is_container).cmp(&(place(b), b.is_container)).then(by_name)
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

/// The assets that differ between mods, with the packs that have them, the one the game takes first. Files in the `game`'s
/// folder among them are of mods that are there without Stroma.
pub fn contests(game: &Path, files: &[ModFile]) -> Vec<Contest> {
    let packs = packs(game, files, &[]);
    let holder = |at: usize| Holder {
        path: packs[at].path.to_owned(),
        order: packs[at].order,
        files: known(packs[at].source).len(),
        by: if packs[at].is_there { By::There } else { By::List },
    };
    let contest = |(asset, by): Shared| {
        let (won, version) = by[by.len() - 1];
        let mut archives = vec![holder(won)];
        archives.extend(by.iter().rev().filter(|one| one.1 != version).map(|one| holder(one.0)));
        // (nothing lost between mods where only the winner's own have another version)
        let differs = archives.iter().any(|one| one.order != packs[won].order);
        differs.then(|| {
            // (written as the paths of files are)
            Contest { hash: hash(&asset), name: Some(asset.replace('/', "\\")), archives }
        })
    };
    shared(&packs).into_iter().filter_map(contest).collect()
}

/// The packed files in the `game`'s folder that aren't the game's own, by their game paths.
fn in_the_game(game: &Path) -> Vec<There> {
    let mut found = Vec::new();
    let mut folders = vec![PAKS.to_owned(), PLUGINS.to_owned()];
    while let Some(dir) = folders.pop() {
        for entry in std::fs::read_dir(game.join(&dir)).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = format!(r"{dir}\{name}");
            // (the game's own are at the top)
            let is_its = dir == PAKS && ["pakchunk", "global"].iter().any(|its| name.to_lowercase().starts_with(its));
            if entry.path().is_dir() {
                folders.push(path);
            } else if !is_its && ["pak", "utoc"].iter().any(|end| split(&name).1.eq_ignore_ascii_case(end)) {
                found.push((path, entry.path()));
            }
        }
    }
    found
}

/// The packed mods in the `game`'s folder, by the game path of the file that lists what each has: the one the game takes an
/// asset from last.
pub(crate) fn there(game: &Path) -> Vec<String> {
    packs(game, &[], &in_the_game(game)).iter().map(|pack| pack.path.to_owned()).collect()
}

/// Gives the packs that have an asset in common numbers by the mod list's order, and containers that have another's id one of
/// their own.
///
/// # Errors
/// None: a file that can't be read keeps its name, and what it is.
pub fn make(game: &Path, files: &[ModFile], making: &mut Making) {
    let by_path: HashMap<String, &ModFile> = files.iter().map(|file| (file.path.to_lowercase(), file)).collect();
    let mut there = in_the_game(game);
    // (a mod's file is in its place)
    there.retain(|(path, _)| !by_path.contains_key(&path.to_lowercase()));
    let packs = packs(game, files, &there);
    let in_common: BTreeSet<usize> =
        shared(&packs).into_iter().flat_map(|(_, by)| by.into_iter().map(|(at, _)| at)).collect();
    // (more than any that lies in the game's folder has)
    let least = in_common.iter().filter(|&&at| packs[at].is_there).map(|&at| number(split(packs[at].path).0).0).max();
    let mut names: BTreeMap<usize, String> = BTreeMap::new();
    for (&at, number_) in in_common.iter().filter(|&&at| !packs[at].is_there).zip(least.unwrap_or(0).max(1)..) {
        let pack = &packs[at];
        let stem = split(pack.path).0;
        let base = if pack.place == Place::Paks {
            stem.to_owned()
        } else {
            format!(r"{MODS}\{}", stem.rsplit('\\').next().unwrap_or(stem))
        };
        let with_number = |base: &str| format!("{base}_{number_}_P");
        // (`a_2_P` may be there beside `a_P`)
        let is_others = |name: &str| packs.iter().any(|other| split(other.path).0.eq_ignore_ascii_case(name));
        let plain = with_number(number(&base).1);
        let taken = is_others(&plain) && !plain.eq_ignore_ascii_case(stem);
        names.insert(at, if taken { with_number(&base) } else { plain });
    }
    let mut ids: HashSet<u64> =
        packs.iter().filter(|pack| pack.is_there).filter_map(|pack| containers::id(pack.source).ok()).collect();
    for (at, pack) in packs.iter().enumerate().filter(|(_, pack)| !pack.is_there) {
        let (stem, _) = split(pack.path);
        let new_id = containers::id(pack.source).ok().filter(|_| pack.is_container).filter(|id| !ids.insert(*id));
        // (in a place that says something itself: it stays there, and is among the others as well)
        let stays = pack.place != Place::Paks;
        let numbered = names.get(&at).map(String::as_str);
        let places = [
            Some((numbered.filter(|_| !stays).unwrap_or(stem), new_id.is_some())),
            numbered.filter(|_| stays).map(|name| (name, pack.is_container)),
        ];
        for (name, needs_id) in places.into_iter().flatten() {
            let id = needs_id.then(|| hash(&name.to_lowercase()));
            ids.extend(id);
            for end in ["pak", "ucas", "utoc"] {
                let Some(file) = by_path.get(&format!("{stem}.{end}").to_lowercase()) else { continue };
                let list = id.filter(|_| end == "utoc").and_then(|id| containers::with_id(file.source(), id).ok());
                let content = match list {
                    Some(bytes) => Content::Bytes(bytes),
                    None if name == stem => continue,
                    None => Content::Same(file.source().to_owned()),
                };
                if name != stem && !stays {
                    making.unused.extend(file.copies.iter().map(|copy| copy.source.clone()));
                }
                making.made.push(Made { path: format!("{name}.{end}"), content, from: Vec::new() });
            }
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

        /// The game's folder.
        fn game(&self) -> PathBuf {
            self.0.path().join("Game")
        }

        fn files(&self) -> Vec<ModFile<'_>> {
            let copy = |order, source: &PathBuf| ModCopy { order, from: "Mod", source: source.clone(), over: &[] };
            self.1.iter().map(|(path, order, source)| ModFile { path, copies: vec![copy(*order, source)] }).collect()
        }

        fn made(&self) -> Vec<(String, Content)> {
            let mut making = Making::default();
            make(&self.game(), &self.files(), &mut making);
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
    fn a_file_in_use_is_told_and_read_again_later() {
        use std::os::windows::fs::OpenOptionsExt;
        let mods = Mods::new(&[(r"Phoenix\Content\Paks\~mods\a_P.utoc", 0, container(1, &[(ROBE, 1)]))]);
        let taken = std::fs::OpenOptions::new().read(true).share_mode(0).open(&mods.1[0].2).unwrap();
        let told = unread(&mods.files());
        assert!(told.len() == 1 && told[0].starts_with(r"Mod: Phoenix\Content\Paks\~mods\a_P.utoc: "), "{told:?}");
        drop(taken);
        assert_eq!(unread(&mods.files()), [""; 0]);
        assert_eq!(known(&mods.1[0].2).len(), 1);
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
        let found = contests(Path::new("nowhere"), &mods.files());
        let [one] = &found[..] else { panic!("{found:?}") };
        assert_eq!(one.name, Some(ROBE.replace('/', "\\")));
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
        let found = contests(Path::new("nowhere"), &mods.files());
        let won: Vec<Vec<usize>> = found.iter().map(|one| one.archives.iter().map(|a| a.order).collect()).collect();
        assert_eq!(won, [vec![2, 0], vec![6, 5, 4, 3]], "by the list, whatever their places");
        let made = mods.made();
        let names: Vec<&str> = made.iter().map(|(path, _)| path.rsplit('\\').next().unwrap()).collect();
        assert_eq!(names, ["x_1_P.pak", "b_2_P.pak", "c_3_P.utoc", "B_4_P.utoc", "A_5_P.utoc", "L_6_P.utoc"]);
        assert!(made[3..].iter().all(|(path, _)| path.starts_with(MODS)), "a second time: {made:?}");
        assert!(made[3..].iter().all(|(_, content)| matches!(content, Content::Bytes(_))), "with an id of its own");
    }

    #[test]
    fn what_is_in_the_games_folder_loses_to_every_mod() {
        let mods = Mods::new(&[
            (r"Phoenix\Content\Paks\~mods\a_P.utoc", 0, container(77, &[(ROBE, 1)])),
            (r"Phoenix\Mods\Hat\Content\Hat.utoc", 1, container(2, &[("phoenix/content/hat.uasset", 1)])),
        ]);
        let there = [
            (r"Phoenix\Content\Paks\mods\z_4_P.utoc", container(3, &[(ROBE, 2)])),
            (r"Phoenix\Content\Paks\mods\lone_9_P.utoc", container(4, &[("phoenix/content/lone.uasset", 2)])),
            (r"Phoenix\Content\Paks\pakchunk0-WindowsNoEditor.utoc", container(5, &[(ROBE, 3)])),
            (r"Phoenix\Mods\Robe\Content\Robe.utoc", container(77, &[(ROBE, 4)])),
        ];
        for (path, bytes) in &there {
            let path = mods.game().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        let made = mods.made();
        let [(path, Content::Bytes(list))] = &made[..] else { panic!("{made:?}") };
        assert!(path.ends_with(r"~mods\a_5_P.utoc"), "above z_4_P: {path}");
        assert!(!list.windows(8).any(|eight| eight == 77_u64.to_le_bytes()), "Robe has that id");
        let order: Vec<String> = super::there(&mods.game());
        let names: Vec<&str> = order.iter().map(|path| path.rsplit('\\').next().unwrap()).collect();
        assert_eq!(names, ["Robe.utoc", "z_4_P.utoc", "lone_9_P.utoc"], "the last one wins");
        // (the Conflicts view tells them with the mods)
        let mut files = mods.files();
        let source = mods.game().join(there[0].0);
        files.push(ModFile { path: there[0].0, copies: vec![ModCopy { order: 9, from: "z", source, over: &[] }] });
        let found = contests(&mods.game(), &files);
        assert_eq!(found[0].archives.iter().map(|a| a.order).collect::<Vec<_>>(), [0, 9]);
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
