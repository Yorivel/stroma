//! The Explorer's game folder (#78): the open profile's game folder as the game sees it, the mods merged in. The same
//! index a launch builds (`stroma_vfs::Index` over `session::layers`), so what it shows is what the game gets: each
//! file's winning mod, the mods it beats (a conflict), the real file behind it. Folders no mod adds to are the game's
//! own, read from disk. Read folder by folder as the tree opens them, from one compiled index kept until the profile
//! or its mods change ([`Folders`]).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use stroma_game_api::GamePlugin;
use stroma_vfs::Index;

use crate::error::{io, Result};
use crate::library::load_order::LoadOrder;
use crate::library::mod_files::inside;
use crate::library::GameSetup;
use crate::session::{self, owner};

/// A file or folder of the game's folder, as the Explorer lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    /// Its path in the game's folder (`\` between names; the root's children have no `\`).
    pub path: String,
    pub dir: bool,
    /// The mod the game gets it from (`Game Output` for what the game wrote); none: the game's own.
    #[serde(rename = "mod")]
    pub from: Option<String>,
    /// The mods it wins over, lowest priority first (a file the game merges has none: it isn't a conflict).
    pub beats: Vec<String>,
    /// The real file or folder behind it (none: a folder only the merged listing has, as an empty mod folder).
    pub real: Option<PathBuf>,
    /// Its path in its mod's folder (Hide in Mod); none for the game's own and for Game Output's.
    pub in_mod: Option<String>,
}

/// A file of the game's folder a search found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    /// Its path in the game's folder.
    pub path: String,
    /// The mod the game gets it from, as an [`Entry`]'s.
    #[serde(rename = "mod")]
    pub from: Option<String>,
}

/// One profile's compiled index.
pub struct Compiled {
    /// The game's id and the profile it was compiled for.
    pub game: String,
    pub profile: String,
    folder: PathBuf,
    index: Index,
    /// Each layer's mod.
    owners: Vec<String>,
    plugin: Option<&'static dyn GamePlugin>,
    /// The game's mods folder.
    mods: PathBuf,
    /// Every file of the merged folder and its layer, once a search asked for them.
    files: std::sync::OnceLock<Vec<(String, Option<usize>)>>,
}

impl Compiled {
    /// Compiles the enabled mods of `order` over the game in `folder` (a broken mod left out, as a launch does).
    pub fn new(
        game: &str,
        profile: &str,
        setup: &GameSetup,
        order: &LoadOrder,
        folder: &Path,
        plugin: Option<&'static dyn GamePlugin>,
    ) -> Result<Self> {
        let (index, layers) = session::compile(setup, order, folder, plugin)?;
        let owners = layers.iter().map(|l| owner(l).to_owned()).collect();
        Ok(Self {
            game: game.to_owned(),
            profile: profile.to_owned(),
            folder: folder.to_owned(),
            index,
            owners,
            plugin,
            mods: setup.mods_dir(),
            files: std::sync::OnceLock::new(),
        })
    }

