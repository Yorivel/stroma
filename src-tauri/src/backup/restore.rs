//! Restoring a Lite backup (#133). Its archives are looked for first, on this PC by checksum; whoever asks looks for the
//! others on Nexus Mods and doesn't start when one can't be had. The game then comes in at once, its left-out mods
//! waiting in their places (`ModInfo::to_restore`; a launch leaves them out), and each is made again as its archive is
//! there: now, after its download, or days later. The recipes stay in the game's folder ([`FILE`]) until the last is.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use zip::ZipArchive;

use super::lite::{self, Lite};
use crate::error::{io, Error, Result};
use crate::files::{self, Document as _, FolderName};
use crate::library::install::Unpacker;
use crate::library::mod_info::{self, ModInfo};
use crate::library::recipe::{Archive, Recipe};
use crate::library::GameSetup;

/// The recipes of a game whose mods aren't all restored yet, in its folder.
pub const FILE: &str = "Restore.toml";

/// The archives found on this PC, by their MD5.
pub type Found = HashMap<String, PathBuf>;

/// The number of a backup's format, read before the rest: a newer one may not read as this one's.
#[derive(serde::Deserialize)]
struct Format {
    format: u32,
}

/// The recipes `text` says, of the file `name` in `archive`.
fn recipes_in(archive: &Path, name: &str, text: &str) -> Result<Lite> {
    let bad = |message: String| Error::Parse { path: archive.to_owned(), message };
    let broken = |e: toml::de::Error| bad(format!("its {name}: {}", e.message()));
    if toml::from_str::<Format>(text).map_err(broken)?.format > lite::FORMAT {
        return Err(bad("it was made by a newer Stroma: update Stroma to restore it".into()));
    }
    toml::from_str(text).map_err(broken)
}

/// The text of the file `name` in the backup; None: it has none.
fn text_in(zip: &mut ZipArchive<BufReader<File>>, archive: &Path, name: &str) -> Result<Option<String>> {
    if zip.index_for_name(name).is_none() {
        return Ok(None);
    }
    let mut text = String::new();
    let mut entry = zip.by_name(name).map_err(|e| Error::Parse { path: archive.to_owned(), message: e.to_string() })?;
    entry.read_to_string(&mut text).map_err(io("read", archive))?;
    Ok(Some(text))
}

/// The Lite part of the backup `archive`; None: it is a full one.
///
/// # Errors
///
/// When it can't be read, or was made by a Stroma that knows more than this one.
pub fn lite_in(archive: &Path) -> Result<Option<Lite>> {
    let text = text_in(&mut open(archive)?, archive, lite::FILE)?;
    text.map(|text| recipes_in(archive, lite::FILE, &text)).transpose()
}

/// The mods of the backup `archive` that need their archives, by the names they get: those a Lite one left out, and in any
/// backup those that waited for their files as it was made.
pub fn wanted_in(archive: &Path) -> Result<Vec<(String, Recipe)>> {
    let mut wanted: Vec<_> =
        lite_in(archive)?.map_or_default(|lite| lite.mods).into_iter().map(|r| (r.name.clone(), r)).collect();
    let top = super::game_in(archive)?;
    let mut zip = open(archive)?;
    let Some(text) = text_in(&mut zip, archive, &format!("{top}/{FILE}"))? else { return Ok(wanted) };
    let before = recipes_in(archive, FILE, &text)?;
    let mods: Vec<String> = zip.file_names().flatten().map(std::borrow::Cow::into_owned).collect();
    for path in mods {
        let Some(rest) = path.strip_prefix(&format!("{top}/Mods/")) else { continue };
        let Some((name, mod_info::FILE)) = rest.split_once('/') else { continue };
        let info: Option<ModInfo> = text_in(&mut zip, archive, &path)?.and_then(|text| toml::from_str(&text).ok());
        let recipe = info.and_then(|info| info.to_restore).and_then(|of| before.mods.iter().find(|r| r.name == of));
        wanted.extend(recipe.map(|recipe| (name.to_owned(), recipe.clone())));
    }
    Ok(wanted)
}

fn open(archive: &Path) -> Result<ZipArchive<BufReader<File>>> {
    ZipArchive::new(BufReader::new(File::open(archive).map_err(io("read", archive))?))
        .map_err(|e| Error::Parse { path: archive.to_owned(), message: e.to_string() })
}

