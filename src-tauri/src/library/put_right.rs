//! Installed mods whose files lie where the game doesn't look, though Stroma knows the place now: an earlier version
//! installed them before it learned theirs. They are found when a game is opened, and put right where they are: the files
//! move inside the mod's folder, nothing is unpacked again and nothing deleted.
//!
//! What the user sorted or changed in a mod is theirs: such a mod is left alone (Fix Files... is there for it).

use std::path::Path;

use stroma_game_api::{GamePlugin, Use};

use super::check::Judge;
use super::mod_changes::split;
use super::GameSetup;
use crate::error::{io, Result};
use crate::files::{self, FolderName};

/// A file's path in the mod, and the one it belongs at.
type Move = (String, String);

/// How many of the files at `paths`, in `dir`, the game doesn't look for where they are.
fn astray<'a>(plugin: &dyn GamePlugin, judge: Judge, dir: &Path, paths: impl Iterator<Item = &'a String>) -> usize {
    paths.filter(|p| matches!(plugin.uses(p, &dir.join(p), judge.game), Use::Elsewhere)).count()
}

impl GameSetup {
    /// The mods [`Self::put_right`] would help, by name.
    pub fn misplaced(&self, judge: Judge) -> Result<Vec<String>> {
        let mut found = Vec::new();
        for name in self.mod_names()? {
            // (one mod that can't be read is no reason to miss the others)
            match self.moves_to_right(&name, judge) {
                Ok(moves) if !moves.is_empty() => found.push(name.to_string()),
                Ok(_) => {}
                Err(e) => log::warn!("{name}: where its files belong can't be told: {e}"),
            }
        }
        Ok(found)
    }

    /// Moves the files of the mod `name` where an install would put them now. Whether there was anything to move; when a
    /// file can't be, all are back where they were.
    pub fn put_right(&self, name: &str, judge: Judge) -> Result<bool> {
        let name = self.existing_mod(name)?;
        let dir = self.mods_dir().join(&name);
        let plan = self.moves_to_right(&name, judge)?;
        for (at, (from, to)) in plan.iter().enumerate() {
            let target = dir.join(to);
            let moved = files::create_dirs(target.parent())
                .and_then(|()| std::fs::rename(dir.join(from), &target).map_err(io("move", dir.join(from))));
            if let Err(e) = moved {
                for (from, to) in plan[..at].iter().rev() {
                    if let Err(e) = std::fs::rename(dir.join(to), dir.join(from)) {
                        log::error!("{name}: {to} couldn't go back to {from}: {e}");
                    }
                }
                return Err(e);
            }
        }
        for (from, _) in &plan {
            files::remove_empty_parents(&dir.join(from), &dir);
        }
        if !plan.is_empty() {
            log::info!("{name}: {} file(s) put where the game looks for them", plan.len());
        }
        Ok(!plan.is_empty())
    }

