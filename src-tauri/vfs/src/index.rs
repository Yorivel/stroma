//! The index compiled from a profile's mods: which file wins each path a mod provides, which mods lost it, and the
//! merged listing of every folder a mod adds to.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use crate::name;

/// A mod as the index sees it: a folder whose contents appear in the game's folder at `target`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    /// Its name (for the conflicts it is in).
    pub name: String,
    /// Its folder.
    pub dir: PathBuf,
    /// The folder in the game its contents go to (`""`: the game folder; `bin64` for Crimson Desert's ASIs).
    pub target: String,
    /// Paths in its folder that aren't the game's (the manager's own notes, a mod's parts that are layers of their own,
    /// files the game can't use), a folder with all in it, compared without regard to case.
    pub skip: Vec<String>,
}

/// A path a mod provides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provided {
    /// The path in the game's folder, as the first mod to provide it spells it.
    pub path: String,
    /// The real file the game gets: the winning mod's.
    pub source: PathBuf,
    /// The winning layer (its position in the list given to [`Index::compile`]).
    pub winner: usize,
    /// The layers it beat, lowest priority first.
    pub losers: Vec<usize>,
    /// The copies it beat that lie at other paths, where only a file's name counts ([`Index::one_of_each_name`]): each
    /// one's layer and path. The game doesn't get those.
    pub named: Vec<(usize, String)>,
    /// Whether it replaces one of the game's own files.
    pub over_game: bool,
}

/// An entry of a folder's merged listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Child {
    /// Its name, spelt as on disk (the game's spelling when the game has it too).
    pub name: String,
    /// Whether it is a folder.
    pub dir: bool,
}

/// A folder a mod adds to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Dir {
    /// Its path, as first spelt.
    pub(crate) path: String,
    /// When the game has no such folder: the real folder that stands for it (the first mod's that has it), so
    /// opening it works.
    pub(crate) source: Option<PathBuf>,
    /// Its merged listing, sorted as NTFS lists.
    pub(crate) children: Vec<Child>,
}

/// Who has one side of a [`Clash`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The game's own folder.
    Game,
    /// A layer (its position in the list given to [`Index::compile`]).
    Layer(usize),
}

/// A name that is a file on one side and a folder on the other (a mod's file where the game or a lower mod has a
/// folder, or the other way round). The index doesn't decide these: the manager names both sides and the user fixes
/// the mod list (docs/VFS.md, #40).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clash {
    /// The path, as the later side spells it.
    pub path: String,
    /// Who has it as a file.
    pub file: Side,
    /// Who has it as a folder.
    pub folder: Side,
}

/// The compiled index. Keys are [`name::key`]s, so the maps are in NTFS's order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Index {
    pub(crate) files: BTreeMap<Vec<u16>, Provided>,
    /// Every folder a mod adds to.
    pub(crate) dirs: BTreeMap<Vec<u16>, Dir>,
    /// The file / folder clashes found (see [`Clash`]).
    pub(crate) clashes: Vec<Clash>,
}

impl Index {
    /// Compiles the index for the game in `game` with `layers`, lowest priority first (a later layer wins a path).
    ///
    /// # Errors
    ///
    /// When a layer's folder, or a folder of the game a mod adds to, can't be read.
    pub fn compile(game: &Path, layers: &[Layer]) -> io::Result<Self> {
        let mut index = Self::default();
        // (the layer that first made each folder: one side of a clash)
        let mut made_by: BTreeMap<Vec<u16>, usize> = BTreeMap::new();
        let mut listed = HashSet::new();
        for (at, layer) in layers.iter().enumerate() {
            let target = name::normalize(&layer.target);
            index.add_dir(&mut listed, &target, true, Some(&layer.dir));
            for (relative, dir) in walk(&layer.dir, &layer.skip)? {
                let path = name::join(&target, &relative);
                let key = name::key(&path);
                let clash = if dir {
                    made_by.entry(key.clone()).or_insert(at);
                    match index.files.get(&key) {
                        Some(lower) => Some((Side::Layer(lower.winner), Side::Layer(at))),
                        None => game.join(&path).is_file().then_some((Side::Game, Side::Layer(at))),
                    }
                } else {
                    match made_by.get(&key) {
                        Some(&lower) => Some((Side::Layer(at), Side::Layer(lower))),
                        None => game.join(&path).is_dir().then_some((Side::Layer(at), Side::Game)),
                    }
                };
                if let Some((file, folder)) = clash {
                    index.clashes.push(Clash { path: path.clone(), file, folder });
                }
                index.add_dir(&mut listed, &path, dir, Some(&layer.dir.join(&relative)));
                if !dir {
                    index.provide(game, &path, &layer.dir.join(&relative), at);
                }
            }
        }
        index.merge_game_listings(game)?;
        Ok(index)
    }

