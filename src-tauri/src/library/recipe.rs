//! How to make an installed mod again from the archive it came from (#133): for each of its files, which file of the
//! archive it is. Files are matched by what is in them, not by how they were installed, so it doesn't matter who
//! installed the mod, what its installer was answered, or whether a later Stroma lays archives out in another way. A file
//! that isn't in the archive is the user's own: a backup has to hold it whole.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use super::install::{is_archive, needs_seven_zip, unpack, unpack_as, Staged, Unpacker};
use super::mod_files::inside;
use super::mod_info::ModInfo;
use super::GameSetup;
use crate::error::{io, Error, Result};
use crate::files::{self, FolderName};

/// What a mod is made of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Recipe {
    /// The mod's folder.
    pub name: String,
    /// The archive.
    pub archive: Archive,
    /// The files that are in it.
    pub file: Vec<Part>,
}

impl Recipe {
    /// Whether 7-Zip is needed for it: its archive is a rar, or a file comes from one inside it.
    pub fn needs_seven_zip(&self) -> bool {
        let in_one = |part: &Part| Path::new(&part.from).ancestors().skip(1).any(needs_seven_zip);
        needs_seven_zip(Path::new(&self.archive.name)) || self.file.iter().any(in_one)
    }
}

/// An archive, as it can be found again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Archive {
    /// Its file name.
    pub name: String,
    pub size: u64,
    pub md5: String,
    /// Its page on Nexus Mods, and its file's id there.
    pub nexus_id: u64,
    pub nexus_file_id: u64,
}

impl Archive {
    /// What tells the archive at `path` from others; its place on Nexus Mods isn't known yet.
    pub fn of(path: &Path) -> Result<Self> {
        Ok(Self {
            name: path.file_name().map_or_default(|n| n.to_string_lossy().into_owned()),
            size: path.metadata().map_err(io("read", path))?.len(),
            md5: crate::nexus::lookup::md5_of(path)?,
            nexus_id: 0,
            nexus_file_id: 0,
        })
    }
}

/// A mod's file that is one of the archive's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Part {
    /// Its path in the mod, as it is on the disk.
    pub path: String,
    /// Its path in the archive; what is in an archive inside that one is in a folder of that one's name.
    pub from: String,
    pub sha256: String,
}

/// The SHA-256 of the file at `path`; [`Error::Stopped`] once `unpacker` is told to stop.
fn sha256_of(path: &Path, unpacker: Unpacker) -> Result<String> {
    let mut file = File::open(files::literal(path)).map_err(io("read", path))?;
    let (mut hasher, mut buffer) = (Sha256::new(), vec![0; 1 << 18]);
    loop {
        stopped(unpacker)?;
        let n = file.read(&mut buffer).map_err(io("read", path))?;
        if n == 0 {
            return Ok(files::hex(&hasher.finalize()));
        }
        hasher.update(&buffer[..n]);
    }
}

fn stopped(unpacker: Unpacker) -> Result<()> {
    if unpacker.stop.is_some_and(|stop| stop.load(Ordering::Relaxed)) {
        return Err(Error::Stopped);
    }
    Ok(())
}

/// The archive's files as they are unpacked now: those of each size, hashed once a file of that size is looked for.
struct Contents {
    top: PathBuf,
    by_size: HashMap<u64, Vec<(String, Option<String>)>>,
}

impl Contents {
    fn read(staged: &Staged) -> Result<Self> {
        let mut by_size: HashMap<_, Vec<_>> = HashMap::new();
        for file in staged.files()?.into_iter().filter(|f| !f.dir) {
            by_size.entry(file.size).or_default().push((file.path, None));
        }
        Ok(Self { top: staged.all(), by_size })
    }