    /// What would have to move for the mod `name` to lie as an install puts it now; nothing when that wouldn't help, or
    /// when the user had a hand in how it lies.
    fn moves_to_right(&self, name: &FolderName, judge: Judge) -> Result<Vec<Move>> {
        let Some(plugin) = judge.plugin else { return Ok(Vec::new()) };
        let info = self.mod_info(name);
        let theirs = info.tool.is_some() || info.layout.is_some() || info.changes() > 0;
        // (one of no archive and no other manager was made here, by the user)
        let made_here = info.source.is_none() && info.imported_from.is_none();
        if theirs || made_here || info.parts().is_some() || !info.fomod.is_empty() {
            return Ok(Vec::new());
        }
        let dir = self.mods_dir().join(name);
        let list = self.mod_files(name)?;
        let paths: Vec<String> = list.iter().filter(|f| !f.dir).map(|f| f.path.clone()).collect();
        let strays = |p: &&String| matches!(plugin.uses(p, &dir.join(p), judge.game), Use::Elsewhere);
        if list.iter().any(|f| f.hidden) || !paths.iter().filter(strays).any(|p| plugin.knows(split(p).1)) {
            return Ok(Vec::new());
        }
        // (the plugin sorts a folder on the disk: empty files stand in for the mod's, each with its path in it)
        let stand_in = self.staging_place();
        let laid = sort_stand_ins(plugin, &stand_in, &paths);
        if let Err(e) = files::missing_ok(std::fs::remove_dir_all(&stand_in)) {
            log::warn!("{} couldn't be cleared: {e}", stand_in.display());
        }
        let laid = laid?;
        // (fewer than there were: two would have to share a place, which is the user's to decide)
        let helps = laid.len() == paths.len()
            && astray(plugin, judge, &dir, laid.iter().map(|(_, to)| to)) < astray(plugin, judge, &dir, paths.iter());
        let mut moves: Vec<Move> = if helps { laid } else { Vec::new() };
        moves.retain(|(from, to)| from != to);
        if moves.iter().any(|(_, to)| dir.join(to).exists()) {
            return Ok(Vec::new());
        }
        Ok(moves)
    }
}