/// The archives of the mods `wanted` that are in the backup itself, with its downloads, by their MD5; and the folders these
/// were installed from.
pub fn inside(backup: &Path, wanted: &[(String, Recipe)]) -> Result<(HashSet<String>, Vec<PathBuf>)> {
    let top = super::game_in(backup)?;
    let mut zip = open(backup)?;
    let (mut here, mut folders) = (HashSet::new(), Vec::new());
    for (name, recipe) in wanted {
        let archive = &recipe.archive;
        // (a backup is checked whole as it is made, so a file's name and size are enough here; its checksum is
        // compared before it is used)
        if let Ok(entry) = zip.by_name(&format!("{top}/Downloads/{}", archive.name)) {
            if entry.size() == archive.size {
                here.insert(archive.md5.clone());
            }
        }
        let text = text_in(&mut zip, backup, &format!("{top}/Mods/{name}/{}", mod_info::FILE))?;
        let info: Option<ModInfo> = text.and_then(|text| toml::from_str(&text).ok());
        let from = info.and_then(|info| info.source).and_then(|source| Some(Path::new(&source).parent()?.to_owned()));
        folders.extend(from.filter(|dir| !folders.contains(dir)));
    }
    Ok((here, folders))
}

/// Looks for the archives `wanted` in `folders` (not in the folders in them) and among `files`. Those of the right size are
/// read, whatever their names. A folder or file that can't be read has none.
pub fn find(wanted: &[&Archive], folders: &[PathBuf], files: &[PathBuf], stop: &AtomicBool) -> Result<Found> {
    let mut left: HashMap<u64, HashSet<&str>> = HashMap::new();
    for archive in wanted {
        left.entry(archive.size).or_default().insert(&archive.md5);
    }
    let in_folders = folders.iter().flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten());
    let (mut found, mut seen) = (Found::new(), HashSet::new());
    for path in files.iter().cloned().chain(in_folders.map(|entry| entry.path())) {
        let Ok(meta) = path.metadata() else { continue };
        let Some(sums) = left.get_mut(&meta.len()).filter(|sums| meta.is_file() && !sums.is_empty()) else { continue };
        if !seen.insert(path.clone()) {
            continue;
        }
        if stop.load(Ordering::Relaxed) {
            return Err(Error::Stopped);
        }
        match crate::nexus::lookup::md5_of(&path) {
            Ok(md5) if sums.remove(&*md5) => drop(found.insert(md5, path)),
            Ok(_) => {}
            Err(e) => log::warn!("restore: {e}"),
        }
    }
    Ok(found)
}

/// Has the mods of `lite` wait for their files in the game's folder `game`, which was just unpacked. Those that waited
/// already as it was backed up go on waiting.
pub(super) fn wait_for(game: &GameSetup, lite: &Lite) -> Result<()> {
    let at = game.dir.join(FILE);
    let mut mods = Lite::read(&at)?.map_or_default(|old| old.mods);
    let mut taken: HashSet<String> = mods.iter().map(|recipe| recipe.name.clone()).collect();
    for recipe in &lite.mods {
        // (one that waited may have been renamed since: its recipe goes by the name it had)
        let mut name = recipe.name.clone();
        while !taken.insert(name.clone()) {
            name.push('+');
        }
        let dir = game.mods_dir().join(FolderName::new(&recipe.name)?);
        files::create_dirs(Some(&dir))?;
        let info_at = dir.join(mod_info::FILE);
        let info = ModInfo::read(&info_at)?.unwrap_or_default();
        ModInfo { to_restore: Some(name.clone()), ..info }.write(&info_at)?;
        mods.push(Recipe { name, ..recipe.clone() });
    }
    Lite { mods, ..lite.clone() }.write(&at)
}

/// A mod whose files aren't there yet.
#[derive(Debug, Clone)]
pub struct Waiting {
    /// The name it has now.
    pub mod_name: FolderName,
    pub recipe: Recipe,
}

impl GameSetup {
    /// The mods that wait for their files.
    ///
    /// # Errors
    ///
    /// When the recipes can't be read (they stay as they are).
    pub fn waiting(&self) -> Result<Vec<Waiting>> {
        let Some(lite) = Lite::read(&self.dir.join(FILE))? else { return Ok(Vec::new()) };
        let recipes: HashMap<String, Recipe> = lite.mods.into_iter().map(|r| (r.name.clone(), r)).collect();
        let mut waiting = Vec::new();
        for mod_name in self.mod_names()? {
            // (one whose record can't be read is marked in the list; it doesn't keep the others from their files)
            let of = self.waits_for(&mod_name).unwrap_or_else(|e| {
                log::warn!("restore: {e}");
                None
            });
            if let Some(recipe) = of.and_then(|name| recipes.get(&name).cloned()) {
                waiting.push(Waiting { mod_name, recipe });
            }
        }
        Ok(waiting)
    }

    /// The recipe the mod `name` waits with.
    fn waits_for(&self, name: &FolderName) -> Result<Option<String>> {
        let info = ModInfo::read(&self.mods_dir().join(name).join(mod_info::FILE))?;
        Ok(info.and_then(|info| info.to_restore))
    }