    /// The path of one that has the content of a file of `size` bytes with the hash `hash`; of several the one most like `path`.
    fn find(&mut self, path: &str, size: u64, hash: &str, unpacker: Unpacker) -> Result<Option<String>> {
        let Some(same_size) = self.by_size.get_mut(&size) else { return Ok(None) };
        let mut best: Option<(usize, &str)> = None;
        for (at, known) in same_size {
            if known.is_none() {
                *known = Some(sha256_of(&self.top.join(&*at), unpacker)?);
            }
            if known.as_deref() != Some(hash) {
                continue;
            }
            let names = |path: &str| path.rsplit('\\').map(files::name_key).collect::<Vec<_>>();
            let alike = names(at).iter().zip(names(path)).take_while(|(a, b)| **a == *b).count();
            if best.is_none_or(|(most, _)| alike > most) {
                best = Some((alike, at));
            }
        }
        Ok(best.map(|(_, at)| at.to_owned()))
    }
}

/// Unpacks the archives among the unpacked files, and those in them. One that can't be is left as the file it is.
fn unpack_all_inside(staged: &Staged, unpacker: Unpacker) -> Result<bool> {
    const DEEP: usize = 3; // (deeper than authors pack; an archive made to hold itself has to end somewhere)
    let mut any = false;
    for _ in 0..DEEP {
        let archives: Vec<String> =
            staged.files()?.into_iter().filter(|f| !f.dir && is_archive(Path::new(&f.path))).map(|f| f.path).collect();
        let mut more = false;
        for path in archives {
            stopped(unpacker)?;
            if needs_seven_zip(Path::new(&path)) && unpacker.seven_zip.is_none() {
                continue;
            }
            match staged.unpack_inside(&path, unpacker) {
                Ok(()) => more = true,
                Err(e) => log::warn!("{path} inside an archive: {e}"),
            }
        }
        any |= more;
        if !more {
            break;
        }
    }
    Ok(any)
}

impl GameSetup {
    /// The recipe that makes the mod `name` from the archive at `archive`, which is `known`. None: none of its files is
    /// in there.
    pub fn recipe_of(
        &self,
        name: &FolderName,
        archive: &Path,
        known: Archive,
        unpacker: Unpacker,
    ) -> Result<Option<Recipe>> {
        let staged = self.staging_for(archive, ModInfo::default())?;
        unpack(archive, &staged.all(), unpacker)?;
        let dir = self.mods_dir().join(name);
        let mut left = Vec::new();
        for file in self.mod_files(name)?.into_iter().filter(|f| !f.dir) {
            let hash = sha256_of(&dir.join(&file.path), unpacker)?;
            left.push((file.path, file.size, hash));
        }
        let mut parts = take_found(&mut left, &mut Contents::read(&staged)?, unpacker)?;
        if !left.is_empty() && unpack_all_inside(&staged, unpacker)? {
            parts.extend(take_found(&mut left, &mut Contents::read(&staged)?, unpacker)?);
        }
        drop(staged);
        if parts.is_empty() {
            return Ok(None);
        }
        parts.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(Some(Recipe { name: name.to_string(), archive: known, file: parts }))
    }

    /// Gets the files of `recipe` that the mod's folder `dir` hasn't got yet out of `archive` (which may have another name by
    /// now), beside the mods: this takes long, and changes nothing. [`Ready::put_into`] does.
    pub fn get_ready(&self, recipe: &Recipe, archive: &Path, dir: &Path, unpacker: Unpacker) -> Result<Ready> {
        let staged = self.staging_for(archive, ModInfo::default())?;
        unpack_as(archive, Path::new(&recipe.archive.name), &staged.all(), unpacker)?;
        let mut left: Vec<&Part> = Vec::new();
        for part in &recipe.file {
            let to = dir.join(inside(&part.path)?);
            if !to.exists() || sha256_of(&to, unpacker)? != part.sha256 {
                left.push(part);
            }
        }
        // (those in the archive itself before the archives in it are unpacked: that takes these away)
        left = lay_ready(&left, &staged, unpacker)?;
        if !left.is_empty() && unpack_all_inside(&staged, unpacker)? {
            left = lay_ready(&left, &staged, unpacker)?;
        }
        let missing = left.into_iter().map(|part| part.path.clone()).collect();
        Ok(Ready { staged, parts: recipe.file.clone(), missing })
    }
}