    /// What wins `path`, if a mod provides it.
    pub fn file(&self, path: &str) -> Option<&Provided> {
        self.files.get(&name::key(path))
    }

    /// The merged listing of folder `path`, if a mod adds to it (else the real folder's listing stands).
    pub fn list(&self, path: &str) -> Option<&[Child]> {
        self.dirs.get(&name::key(path)).map(|d| d.children.as_slice())
    }

    /// The real folder that stands for folder `path` when only mods have it (None when the game has it, or no mod
    /// adds to it).
    pub fn folder_source(&self, path: &str) -> Option<&Path> {
        self.dirs.get(&name::key(path))?.source.as_deref()
    }

    /// Every path a mod provides, in NTFS's order.
    pub fn files(&self) -> impl Iterator<Item = &Provided> {
        self.files.values()
    }

    /// The names that are a file on one side and a folder on the other, in the order found.
    pub fn clashes(&self) -> &[Clash] {
        &self.clashes
    }

    /// The paths more than one layer provides: the conflicts.
    pub fn conflicts(&self) -> impl Iterator<Item = &Provided> {
        self.files.values().filter(|p| !p.losers.is_empty() || !p.named.is_empty())
    }

    /// For a game that finds files by their names, whatever folder they are in: of the files with one name, only the
    /// copies of the mod that comes last stay (all of them: a mod's own are its author's choice). `counts` says for which
    /// paths that is so, `mod_of` which mod a layer is of (a number of its own for each). Where a copy that goes stood in
    /// for one of the game's files, the winner's does now: the game's own would come back otherwise.
    pub fn one_of_each_name(&mut self, counts: impl Fn(&str) -> bool, mod_of: impl Fn(usize) -> usize) {
        let mut named: HashMap<Vec<u16>, Vec<Vec<u16>>> = HashMap::new();
        for (key, file) in self.files.iter().filter(|(_, file)| counts(&file.path)) {
            named.entry(name::key(name::split(&file.path).1)).or_default().push(key.clone());
        }
        let mut gone: HashSet<Vec<u16>> = HashSet::new();
        for keys in named.into_values().filter(|keys| keys.len() > 1) {
            let Some(best) = keys.iter().max_by_key(|&key| (self.files[key].winner, std::cmp::Reverse(key))).cloned()
            else {
                continue;
            };
            let (winner, source) = (self.files[&best].winner, self.files[&best].source.clone());
            let mut beaten = Vec::new();
            for key in keys {
                let Some(file) = self.files.get_mut(&key) else { continue };
                if mod_of(file.winner) == mod_of(winner) {
                    continue;
                }
                let copies = file.losers.drain(..).chain([file.winner]).filter(|&at| mod_of(at) != mod_of(winner));
                beaten.extend(copies.map(|at| (at, file.path.clone())));
                if file.over_game {
                    file.winner = winner;
                    source.clone_into(&mut file.source);
                } else {
                    self.files.remove(&key);
                    gone.insert(key);
                }
            }
            if let Some(best) = self.files.get_mut(&best) {
                best.named = beaten;
            }
        }
        let folders: HashSet<Vec<u16>> = gone
            .iter()
            .map(|key| {
                key.iter().rposition(|&unit| unit == u16::from(b'\\')).map_or(Vec::new(), |at| key[..at].to_vec())
            })
            .collect();
        for folder in folders {
            if let Some(Dir { path, children, .. }) = self.dirs.get_mut(&folder) {
                children.retain(|child| child.dir || !gone.contains(&name::key(&name::join(path, &child.name))));
            }
        }
    }