    /// Makes `waiting`'s mod again from `archive`, which is the one it wants; `turn`: takes the turn to change the game, for
    /// the short while something is written. Answers with the paths of those files that couldn't be made as they were:
    /// it goes on waiting then. None: the mod was renamed or deleted, or has its files, by the time they were ready.
    pub fn restore<T>(
        &self,
        waiting: &Waiting,
        archive: &Path,
        unpacker: Unpacker,
        turn: impl FnOnce() -> T,
    ) -> Result<Option<Vec<String>>> {
        let Waiting { mod_name, recipe } = waiting;
        let dir = self.mods_dir().join(mod_name);
        let ready = self.get_ready(recipe, archive, &dir, unpacker)?;
        let _turn = turn();
        if self.waits_for(mod_name)?.as_ref() != Some(&recipe.name) {
            return Ok(None);
        }
        let wrong = ready.put_into(&dir)?;
        if wrong.is_empty() {
            let source = Some(archive.display().to_string());
            self.edit_mod_info(mod_name, |info| {
                info.to_restore = None;
                info.source = source;
            })?;
            // (the mod is whole: a recipe left over is in nobody's way)
            if let Err(e) = self.drop_recipe(&recipe.name) {
                log::warn!("restore: {e}");
            }
        }
        Ok(Some(wrong))
    }

    /// Takes the recipe `name` out once no mod waits with it (a copy may), and the file with the last. That of a mod that was
    /// deleted stays: it can come back from the Recycle Bin.
    fn drop_recipe(&self, name: &str) -> Result<()> {
        for other in self.mod_names()? {
            if self.waits_for(&other)?.as_deref() == Some(name) {
                return Ok(());
            }
        }
        let at = self.dir.join(FILE);
        let Some(mut lite) = Lite::read(&at)? else { return Ok(()) };
        lite.mods.retain(|recipe| recipe.name != name);
        if lite.mods.is_empty() {
            std::fs::remove_file(&at).map_err(io("delete", &at))
        } else {
            lite.write(&at)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    #[test]
    fn mods_wait_until_each_has_its_files() {
        let tmp = tempfile::tempdir().unwrap();
        let game = GameSetup::at(tmp.path().join("Game"));
        game.create_folders().unwrap();
        let archive = tmp.path().join("Mod.zip");
        let mut zip = zip::ZipWriter::new(File::create(&archive).unwrap());
        zip.start_file("a.txt", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"a").unwrap();
        zip.finish().unwrap();
        crate::testing::files(&game.mods_dir().join("One"), &[("a.txt", "a")]);
        let of = |name: &str| {
            let known = Archive::of(&archive).unwrap();
            let one = FolderName::new("One").unwrap();
            let recipe = game.recipe_of(&one, &archive, known, Unpacker::default()).unwrap().unwrap();
            Recipe { name: name.into(), ..recipe }
        };
        let lite = Lite { format: lite::FORMAT, game_build: None, mods: vec![of("One"), of("Two")] };
        std::fs::remove_dir_all(game.mods_dir().join("One")).unwrap();
        wait_for(&game, &lite).unwrap();
        let waiting = game.waiting().unwrap();
        let waits = || game.waiting().unwrap().iter().map(|w| w.mod_name.to_string()).collect::<Vec<_>>();
        let restore = |waiting| game.restore(waiting, &archive, Unpacker::default(), || ()).unwrap();

        // (one with a broken record doesn't keep the others from theirs)
        let broken = game.mods_dir().join("Broken");
        crate::testing::files(&broken, &[("Mod.toml", "= broken")]);
        assert_eq!(waits(), ["One", "Two"]);
        std::fs::remove_dir_all(broken).unwrap();

        // (deleted, then back from the Recycle Bin: its recipe is still there, also when the others are done)
        let (one, bin) = (game.mods_dir().join("One"), tmp.path().join("Bin"));
        std::fs::rename(&one, &bin).unwrap();
        assert_eq!(restore(&waiting[0]), None, "it went while its files were made ready");
        assert_eq!(restore(&waiting[1]), Some(Vec::new()));
        assert_eq!(waits(), Vec::<String>::new());
        std::fs::rename(&bin, &one).unwrap();
        assert_eq!(waits(), ["One"]);

        // (something of the user's in the place of a file stays, and the mod goes on waiting)
        crate::testing::files(&one, &[("a.txt", "mine")]);
        assert_eq!(restore(&waiting[0]), Some(vec!["a.txt".to_owned()]));
        assert_eq!(std::fs::read(one.join("a.txt")).unwrap(), b"mine");
        std::fs::remove_file(one.join("a.txt")).unwrap();
        assert_eq!(restore(&waiting[0]), Some(Vec::new()));
        assert_eq!(std::fs::read(one.join("a.txt")).unwrap(), b"a");
        assert!(!game.dir.join(FILE).exists(), "nothing waits any more");
    }
}