/// Has `plugin` sort stand-ins for the files at `paths` in the new folder `at`: where each came to lie. Empty when they
/// would be parts to choose from.
fn sort_stand_ins(plugin: &dyn GamePlugin, at: &Path, paths: &[String]) -> Result<Vec<Move>> {
    files::create_dirs([at])?;
    for path in paths {
        let file = at.join(path);
        files::create_dirs(file.parent())?;
        std::fs::write(&file, path).map_err(io("create", &file))?;
    }
    if plugin.prepare(at)?.parts.is_some() {
        return Ok(Vec::new());
    }
    let read = |(file, _): (std::path::PathBuf, std::fs::Metadata)| {
        let from = std::fs::read_to_string(&file).map_err(io("read", &file))?;
        let to = file.strip_prefix(at).unwrap_or(&file);
        Ok((from, to.to_string_lossy().into_owned()))
    };
    files::files_in(at)?.into_iter().map(read).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::touch;

    const INFO: &str = "source = 'C:\\Downloads\\a.zip'\n";

    /// A library of The Witcher's with the mod `Mod`: these files, and `info` in its `Mod.toml`.
    fn library(paths: &[&str], info: &str) -> (tempfile::TempDir, GameSetup) {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        let dir = setup.mods_dir().join("Mod");
        touch(&dir, paths);
        std::fs::write(dir.join("Mod.toml"), info).unwrap();
        (tmp, setup)
    }

    fn judge() -> Judge<'static> {
        Judge { plugin: Some(crate::plugins::for_steam(20_900).unwrap()), game: None }
    }

    fn there(setup: &GameSetup) -> Vec<String> {
        let mut files: Vec<_> =
            setup.mod_files("Mod").unwrap().into_iter().filter(|f| !f.dir).map(|f| f.path).collect();
        files.sort();
        files
    }

    #[test]
    fn files_an_older_stroma_left_astray_go_where_the_game_looks() {
        for (was, now) in [
            (&["ReadMe.txt", "q2108.qst"][..], &["Data\\Override\\q2108.qst", "ReadMe.txt"][..]),
            // (half of it was in place)
            (
                &["Data\\Override\\a.dds", "Driad\\b.dds", "Morenn\\c.dds"],
                &["Data\\Override\\Driad\\b.dds", "Data\\Override\\Morenn\\c.dds", "Data\\Override\\a.dds"],
            ),
            (&["z_Card\\a.bik", "z_Script\\b.ncs"], &["Data\\z_Card\\a.bik", "Data\\z_Script\\b.ncs"]),
        ] {
            let (_tmp, setup) = library(was, INFO);
            assert_eq!(setup.misplaced(judge()).unwrap(), ["Mod"], "{was:?}");
            assert!(setup.put_right("Mod", judge()).unwrap());
            assert_eq!(there(&setup), now);
            // (the empty folders are gone, and it is done once)
            assert!(!setup.mods_dir().join("Mod\\Driad").exists());
            assert_eq!(setup.misplaced(judge()).unwrap(), Vec::<String>::new());
            assert!(!setup.put_right("Mod", judge()).unwrap());
        }
    }

    #[test]
    fn a_skyrim_mod_with_root_builders_folder_goes_beside_the_exe() {
        let judge = Judge { plugin: Some(crate::plugins::for_steam(489_830).unwrap()), game: None };
        let imported = "imported-from = 'C:\\MO2\\mods\\Mod'\n";
        let (_tmp, setup) = library(&["Data\\a.esp", "Data\\Root\\d3dx9_42.dll", "Data\\Root\\enb\\b.fx"], imported);
        assert_eq!(setup.misplaced(judge).unwrap(), ["Mod"]);
        assert!(setup.put_right("Mod", judge).unwrap());
        assert_eq!(there(&setup), ["Data\\a.esp", "d3dx9_42.dll", "enb\\b.fx"]);
        assert_eq!(setup.misplaced(judge).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_mod_in_place_or_in_the_users_hands_stays_as_it_is() {
        let sorted = format!("{INFO}[layout]\nroot = 'x'\n");
        let edited = format!("{INFO}[[moved]]\nfrom = 'a.qst'\nto = 'b.qst'\n");
        for (paths, info) in [
            (&["Data\\Override\\a.qst", "readme.txt"][..], INFO),
            (&["backup\\launcher.exe", "Data\\a.bik"], INFO),
            (&["b.qst"], &sorted),
            (&["b.qst"], &edited),
            (&["b.qst"], "version = '1'\n"),
            (&["b.qst", "c.dds.stromahidden"], INFO),
            // (two for one place)
            (&["b.qst", "Data\\Override\\b.qst"], INFO),
        ] {
            let (_tmp, setup) = library(paths, info);
            let before = there(&setup);
            assert_eq!(setup.misplaced(judge()).unwrap(), Vec::<String>::new(), "{paths:?} {info}");
            assert!(!setup.put_right("Mod", judge()).unwrap());
            assert_eq!(there(&setup), before);
        }
    }

    #[test]
    fn a_file_that_cant_move_leaves_all_where_they_were() {
        let (_tmp, setup) = library(&["a.qst", "b.qst"], INFO);
        let before = there(&setup);
        // (a file open without sharing its deletion can't be renamed)
        let mut open = std::fs::OpenOptions::new();
        let locked = std::os::windows::fs::OpenOptionsExt::share_mode(open.read(true), 1)
            .open(setup.mods_dir().join("Mod\\b.qst"))
            .unwrap();
        assert!(setup.put_right("Mod", judge()).is_err());
        drop(locked);
        assert_eq!(there(&setup), before);
    }

    /// What would move in a real library's mods: `STROMA_LIBRARY` names the game's folder in it, `STROMA_PLUGIN` its
    /// Steam number. With `STROMA_PUT_RIGHT` it moves them: for a copy.
    #[test]
    #[ignore = "reads a real library"]
    fn real_mods() {
        let setup = GameSetup::at(std::env::var("STROMA_LIBRARY").unwrap());
        let id = std::env::var("STROMA_PLUGIN").unwrap().parse().unwrap();
        let judge = Judge { plugin: crate::plugins::for_steam(id), game: None };
        let start = std::time::Instant::now();
        let names = setup.misplaced(judge).unwrap();
        println!("found in {:?}", start.elapsed());
        for name in names {
            let moves = setup.moves_to_right(&FolderName::new(&name).unwrap(), judge).unwrap();
            println!("{name}: {} moves, such as {:?}", moves.len(), &moves[..moves.len().min(3)]);
            if std::env::var_os("STROMA_PUT_RIGHT").is_some() {
                println!("  put right: {:?}", setup.put_right(&name, judge));
            }
        }
    }
}