/// The files of a mod, ready to go into its folder.
pub struct Ready {
    staged: Staged,
    parts: Vec<Part>,
    /// Those the archive hasn't got.
    missing: Vec<String>,
}

impl Ready {
    /// Puts them into the mod's folder `dir`. Answers with the paths of those that couldn't be made as they were: the
    /// archive hasn't got them, or something else is there.
    pub fn put_into(self, dir: &Path) -> Result<Vec<String>> {
        let mut wrong = self.missing;
        for part in &self.parts {
            let path = inside(&part.path)?;
            let (from, to) = (self.staged.root().join(path), dir.join(path));
            if to.exists() {
                if sha256_of(&to, Unpacker::default())? != part.sha256 && !wrong.contains(&part.path) {
                    wrong.push(part.path.clone());
                }
            } else if from.is_file() {
                files::create_dirs(to.parent())?;
                files::rename(&from, &to).map_err(io("write", &to))?;
            } else if !wrong.contains(&part.path) {
                wrong.push(part.path.clone()); // (it was there before, and was taken away meanwhile)
            }
        }
        Ok(wrong)
    }
}

/// Takes the files out of `left` (path, size, hash) that are among the archive's `contents`.
fn take_found(left: &mut Vec<(String, u64, String)>, contents: &mut Contents, unpacker: Unpacker) -> Result<Vec<Part>> {
    let mut parts = Vec::new();
    for (path, size, sha256) in std::mem::take(left) {
        match contents.find(&path, size, &sha256, unpacker)? {
            Some(from) => parts.push(Part { path, from, sha256 }),
            None => left.push((path, size, sha256)),
        }
    }
    Ok(parts)
}

