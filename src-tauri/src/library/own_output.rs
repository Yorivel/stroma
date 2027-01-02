//! A profile's own Game Output (#147): what the game and the tools write while that profile plays (shader caches, a mod's
//! settings) stays with it, in `Profiles\<Profile>\Game Output\`. As with its own saves (`profile_folders.rs`) the folder is
//! the switch: there, [`GameSetup::output_dir`] answers with it; gone, the profile shares the game's.

use std::path::Path;

use super::GameSetup;
use crate::error::{io, Result};
use crate::files::{self, FolderName};
use crate::profile_folders::{has, kept, put_away, start_with, take_back_kept, Kind, Off, Start};

impl GameSetup {
    /// Gives `profile` its own Game Output, started as `start` says.
    pub fn own_output_on(&self, profile: &FolderName, start: Start) -> Result<()> {
        let dir = self.profile_dir(profile);
        if has(&dir, Kind::Output) {
            return Ok(());
        }
        if start == Start::Kept && kept(&dir, Kind::Output) {
            return take_back_kept(&dir, Kind::Output);
        }
        let shared = self.shared_output_dir();
        start_with(&dir, Kind::Output, |new| {
            if start == Start::Copy && shared.is_dir() {
                files::copy_dir(&shared, new)?;
            }
            Ok(())
        })
    }

    /// `profile` shares the game's Game Output again; its own goes as `off` says.
    pub fn own_output_off(&self, profile: &FolderName, off: Off) -> Result<()> {
        let dir = self.profile_dir(profile);
        if !has(&dir, Kind::Output) {
            return Ok(());
        }
        if off == Off::Merge {
            let (own, shared) = (dir.join(Kind::Output.dir()), self.shared_output_dir());
            let moved = inside(&own)?;
            let there = moved.iter().map(|path| (own.join(path), shared.join(path)));
            let replaced = there.filter(|(from, to)| to.is_file() && !files::same_file(from, to));
            files::recycle_all(&replaced.map(|(_, to)| to).collect::<Vec<_>>())?;
            // (moved, not copied: shader caches can be gigabytes. Cut short, the rest is still the profile's own)
            for path in &moved {
                crate::session::move_file(&own.join(path), &shared.join(path))?;
            }
            // (only its folders are left, which nobody needs in the Recycle Bin)
            if inside(&own)?.is_empty() {
                std::fs::remove_dir_all(&own).map_err(io("remove", &own))?;
                log::info!("{}: own Game Output off ({off:?})", dir.display());
                return Ok(());
            }
        }
        put_away(&dir, Kind::Output, off)
    }

    /// The files of the shared Game Output that moving `profile`'s own into it would replace with others.
    pub fn own_output_replaces(&self, profile: &FolderName) -> Result<Vec<String>> {
        let (own, shared) = (self.profile_dir(profile).join(Kind::Output.dir()), self.shared_output_dir());
        if !own.is_dir() {
            return Ok(Vec::new());
        }
        let is_other =
            |path: &String| shared.join(path).is_file() && !files::same_file(&own.join(path), &shared.join(path));
        Ok(inside(&own)?.into_iter().filter(is_other).collect())
    }
}

/// Every file in `folder`, as its path in it.
fn inside(folder: &Path) -> Result<Vec<String>> {
    let found = files::files_in(folder)?;
    Ok(found.iter().map(|(path, _)| path.strip_prefix(folder).unwrap_or(path).display().to_string()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, GameSetup, FolderName) {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        let name = setup.create_profile("Other").unwrap();
        crate::testing::files(&setup.output_dir(), &[("bin\\a.ini", "shared"), ("same.txt", "same")]);
        (tmp, setup, name)
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn a_profile_with_its_own_writes_there_and_the_others_share() {
        let (_tmp, setup, name) = setup();
        let (other, main) = (setup.with_profile(&name), setup.with_profile(&FolderName::new("Default").unwrap()));
        assert_eq!(other.output_dir(), setup.shared_output_dir());
        setup.own_output_on(&name, Start::Copy).unwrap();
        let own = setup.profile_dir(&name).join("Game Output");
        assert_eq!((other.output_dir(), main.output_dir()), (own.clone(), setup.shared_output_dir()));
        assert_eq!(setup.output_dirs(), [setup.shared_output_dir(), own.clone()]);
        assert_eq!(read(&own.join("bin\\a.ini")), "shared");
        let layers = crate::session::layers(&other, &crate::library::load_order::LoadOrder::default());
        assert_eq!(layers.last().unwrap().dir, own, "the game gets its files");

        // (on already: what it has stays)
        crate::testing::files(&own, &[("bin\\a.ini", "mine")]);
        setup.own_output_on(&name, Start::Empty).unwrap();
        assert_eq!(read(&own.join("bin\\a.ini")), "mine");
        let copy = setup.copy_profile("Other", "Copy").unwrap();
        assert_eq!(read(&setup.with_profile(&copy).output_dir().join("bin\\a.ini")), "mine", "a copy has it too");
    }

    #[test]
    fn turned_off_it_is_kept_and_comes_back() {
        let (_tmp, setup, name) = setup();
        setup.own_output_on(&name, Start::Empty).unwrap();
        let other = setup.with_profile(&name);
        crate::testing::files(&other.output_dir(), &[("x.txt", "x")]);
        setup.own_output_off(&name, Off::Keep).unwrap();
        assert_eq!(other.output_dir(), setup.shared_output_dir());
        let copy = setup.copy_profile("Other", "Copy").unwrap();
        assert!(!kept(&setup.profile_dir(&copy), Kind::Output), "what it keeps aside isn't copied");
        setup.own_output_on(&name, Start::Kept).unwrap();
        assert_eq!(read(&other.output_dir().join("x.txt")), "x");
    }

    #[test]
    fn moved_into_the_shared_one_it_replaces_only_what_differs() {
        let (_tmp, setup, name) = setup();
        setup.own_output_on(&name, Start::Empty).unwrap();
        let own = setup.with_profile(&name).output_dir();
        crate::testing::files(&own, &[("same.txt", "same"), ("new\\b.ini", "b")]);
        assert_eq!(setup.own_output_replaces(&name).unwrap(), [""; 0]);
        setup.own_output_off(&name, Off::Merge).unwrap();
        assert!(!own.exists());
        let shared = setup.shared_output_dir();
        assert_eq!((read(&shared.join("new\\b.ini")), read(&shared.join("bin\\a.ini"))), ("b".into(), "shared".into()));

        setup.own_output_on(&name, Start::Empty).unwrap();
        crate::testing::files(&own, &[("bin\\a.ini", "mine")]);
        assert_eq!(setup.own_output_replaces(&name).unwrap(), ["bin\\a.ini"]);
    }

    #[test]
    fn a_session_gives_what_was_written_to_the_profile_it_played() {
        let (tmp, setup, name) = setup();
        setup.own_output_on(&name, Start::Empty).unwrap();
        let game = tmp.path().join("The Game");
        crate::testing::files(&game, &[("game.exe", "exe")]);
        let built = crate::session::Built { deployed: Vec::new(), served: 0, unserved: Vec::new() };
        crate::session::deploy(&setup.with_profile(&name), &game, &built).unwrap();
        crate::testing::files(&game, &[("log.txt", "written")]);
        // (ended by what opens the game next, on another profile)
        crate::session::end(&setup).unwrap();
        assert_eq!(read(&setup.with_profile(&name).output_dir().join("log.txt")), "written");
        assert!(!setup.shared_output_dir().join("log.txt").exists());
    }
}