    /// Records that `path` (a folder when `dir`, in a mod at `source`) exists in the virtual tree: in its folder's
    /// listing, and every folder above it as a folder a mod adds to. `listed`: the keys of the paths that are there already
    /// (a folder can have tens of thousands of files: its listing isn't searched for each).
    fn add_dir(&mut self, listed: &mut HashSet<Vec<u16>>, path: &str, dir: bool, source: Option<&Path>) {
        if dir {
            let entry = self.dirs.entry(name::key(path)).or_insert_with(|| Dir {
                path: path.to_owned(),
                source: None,
                children: Vec::new(),
            });
            if entry.source.is_none() {
                entry.source = source.map(Path::to_path_buf);
            }
        }
        if path.is_empty() || !listed.insert(name::key(path)) {
            return;
        }
        let (parent, last) = name::split(path);
        self.add_dir(listed, parent, true, None);
        let parent = self.dirs.get_mut(&name::key(parent)).expect("(the parent was added just above)");
        parent.children.push(Child { name: last.to_owned(), dir });
    }

    /// Layer `at` provides `path` from `source`: it wins it, the previous winner (if any) lost it.
    fn provide(&mut self, game: &Path, path: &str, source: &Path, at: usize) {
        self.files
            .entry(name::key(path))
            .and_modify(|p| {
                p.losers.push(p.winner);
                p.winner = at;
                source.clone_into(&mut p.source);
            })
            .or_insert_with(|| Provided {
                path: path.to_owned(),
                source: source.to_path_buf(),
                winner: at,
                losers: Vec::new(),
                named: Vec::new(),
                over_game: game.join(path).is_file(),
            });
    }

    /// Adds the game's own entries to every folder a mod adds to (the game's spelling wins), then sorts each listing
    /// as NTFS lists it.
    fn merge_game_listings(&mut self, game: &Path) -> io::Result<()> {
        for Dir { path, source, children } in self.dirs.values_mut() {
            let real = game.join(path.as_str());
            if real.is_dir() {
                *source = None;
                let places: HashMap<Vec<u16>, usize> =
                    children.iter().enumerate().map(|(at, c)| (name::key(&c.name), at)).collect();
                for entry in std::fs::read_dir(&real)? {
                    let entry = entry?;
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let dir = entry.file_type()?.is_dir();
                    match places.get(&name::key(&name)) {
                        Some(&at) => children[at].name = name,
                        None => children.push(Child { name, dir }),
                    }
                }
            }
            children.sort_by(|a, b| name::compare(&a.name, &b.name));
        }
        Ok(())
    }
}

