//! A **Lite** backup (#133): a mod that can be downloaded again goes in as its recipe (`library/recipe.rs`) and the files
//! of it that aren't in its archive; everything else whole, as in a full one. When in doubt a mod goes in whole: a backup
//! that is too large is a nuisance, one that is incomplete is none.
//!
//! The recipes are in [`FILE`], beside the game's folder in the `.zip`. A Stroma from before this knows no such file and
//! refuses the backup, where it would else bring in mods without their files.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::files::{Document, FolderName};
use crate::library::install::{is_archive, Unpacker};
use crate::library::recipe::{Archive, Recipe};
use crate::library::GameSetup;

/// The recipes' file, at the top of the `.zip`.
pub const FILE: &str = "Backup.toml";
/// What this Stroma writes. One that changes what a reader has to do gets the next number.
pub const FORMAT: u32 = 1;

/// What a Lite backup says of itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Lite {
    pub format: u32,
    /// The game's version then, as Steam numbers its builds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_build: Option<String>,
    /// The mods that are made again from their archives.
    #[serde(default, rename = "mod", skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<Recipe>,
}

impl Document for Lite {
    const HEADER: &'static str = "This is a Lite backup: these mods are downloaded again when Stroma restores it.
Their settings and the files you changed are in the backup, in the game's folder.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("format", "How to read this file: a Stroma that doesn't know the number has to be updated."),
        ("mod.archive", "What is downloaded, and how to tell that it is the same file."),
        ("mod.file", "Each file of the mod: where it goes, which one of the archive's it is, and its checksum."),
    ];
}

/// Why a mod goes in whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// Its archive isn't on this PC, or never was one: nothing can be compared.
    NoArchive,
    /// Nexus Mods doesn't offer its archive (any more).
    NotOffered,
    /// It has no file of its archive's.
    Other,
    /// Its archive couldn't be read.
    Unreadable,
    /// Its own files are still to come after an earlier restore: it goes in as it is, with its recipe.
    Waiting,
}

/// A mod whose archive is on this PC.
#[derive(Debug)]
pub struct Candidate {
    pub mod_name: FolderName,
    pub path: PathBuf,
    /// Its place on Nexus Mods is to be filled in by who asks there.
    pub archive: Archive,
}

/// A mod's files as they were when its recipe was made: path, size and when each was changed.
type Stamp = Vec<(String, u64, Option<SystemTime>)>;

fn stamp(game: &GameSetup, name: &FolderName) -> Result<Stamp> {
    let dir = game.mods_dir().join(name);
    let files = game.mod_files(name)?.into_iter().filter(|f| !f.dir);
    let of = |f: crate::library::mod_files::FileView| {
        let changed = dir.join(&f.path).metadata().and_then(|meta| meta.modified()).ok();
        (f.path, f.size, changed)
    };
    let mut all: Stamp = files.map(of).collect();
    all.sort();
    Ok(all)
}

/// What of a game's mods a Lite backup leaves out.
#[derive(Debug, Default)]
pub struct Decided {
    recipes: Vec<(Recipe, Stamp)>,
    /// Those that go in whole, and why.
    pub whole: Vec<(FolderName, Why)>,
}

impl Decided {
    /// Makes the recipe of `candidate`, which Nexus Mods offers; it goes in whole when that isn't possible.
    ///
    /// # Errors
    ///
    /// Only [`Error::Stopped`].
    pub fn add(&mut self, game: &GameSetup, candidate: Candidate, unpacker: Unpacker) -> Result<()> {
        let Candidate { mod_name, path, archive } = candidate;
        // (its files' times before they are read: a change while that goes on counts too)
        let made = stamp(game, &mod_name)
            .and_then(|stamp| Ok(game.recipe_of(&mod_name, &path, archive, unpacker)?.map(|recipe| (recipe, stamp))));
        let why = match made {
            Ok(Some(made)) => {
                self.recipes.push(made);
                return Ok(());
            }
            // (an archive's reader that was told to stop ends with an error of its own)
            _ if unpacker.stop.is_some_and(|stop| stop.load(Ordering::Relaxed)) => return Err(Error::Stopped),
            Ok(None) => Why::Other,
            Err(e) => {
                log::warn!("backup: {mod_name} goes in whole: {e}");
                Why::Unreadable
            }
        };
        self.whole.push((mod_name, why));
        Ok(())
    }