    /// The entries of folder `path` ('' for the game's folder): folders first, then files, by name without regard to
    /// case (VS Code's Explorer's order).
    pub fn list(&self, path: &str) -> Result<Vec<Entry>> {
        let join = |name: &str| if path.is_empty() { name.to_owned() } else { format!("{path}\\{name}") };
        let children: Vec<(String, bool)> = if let Some(children) = self.index.list(path) {
            children.iter().map(|c| (c.name.clone(), c.dir)).collect()
        } else {
            // (a path from the interface: only names, never out of the game's folder)
            let dir = if path.is_empty() { self.folder.clone() } else { self.folder.join(inside(path)?) };
            let read = std::fs::read_dir(&dir).map_err(io("read", &dir))?;
            read.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path().is_dir())).collect()
        };
        let mut entries: Vec<Entry> = children
            .into_iter()
            .map(|(name, dir)| {
                let path = join(&name);
                let provided = if dir { None } else { self.index.file(&path) };
                let shared = self.plugin.is_some_and(|p| p.shares(&path));
                let from = provided.map(|p| self.owners[p.winner].clone());
                let mut beats: Vec<String> = Vec::new();
                let beaten = provided.filter(|_| !shared);
                let beaten = beaten.map(|p| p.losers.iter().chain(p.named.iter().map(|(at, _)| at)));
                for &l in beaten.into_iter().flatten() {
                    let name = &self.owners[l];
                    if Some(name) != from.as_ref() && !beats.contains(name) {
                        beats.push(name.clone());
                    }
                }
                let real = if let Some(p) = provided {
                    Some(p.source.clone())
                } else {
                    let game = self.folder.join(&path);
                    let source = dir.then(|| self.index.folder_source(&path)).flatten();
                    source.map(Path::to_path_buf).or_else(|| game.exists().then_some(game))
                };
                let in_mod = provided.zip(from.as_ref()).and_then(|(p, from)| {
                    let inside = p.source.strip_prefix(self.mods.join(from)).ok()?;
                    Some(inside.to_string_lossy().into_owned())
                });
                Entry { name, path, dir, from, beats, real, in_mod }
            })
            .collect();
        entries.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| stroma_vfs::name::compare(&a.name, &b.name)));
        Ok(entries)
    }

    /// Every folder of the merged folder with its entries ([`Self::list`]), the game's folder itself first. One that can't
    /// be read is left out, and a link isn't followed: it could lead round in a circle.
    pub fn list_all(&self) -> Result<Vec<(String, Vec<Entry>)>> {
        let mut all = vec![(String::new(), self.list("")?)];
        let mut at = 0;
        while at < all.len() {
            let folders = all[at].1.iter().filter(|e| e.dir);
            let folders = folders.filter(|e| !e.real.as_ref().is_some_and(|real| real.is_symlink()));
            let inside: Vec<_> = folders.filter_map(|e| Some((e.path.clone(), self.list(&e.path).ok()?))).collect();
            all.extend(inside);
            at += 1;
        }
        Ok(all)
    }

    /// Every file of the merged folder, with its layer (none: the game's own). A folder that can't be read is left out.
    fn files(&self) -> &[(String, Option<usize>)] {
        self.files.get_or_init(|| {
            let (mut files, mut folders) = (Vec::new(), vec![String::new()]);
            while let Some(folder) = folders.pop() {
                let join = |name: &str| if folder.is_empty() { name.to_owned() } else { format!("{folder}\\{name}") };
                if let Some(children) = self.index.list(&folder) {
                    for child in children {
                        let path = join(&child.name);
                        if child.dir {
                            folders.push(path);
                        } else {
                            let layer = self.index.file(&path).map(|p| p.winner);
                            files.push((path, layer));
                        }
                    }
                    continue;
                }
                let Ok(read) = std::fs::read_dir(self.folder.join(&folder)) else { continue };
                for entry in read.flatten() {
                    let path = join(&entry.file_name().to_string_lossy());
                    // (a link is neither: it could lead round in a circle)
                    match entry.file_type() {
                        Ok(kind) if kind.is_dir() => folders.push(path),
                        Ok(kind) if kind.is_file() => files.push((path, None)),
                        _ => {}
                    }
                }
            }
            files
        })
    }

    /// The first `most` files whose path has every word of `typed`: those whose name starts with the first word, then
    /// those whose name has them all, then the others; mods' files before the game's own, short paths first.
    pub fn find(&self, typed: &str, most: usize) -> Vec<Found> {
        let typed = typed.replace('/', "\\").to_lowercase();
        let words: Vec<&str> = typed.split_whitespace().collect();
        let Some(first) = words.first() else { return Vec::new() };
        let mut found: Vec<_> = self
            .files()
            .iter()
            .filter_map(|(path, layer)| {
                let lower = path.to_lowercase();
                if !words.iter().all(|w| lower.contains(w)) {
                    return None;
                }
                let (_, name) = stroma_vfs::name::split(&lower);
                let elsewhere = !words.iter().all(|w| name.contains(w));
                Some(((elsewhere, !name.starts_with(first), layer.is_none(), lower.len(), lower), path, *layer))
            })
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found.truncate(most);
        let owner = |layer: usize| self.owners[layer].clone();
        found.into_iter().map(|(_, path, layer)| Found { path: path.clone(), from: layer.map(owner) }).collect()
    }

    /// The entry at `path`, when the merged folder has it (what the Explorer's actions take, so a path from the
    /// interface reaches only a file the game would see).
    pub fn entry(&self, path: &str) -> Result<Entry> {
        let (parent, _) = stroma_vfs::name::split(path);
        self.list(parent)?
            .into_iter()
            .find(|e| stroma_vfs::name::compare(&e.path, path).is_eq())
            .ok_or_else(|| crate::error::Error::not_found("file", path))
    }
}

/// The last compiled index (one profile's at a time: the Explorer shows the open one).
#[derive(Default, Clone)]
pub struct Folders(std::sync::Arc<Mutex<Option<std::sync::Arc<Compiled>>>>);