/// Everything under `dir` but what is hidden ([`name::is_hidden`]) and the paths in `skip`, as paths relative to it
/// (`\` between parts) and whether each is a folder; folders before what is in them.
fn walk(dir: &Path, skip: &[String]) -> io::Result<Vec<(String, bool)>> {
    let mut found = Vec::new();
    let mut pending = vec![String::new()];
    while let Some(relative) = pending.pop() {
        for entry in std::fs::read_dir(dir.join(&relative))? {
            let entry = entry?;
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if name::is_hidden(&file_name) {
                continue;
            }
            let path = name::join(&relative, &file_name);
            if skip.iter().any(|s| name::compare(s, &path).is_eq()) {
                continue;
            }
            let is_dir = entry.file_type()?.is_dir();
            if is_dir {
                pending.push(path.clone());
            }
            found.push((path, is_dir));
        }
    }
    Ok(found)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Makes files (empty) under `root`.
    pub(crate) fn files(root: &Path, paths: &[&str]) {
        for path in paths {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().expect("(a file in a folder)")).expect("(a temp folder)");
            std::fs::write(path, b"").expect("(a temp folder)");
        }
    }

    pub(crate) fn layer(root: &Path, name: &str, target: &str) -> Layer {
        Layer { name: name.into(), dir: root.join(name), target: target.into(), skip: Vec::new() }
    }

    pub(crate) fn example() -> (tempfile::TempDir, Index) {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        files(&root.join("game"), &["textures\\sky.dds", "textures\\grass.dds", "readme.txt", "bin64\\game.exe"]);
        files(&root.join("A"), &["Textures\\sky.dds", "textures\\New.dds"]);
        files(&root.join("B"), &["TEXTURES\\SKY.DDS"]);
        files(&root.join("C"), &["loader.asi", "loader.ini"]);
        let layers = [layer(root, "A", ""), layer(root, "B", ""), layer(root, "C", "bin64")];
        let index = Index::compile(&root.join("game"), &layers).expect("(it compiles)");
        (tmp, index)
    }

    #[test]
    fn a_file_where_the_other_side_has_a_folder_is_a_clash() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        files(&root.join("game"), &["shaders\\a.fx", "readme.txt"]);
        files(&root.join("A"), &["Shaders", "readme.txt\\x.txt", "fine\\x.txt"]);
        files(&root.join("B"), &["FINE", "ok.txt"]);
        let layers = [layer(root, "A", ""), layer(root, "B", "")];
        let index = Index::compile(&root.join("game"), &layers).expect("(it compiles)");
        let mut found: Vec<_> = index.clashes().iter().map(|c| (c.path.to_lowercase(), c.file, c.folder)).collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            found,
            [
                ("fine".into(), Side::Layer(1), Side::Layer(0)),
                ("readme.txt".into(), Side::Game, Side::Layer(0)),
                ("shaders".into(), Side::Layer(0), Side::Game),
            ]
        );
    }

    #[test]
    fn a_folder_only_mods_have_stands_at_the_first_mods_folder() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        files(&root.join("game"), &["textures\\sky.dds"]);
        files(&root.join("A"), &["maps\\x.map", "Textures\\new.dds"]);
        files(&root.join("B"), &["MAPS\\y.map"]);
        let layers = [layer(root, "A", ""), layer(root, "B", "")];
        let index = Index::compile(&root.join("game"), &layers).expect("(it compiles)");
        assert_eq!(index.folder_source("Maps"), Some(root.join("A").join("maps").as_path()));
        assert_eq!(index.folder_source("textures"), None, "(the game has it)");
        assert_eq!(index.folder_source(""), None);
        assert_eq!(index.folder_source("nowhere"), None);
    }

    #[test]
    fn a_layer_leaves_out_the_paths_it_skips() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        files(&root.join("game"), &["readme.txt"]);
        files(&root.join("A"), &["Mod.toml", "Part 1\\x.dds", "data\\mod.toml", "data\\z.dds", "y.dds"]);
        let mut a = layer(root, "A", "");
        a.skip = vec!["mod.toml".into(), "PART 1".into(), "Data\\Z.dds".into()];
        let index = Index::compile(&root.join("game"), &[a]).expect("(it compiles)");
        let paths: Vec<_> = index.files().map(|p| p.path.as_str()).collect();
        assert_eq!(paths, ["data\\mod.toml", "y.dds"]);
    }

    #[test]
    fn the_highest_priority_mod_wins_a_path() {
        let (tmp, index) = example();
        let sky = index.file("textures/SKY.dds").expect("(a mod provides it)");
        assert_eq!((sky.winner, sky.losers.as_slice(), sky.over_game), (1, &[0][..], true));
        assert_eq!(sky.source, tmp.path().join("B").join("TEXTURES\\SKY.DDS"));
        assert_eq!(sky.path, "Textures\\sky.dds", "(spelt as the first mod spelt it)");
        let new = index.file("textures\\new.dds").expect("(a mod provides it)");
        assert!(!new.over_game && new.losers.is_empty());
        assert!(index.file("textures\\grass.dds").is_none(), "(vanilla only: the real folder answers)");
        assert_eq!(index.conflicts().count(), 1);
        assert_eq!(index.file("bin64\\loader.asi").map(|p| p.winner), Some(2), "(a layer with a target)");
    }

    #[test]
    fn where_only_the_name_counts_the_last_mods_copies_are_all_the_game_gets() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        files(&root.join("game"), &["Data\\own\\sky.dds"]);
        files(&root.join("A"), &["Data\\Override\\face.dds", "Data\\Override\\only.dds", "Data\\own\\sky.dds"]);
        files(&root.join("B"), &["Data\\Override\\FACE.dds", "Docs\\face.dds"]);
        files(&root.join("C"), &["Data\\z_c\\face.dds", "Data\\z_c\\old\\face.dds", "Data\\z_c\\sky.dds"]);
        let layers = [layer(root, "A", ""), layer(root, "B", ""), layer(root, "C", "")];
        let compiled = |layers: &[Layer], mod_of: fn(usize) -> usize| {
            let mut index = Index::compile(&root.join("game"), layers).expect("(it compiles)");
            index.one_of_each_name(|path| path.to_lowercase().starts_with("data\\"), mod_of);
            index
        };
        let index = compiled(&layers, |at| at);
        let face = index.file("data\\z_c\\face.dds").expect("(the last mod's)");
        // (both of C's stay; A's and B's go, from the listing too)
        assert_eq!((face.winner, &face.losers), (2, &Vec::new()));
        let path = "Data\\Override\\face.dds".to_owned();
        assert_eq!(face.named, [(0, path.clone()), (1, path)]);
        assert!(index.file("Data\\z_c\\old\\face.dds").is_some());
        assert!(index.file("Data\\Override\\face.dds").is_none());
        let names: Vec<_> = index.list("Data\\Override").expect("(listed)").iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["only.dds"]);
        // (elsewhere the path counts)
        assert!(index.file("Docs\\face.dds").is_some());
        // (the game's own doesn't come back where the beaten copy stood in for it)
        let own = index.file("Data\\own\\sky.dds").expect("(still replaced)");
        assert_eq!((own.winner, own.source.clone()), (2, root.join("C").join("Data\\z_c\\sky.dds")));

        // (A last: its copies win; and two parts of one mod keep theirs)
        let index = compiled(&[layers[2].clone(), layers[0].clone()], |at| at);
        assert!(index.file("Data\\z_c\\face.dds").is_none());
        assert_eq!(index.file("Data\\Override\\face.dds").map(|f| f.named.len()), Some(2));
        let index = compiled(&[layers[2].clone(), layers[0].clone()], |_| 0);
        assert!(index.file("Data\\z_c\\face.dds").is_some() && index.file("Data\\Override\\face.dds").is_some());
    }

    #[test]
    fn a_folder_a_mod_adds_to_lists_both_in_ntfs_order() {
        let (_tmp, index) = example();
        let names = |dir: &str| -> Vec<(String, bool)> {
            index.list(dir).expect("(a mod adds to it)").iter().map(|c| (c.name.clone(), c.dir)).collect()
        };
        assert_eq!(
            names("TEXTURES"),
            [("grass.dds".into(), false), ("New.dds".into(), false), ("sky.dds".into(), false)],
            "(the game's spelling of sky.dds)"
        );
        assert_eq!(names(""), [("bin64".into(), true), ("readme.txt".into(), false), ("textures".into(), true)]);
        assert_eq!(
            names("bin64"),
            [("game.exe".into(), false), ("loader.asi".into(), false), ("loader.ini".into(), false)]
        );
    }
}