    /// How many mods are left out.
    pub fn count(&self) -> usize {
        self.recipes.len()
    }

    /// What has to be downloaded for them: each archive's MD5 and size.
    pub fn archives(&self) -> impl Iterator<Item = (&str, u64)> {
        self.recipes.iter().map(|(recipe, _)| (&*recipe.archive.md5, recipe.archive.size))
    }

    /// As it is written into the backup now: a mod that was changed or renamed since goes in whole after all.
    pub fn lite(&self, game: &GameSetup, game_build: Option<String>) -> Lite {
        let as_it_was = |(recipe, was): &&(Recipe, Stamp)| {
            let now = FolderName::new(&recipe.name).and_then(|name| stamp(game, &name));
            let same = now.is_ok_and(|now| now == *was);
            if !same {
                log::info!("backup: {} was changed meanwhile and goes in whole", recipe.name);
            }
            same
        };
        let mods = self.recipes.iter().filter(as_it_was).map(|(recipe, _)| recipe.clone()).collect();
        Lite { format: FORMAT, game_build, mods }
    }
}

/// The mods of `game` whose archive is on this PC, and the others. `told`: the bytes of the archives read, of how many.
pub fn candidates(
    game: &GameSetup,
    stop: &AtomicBool,
    told: &mut dyn FnMut(u64, u64),
) -> Result<(Vec<Candidate>, Decided)> {
    let (mut found, mut decided) = (Vec::new(), Decided::default());
    for name in game.mod_names()? {
        let info = game.mod_info(&name);
        if info.to_restore.is_some() {
            decided.whole.push((name, Why::Waiting));
            continue;
        }
        let path = info.source.map(PathBuf::from).filter(|p| p.is_file() && is_archive(p));
        match path {
            Some(path) => found.push((name, path)),
            None => decided.whole.push((name, Why::NoArchive)),
        }
    }
    let size = |path: &Path| path.metadata().map_or(0, |meta| meta.len());
    let total = found.iter().map(|(_, path)| size(path)).sum();
    // (one archive can be several mods')
    let mut read: HashMap<PathBuf, Archive> = HashMap::new();
    let (mut done, mut all) = (0, Vec::new());
    for (mod_name, path) in found {
        if stop.load(Ordering::Relaxed) {
            return Err(Error::Stopped);
        }
        told(done, total);
        done += size(&path);
        let archive = match read.get(&path) {
            Some(archive) => archive.clone(),
            None => match Archive::of(&path) {
                Ok(archive) => read.entry(path.clone()).insert_entry(archive).get().clone(),
                Err(e) => {
                    log::warn!("backup: {mod_name} goes in whole: {e}");
                    decided.whole.push((mod_name, Why::Unreadable));
                    continue;
                }
            },
        };
        all.push(Candidate { mod_name, path, archive });
    }
    told(total, total);
    Ok((all, decided))
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::backup::{back_up, game_in, import, restore, Include};
    use crate::games::ManagedGame;
    use crate::library::mod_info::{self, ModInfo};
    use crate::user_data::UserData;

    #[test]
    fn a_lite_backup_holds_only_what_cant_be_downloaded_again() {
        let tmp = tempfile::tempdir().unwrap();
        let data = UserData { dir: tmp.path().join("AppData") };
        data.create_folders().unwrap();
        let library = crate::libraries::add(&data, &tmp.path().join("A")).unwrap();
        let app = crate::games::tests::steam_app(&tmp, 7, "Game");
        let added = crate::games::add_steam_game_to(&data, &library, &[app], 7).unwrap();
        let game = ManagedGame::open(&data, &added.id).unwrap();
        let archive = tmp.path().join("Mod.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        zip.start_file("in/a.txt", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"a").unwrap();
        zip.finish().unwrap();
        let add = |name: &str, from: &std::path::Path, files: &[(&str, &str)]| {
            let dir = game.setup.mods_dir().join(name);
            crate::testing::files(&dir, files);
            let info = ModInfo { source: Some(from.display().to_string()), ..ModInfo::default() };
            info.write(&dir.join(mod_info::FILE)).unwrap();
        };
        add("Changed Since", &archive, &[("a.txt", "a")]);
        add("Edited", &archive, &[("a.txt", "a"), ("d/mine.txt", "mine")]);
        add("Hidden There", &archive, &[("a.txt", "a")]);
        add("Lost", &tmp.path().join("Lost.zip"), &[("a.txt", "a")]);
        add("Other", &archive, &[("a.txt", "something else")]);

        let (found, mut decided) = candidates(&game.setup, &AtomicBool::new(false), &mut |_, _| {}).unwrap();
        for candidate in found {
            if candidate.mod_name.as_str() == "Hidden There" {
                decided.whole.push((candidate.mod_name, Why::NotOffered));
            } else {
                decided.add(&game.setup, candidate, Unpacker::default()).unwrap();
            }
        }
        let mut whole: Vec<_> = decided.whole.iter().map(|(name, why)| (name.as_str(), *why)).collect();
        whole.sort_by_key(|(name, _)| *name);
        assert_eq!(whole, [("Hidden There", Why::NotOffered), ("Lost", Why::NoArchive), ("Other", Why::Other)]);
        assert_eq!(decided.count(), 2);

        crate::testing::files(&game.setup.mods_dir().join("Changed Since"), &[("a.txt", "changed")]);
        let (lite, to) = (decided.lite(&game.setup, Some("77".into())), tmp.path().join("lite.zip"));
        assert_eq!(lite.mods.iter().map(|m| &*m.name).collect::<Vec<_>>(), ["Edited"]);
        let include = Include { profiles: true, downloads: false };
        assert!(back_up(&data, &game, include, Some(&lite), &to, &AtomicBool::new(false), &mut |_, _| {}).unwrap());
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&to).unwrap()).unwrap();
        let mut text = String::new();
        zip.by_name(FILE).unwrap().read_to_string(&mut text).unwrap();
        assert_eq!(toml::from_str::<Lite>(&text).unwrap(), lite);
        for note in ["# This is a Lite backup", "# What is downloaded", "# Each file of the mod"] {
            assert!(text.contains(note), "{note}: {text}");
        }
        let has = |path: &str| zip.index_for_name(&format!("Game/Mods/{path}")).is_some();
        assert!(!has("Edited/a.txt") && has("Edited/d/mine.txt") && has("Edited/Mod.toml"));
        assert!(["Changed Since", "Hidden There", "Lost", "Other"].iter().all(|name| has(&format!("{name}/a.txt"))));

        // --- And back: into another library, its archive found by what is in it
        assert_eq!(game_in(&to).unwrap().as_str(), "Game");
        let back = crate::libraries::add(&data, &tmp.path().join("B")).unwrap();
        assert!(import(&to, &back, &AtomicBool::new(false), &mut |_, _| {}).unwrap().is_some());
        let new = GameSetup::at(back.dir.join("Game"));
        let waiting = new.waiting().unwrap();
        assert_eq!(waiting.iter().map(|w| w.mod_name.as_str()).collect::<Vec<_>>(), ["Edited"]);
        let trouble = |game: &GameSetup| {
            let info = game.mod_info(&waiting[0].mod_name);
            crate::library::check::Judge::default().trouble(&game.mods_dir().join("Edited"), &info).map(|t| t.kind)
        };
        assert_eq!(trouble(&new), Some(crate::library::check::Kind::ToRestore), "a launch leaves it out");
        let named = tmp.path().join("Downloads").join("another name.zip");
        std::fs::create_dir_all(named.parent().unwrap()).unwrap();
        std::fs::copy(&archive, &named).unwrap();
        let folders = [tmp.path().join("nowhere"), named.parent().unwrap().to_owned()];
        let found = restore::find(&[&waiting[0].recipe.archive], &folders, &[], &AtomicBool::new(false)).unwrap();
        assert_eq!(found.values().collect::<Vec<_>>(), [&named]);

        // (backed up again while it waits, renamed, beside a new mod of its old name; and a copy of it waits as well)
        let again = tmp.path().join("again.zip");
        let id = crate::games::GameId { library: back.id.clone(), folder: FolderName::new("Game").unwrap() };
        let second = ManagedGame::open(&data, &id.to_string()).unwrap();
        let mods = second.setup.mods_dir();
        std::fs::rename(mods.join("Edited"), mods.join("Renamed")).unwrap();
        let recipe = Recipe { name: "Edited".into(), ..waiting[0].recipe.clone() };
        crate::testing::files(&mods.join("Edited"), &[("a.txt", "a"), ("Mod.toml", "")]);
        let lite = Lite { mods: vec![recipe], ..lite };
        assert!(back_up(&data, &second, include, Some(&lite), &again, &AtomicBool::new(false), &mut |_, _| {}).unwrap());
        std::fs::remove_dir_all(mods.join("Edited")).unwrap();
        std::fs::rename(mods.join("Renamed"), mods.join("Edited")).unwrap();
        let wanted = restore::wanted_in(&again).unwrap().into_iter().map(|(name, _)| name);
        assert_eq!(wanted.collect::<Vec<_>>(), ["Edited", "Renamed"], "the one that waited then too");
        let third = crate::libraries::add(&data, &tmp.path().join("C")).unwrap();
        import(&again, &third, &AtomicBool::new(false), &mut |_, _| {}).unwrap();
        let third = GameSetup::at(third.dir.join("Game"));
        let waits =
            |game: &GameSetup| game.waiting().unwrap().iter().map(|w| w.mod_name.to_string()).collect::<Vec<_>>();
        assert_eq!(waits(&third), ["Edited", "Renamed"]);
        let copy = third.mods_dir().join("Copy");
        std::fs::create_dir_all(&copy).unwrap();
        std::fs::copy(third.mods_dir().join("Renamed/Mod.toml"), copy.join("Mod.toml")).unwrap();
        assert_eq!(waits(&third), ["Copy", "Edited", "Renamed"]);

        assert_eq!(new.restore(&waiting[0], &named, Unpacker::default(), || ()).unwrap(), Some(Vec::new()));
        assert_eq!(trouble(&new), None);
        let read = |game: &GameSetup, path: &str| std::fs::read(game.mods_dir().join(path)).unwrap();
        for path in ["Edited/a.txt", "Edited/d/mine.txt", "Changed Since/a.txt", "Other/a.txt"] {
            assert_eq!(read(&new, path), read(&game.setup, path), "{path}");
        }
        assert_eq!(new.mod_info(&waiting[0].mod_name).source, Some(named.display().to_string()));
        assert!(new.waiting().unwrap().is_empty() && !new.dir.join(restore::FILE).exists());
    }

    #[test]
    fn a_backup_of_a_newer_stroma_says_so() {
        let tmp = tempfile::tempdir().unwrap();
        let of = |text: &str| {
            let to = tmp.path().join("b.zip");
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&to).unwrap());
            for (name, content) in [("Game/Game.toml", ""), (FILE, text)] {
                zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(content.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
            restore::lite_in(&to)
        };
        assert!(of("format = 1").unwrap().is_some_and(|lite| lite.mods.is_empty()));
        assert!(of("format = 2\nmod = 'otherwise'").unwrap_err().to_string().contains("newer Stroma"));
    }
}