impl Folders {
    /// The entry at `path` of `game`'s kept index (the profile last listed), when its listing has it.
    pub fn listed(&self, game: &str, path: &str) -> Result<Entry> {
        let kept = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let kept = kept.filter(|k| k.game == game).ok_or_else(|| crate::error::Error::not_found("file", path))?;
        kept.entry(path)
    }

    /// The index of `game`'s `profile`, compiled again when `fresh` (the profile or its mods changed) or when another
    /// profile's is kept.
    pub fn get(
        &self,
        game: &str,
        profile: &str,
        fresh: bool,
        compile: impl FnOnce() -> Result<Compiled>,
    ) -> Result<std::sync::Arc<Compiled>> {
        let kept = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        if let Some(kept) = kept.filter(|k| !fresh && k.game == game && k.profile == profile) {
            return Ok(kept);
        }
        let compiled = std::sync::Arc::new(compile()?);
        *self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(compiled.clone());
        Ok(compiled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_folder_lists_the_mods_merged_with_each_files_winner() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, mods) = (tmp.path().join("Game"), tmp.path().join("Mods"));
        crate::testing::files(&game, &[("game.exe", ""), ("data\\base.pak", ""), ("docs\\readme.txt", "")]);
        crate::testing::files(&mods.join("A"), &[("data\\base.pak", "a"), ("data\\a.ini", "a")]);
        crate::testing::files(&mods.join("B"), &[("data\\a.ini", "b")]);
        let layer = |name: &str| stroma_vfs::Layer {
            name: name.to_owned(),
            dir: mods.join(name),
            target: String::new(),
            skip: Vec::new(),
        };
        let index = Index::compile(&game, &[layer("A"), layer("B")]).unwrap();
        let compiled = Compiled {
            game: "g".into(),
            profile: "p".into(),
            folder: game.clone(),
            index,
            owners: vec!["A".into(), "B".into()],
            plugin: None,
            mods: mods.clone(),
            files: std::sync::OnceLock::new(),
        };
        let root = compiled.list("").unwrap();
        let names: Vec<_> = root.iter().map(|e| (e.name.as_str(), e.dir)).collect();
        assert_eq!(names, [("data", true), ("docs", true), ("game.exe", false)]);
        assert_eq!(root[2].from, None, "(the game's own)");
        let data = compiled.list("data").unwrap();
        let ini = data.iter().find(|e| e.name == "a.ini").unwrap();
        assert_eq!((ini.from.as_deref(), ini.beats.as_slice()), (Some("B"), ["A".to_owned()].as_slice()));
        assert_eq!(ini.real.as_deref(), Some(mods.join(r"B\data\a.ini").as_path()));
        assert_eq!(ini.in_mod.as_deref(), Some(r"data\a.ini"));
        let pak = data.iter().find(|e| e.name == "base.pak").unwrap();
        assert_eq!((pak.from.as_deref(), pak.beats.len()), (Some("A"), 0), "(over the game's own: no conflict)");
        let docs = compiled.list("docs").unwrap();
        assert_eq!(docs[0].real.as_deref(), Some(game.join(r"docs\readme.txt").as_path()), "(a folder no mod adds to)");
        let all = compiled.list_all().unwrap();
        assert_eq!(all.iter().map(|(path, _)| path.as_str()).collect::<Vec<_>>(), ["", "data", "docs"]);
        assert_eq!(all[1].1, data, "(as each folder's own listing)");
        assert!(compiled.entry(r"data\a.ini").is_ok());
        assert!(compiled.entry(r"data\nope.ini").is_err());
        let find = |typed: &str| -> Vec<(String, Option<String>)> {
            compiled.find(typed, 2).into_iter().map(|f| (f.path, f.from)).collect()
        };
        assert_eq!(find("A.ini"), [(r"data\a.ini".to_owned(), Some("B".to_owned()))]);
        assert_eq!(find("docs/read"), [(r"docs\readme.txt".to_owned(), None)], "(a folder no mod adds to)");
        // ("a": a.ini starts with it, base.pak has it, game.exe is the game's own)
        assert_eq!(find("a").iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), [r"data\a.ini", r"data\base.pak"]);
        assert!(find("nothing").is_empty() && find(" ").is_empty());
        for out in ["..", r"docs\..\..", r"C:\Windows", r"\Windows"] {
            assert!(compiled.list(out).is_err(), "{out}: out of the game's folder");
        }
    }
}