/// Copies those of `parts` that are among the files `staged` has unpacked, and are what they should be, to where they are
/// in the mod (one can be there several times); answers with the others.
fn lay_ready<'a>(parts: &[&'a Part], staged: &Staged, unpacker: Unpacker) -> Result<Vec<&'a Part>> {
    let mut left = Vec::new();
    for part in parts {
        let from = staged.all().join(inside(&part.from)?);
        if !from.is_file() || sha256_of(&from, unpacker)? != part.sha256 {
            left.push(*part);
            continue;
        }
        let to = staged.root().join(inside(&part.path)?);
        files::create_dirs(to.parent())?;
        std::fs::copy(files::literal(&from), files::literal(&to)).map_err(io("copy", &to))?;
    }
    Ok(left)
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::super::mod_files::list;
    use super::*;
    use crate::files::Document as _;
    use crate::library::mod_info::FILE;

    fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, content) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(content).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    /// A game with the mod "A" of `files`, installed from an archive of `archive`.
    fn installed(archive: &[u8], files: &[(&str, &str)]) -> (tempfile::TempDir, GameSetup, FolderName, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let (game, name) = (GameSetup::at(tmp.path().join("Game")), FolderName::new("A").unwrap());
        game.create_folders().unwrap();
        let from = tmp.path().join("A-12-1-0.zip");
        std::fs::write(&from, archive).unwrap();
        crate::testing::files(&game.mods_dir().join("A"), files);
        let info = ModInfo { source: Some(from.display().to_string()), nexus_id: Some(12), ..ModInfo::default() };
        info.write(&game.mods_dir().join("A").join(FILE)).unwrap();
        (tmp, game, name, from)
    }

    fn recipe_of(game: &GameSetup, name: &FolderName, from: &Path, unpacker: Unpacker) -> Option<Recipe> {
        game.recipe_of(name, from, Archive::of(from).unwrap(), unpacker).unwrap()
    }

    fn make_again(game: &GameSetup, recipe: &Recipe, from: &Path, to: &Path, by: Unpacker) -> Result<Vec<String>> {
        game.get_ready(recipe, from, to, by)?.put_into(to)
    }

    /// The files of the mod that a backup has to hold beside `recipe`.
    fn own(game: &GameSetup, recipe: &Recipe) -> Vec<String> {
        let all = all_in(&game.mods_dir().join(&recipe.name)).into_iter().map(|(path, _)| path);
        all.filter(|path| recipe.file.iter().all(|part| part.path != *path)).collect()
    }

    fn all_in(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let files = list(dir, &[]).unwrap().into_iter().filter(|f| !f.dir);
        files.map(|f| (f.path.clone(), std::fs::read(dir.join(&f.path)).unwrap())).collect()
    }

    #[test]
    fn a_mod_is_made_again_from_its_archive_and_the_users_own_files() {
        let inner = zipped(&[("deep/i.txt", b"inner")]);
        let archive = zipped(&[
            ("Pick/Light/a.txt", b"light"),
            ("Pick/Full/a.txt", b"full"),
            ("b.txt", b"b"),
            ("In.zip", &inner),
        ]);
        // (renamed, hidden, edited, new, from an archive in the archive, and one file in two places)
        let files = [
            ("Data/a.txt", "full"),
            ("b.txt.mohidden", "b"),
            ("again/b.txt", "b"),
            ("i.txt", "inner"),
            ("mine.txt", "mine"),
        ];
        let (_tmp, game, name, from) = installed(&archive, &files);
        let recipe = recipe_of(&game, &name, &from, Unpacker::default()).unwrap();
        let of = |path: &str| recipe.file.iter().find(|p| p.path == path).map(|p| p.from.as_str());
        assert_eq!(of(r"Data\a.txt"), Some(r"Pick\Full\a.txt"));
        assert_eq!((of("b.txt.mohidden"), of(r"again\b.txt")), (Some("b.txt"), Some("b.txt")));
        assert_eq!(of("i.txt"), Some(r"In.zip\deep\i.txt"));
        assert_eq!(recipe.archive.size, archive.len() as u64);
        let own = own(&game, &recipe);
        assert_eq!(own, ["mine.txt", FILE], "a backup holds these");

        let (dir, new) = (game.mods_dir().join("A"), game.mods_dir().join("New"));
        for path in &own {
            std::fs::create_dir_all(&new).unwrap();
            std::fs::copy(dir.join(path), new.join(path)).unwrap();
        }
        assert_eq!(make_again(&game, &recipe, &from, &new, Unpacker::default()).unwrap(), Vec::<String>::new());
        assert_eq!(all_in(&new), all_in(&dir));
        assert_eq!(
            make_again(&game, &recipe, &from, &new, Unpacker::default()).unwrap(),
            Vec::<String>::new(),
            "again"
        );
    }

    #[test]
    fn what_comes_out_otherwise_is_named() {
        let (tmp, game, name, from) =
            installed(&zipped(&[("a.txt", b"a"), ("b.txt", b"b")]), &[("a.txt", "a"), ("b.txt", "b")]);
        let recipe = recipe_of(&game, &name, &from, Unpacker::default()).unwrap();
        let other = tmp.path().join("Other.zip");
        std::fs::write(&other, zipped(&[("a.txt", b"a"), ("b.txt", b"another")])).unwrap();
        let new = game.mods_dir().join("New");
        assert_eq!(make_again(&game, &recipe, &other, &new, Unpacker::default()).unwrap(), ["b.txt"]);
        assert!(new.join("a.txt").is_file() && !new.join("b.txt").exists());
        // (a path out of the mod's folder, in a backup somebody made up)
        let mut bad = recipe;
        bad.file[0].path = r"..\out.txt".into();
        assert!(make_again(&game, &bad, &other, &new, Unpacker::default()).is_err());
        assert!(!game.mods_dir().join("out.txt").exists());
    }

    #[test]
    fn a_rar_anywhere_in_it_needs_seven_zip_whatever_its_name_is_now() {
        let of = |name: &str, from: &str| {
            let archive = Archive { name: name.into(), size: 1, md5: String::new(), nexus_id: 0, nexus_file_id: 0 };
            let part = Part { path: "a.txt".into(), from: from.into(), sha256: String::new() };
            Recipe { name: "A".into(), archive, file: vec![part] }.needs_seven_zip()
        };
        assert!(of("A.RAR", "a.txt") && of("A.zip", r"In.zip\Deep.rar\d\a.txt"));
        assert!(!of("A.zip", r"In.zip\a.txt") && !of("A.7z", "own.rar"));
        // (found by what is in it: a browser or the user named it otherwise)
        let (tmp, game, name, from) = installed(&zipped(&[("a.txt", b"a")]), &[("a.txt", "a")]);
        let recipe = recipe_of(&game, &name, &from, Unpacker::default()).unwrap();
        let old = tmp.path().join("A.7z");
        std::fs::copy(&from, &old).unwrap();
        let new = game.mods_dir().join("New");
        assert_eq!(make_again(&game, &recipe, &old, &new, Unpacker::default()).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_mod_that_isnt_from_its_archive_has_no_recipe() {
        let (_tmp, game, name, from) = installed(&zipped(&[("a.txt", b"a")]), &[("z.txt", "z")]);
        assert_eq!(recipe_of(&game, &name, &from, Unpacker::default()), None);
    }

    /// Makes every mod of the game folder `STROMA_LIBRARY` (a copy) again beside itself, and compares every file.
    /// `STROMA_SEVEN_ZIP`: `7z.exe`.
    #[test]
    #[ignore = "reads a real list"]
    fn real_recipes() {
        let game = GameSetup::at(std::env::var("STROMA_LIBRARY").unwrap());
        let seven_zip = PathBuf::from(std::env::var("STROMA_SEVEN_ZIP").unwrap());
        let unpacker = Unpacker { seven_zip: Some(&seven_zip), ..Unpacker::default() };
        let (mut made, mut whole, mut left_out, mut kept) = (0, 0, 0, 0);
        for name in game.mod_names().unwrap() {
            let dir = game.mods_dir().join(&name);
            let size = files::size_of(&dir);
            let from = game.mod_info(&name).source.map(PathBuf::from).filter(|from| from.is_file());
            let Some(recipe) = from.as_ref().and_then(|from| recipe_of(&game, &name, from, unpacker)) else {
                println!("WHOLE {name} ({size} bytes)");
                (whole, kept) = (whole + 1, kept + size);
                continue;
            };
            let new = tempfile::tempdir_in(&game.dir).unwrap();
            let own = own(&game, &recipe);
            for path in &own {
                let to = new.path().join(path);
                files::create_dirs(to.parent()).unwrap();
                kept += std::fs::copy(dir.join(path), to).unwrap();
            }
            let wrong = make_again(&game, &recipe, &from.unwrap(), new.path(), unpacker);
            assert_eq!(wrong.unwrap(), Vec::<String>::new(), "{name}");
            let hashed =
                |dir: &Path| all_in(dir).into_iter().map(|(p, c)| (p, files::hex(&Sha256::digest(c)))).collect();
            let (was, is): (Vec<_>, Vec<_>) = (hashed(&dir), hashed(new.path()));
            assert_eq!(was, is, "{name}");
            if own.len() > 1 {
                println!(
                    "OWN {name}: {} of {} files, such as {:?}",
                    own.len() - 1,
                    was.len(),
                    &own[..own.len().min(3)]
                );
            }
            (made, left_out) = (made + 1, left_out + size);
        }
        println!("{made} made again, {whole} whole; {left_out} bytes of mods with a recipe, {kept} bytes to hold");
    }
}
