//! A managed game's setup in the library: `Strata\Library\<Game>\`, with its mods, profiles and the folders Strata
//! uses for it (see docs/ROADMAP.md):
//!
//! ```text
//! <Game>\
//!   Mods\<Mod name>\      the mod's files + Mod.toml (mod_info)
//!   Profiles\<Profile>\   Load order.toml (load_order)
//!   Downloads\            archives (the default; the user may choose another folder)
//!   Game Output\          what the game or its ASIs write while running
//!   Generated\            merges and the serve list; rebuilt any time
//! ```
//!
//! - [`mod_info`] reads and writes `Mod.toml`.
//! - [`load_order`] reads and writes `Load order.toml`, and edits it.

pub mod load_order;
pub mod mod_info;

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{io, Error, Result};
use crate::files;
use load_order::{LoadOrder, SyncReport};

/// The profile a new game setup starts with.
pub const FIRST_PROFILE: &str = "Default";

/// One game's setup in the library.
#[derive(Debug, Clone)]
pub struct GameSetup {
    /// `Strata\Library\<Game>\`.
    pub dir: PathBuf,
}

impl GameSetup {
    /// The setup at `dir` (nothing is read or created yet).
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// `Mods\`.
    pub fn mods_dir(&self) -> PathBuf {
        self.dir.join("Mods")
    }

    /// `Profiles\`.
    pub fn profiles_dir(&self) -> PathBuf {
        self.dir.join("Profiles")
    }

    /// `Profiles\<name>\`.
    pub fn profile_dir(&self, name: &str) -> PathBuf {
        self.profiles_dir().join(name)
    }

    /// `Downloads\` (the default downloads folder).
    pub fn downloads_dir(&self) -> PathBuf {
        self.dir.join("Downloads")
    }

    /// `Game Output\`.
    pub fn output_dir(&self) -> PathBuf {
        self.dir.join("Game Output")
    }

    /// `Generated\`.
    pub fn generated_dir(&self) -> PathBuf {
        self.dir.join("Generated")
    }

    /// Creates the setup's folders that are missing, and the first profile when there is none.
    pub fn create_folders(&self) -> Result<()> {
        for dir in [self.mods_dir(), self.profiles_dir(), self.downloads_dir(), self.output_dir(), self.generated_dir()]
        {
            fs::create_dir_all(&dir).map_err(io("creating", &dir))?;
        }
        let readme = self.generated_dir().join("README.txt");
        if !readme.exists() {
            files::write_atomic(
                &readme,
                b"Strata builds this folder from your mods every time the game starts (merged files and the list of\r\n\
                  files the game is given). Don't edit anything here: it is replaced on the next start.\r\n",
            )?;
        }
        if self.profile_names()?.is_empty() {
            self.create_profile(FIRST_PROFILE)?;
        }
        Ok(())
    }

    /// The mods: the folder names in `Mods\`, sorted as Windows sorts them (without regard to case).
    pub fn mod_names(&self) -> Result<Vec<String>> {
        subfolders(&self.mods_dir())
    }

    /// The profiles: the folder names in `Profiles\`.
    pub fn profile_names(&self) -> Result<Vec<String>> {
        subfolders(&self.profiles_dir())
    }

    /// Creates an empty profile.
    pub fn create_profile(&self, name: &str) -> Result<String> {
        let name = files::folder_name(name)?;
        let dir = self.profile_dir(&name);
        if dir.exists() {
            return Err(Error::Exists { what: "profile", name });
        }
        LoadOrder::default().save(&dir)?;
        log::info!("profile created: {name}");
        Ok(name)
    }

    /// Copies a profile (its load order and anything else in its folder) under a new name.
    pub fn copy_profile(&self, from: &str, to: &str) -> Result<String> {
        let to = files::folder_name(to)?;
        let (src, dst) = (self.existing_profile(from)?, self.profile_dir(&to));
        if dst.exists() {
            return Err(Error::Exists { what: "profile", name: to });
        }
        copy_dir(&src, &dst)?;
        log::info!("profile copied: {from} -> {to}");
        Ok(to)
    }

    /// Renames a profile.
    pub fn rename_profile(&self, old: &str, new: &str) -> Result<String> {
        let new = files::folder_name(new)?;
        let src = self.existing_profile(old)?;
        let dst = self.profile_dir(&new);
        // (A change of case only is a rename of the same folder on Windows.)
        if dst.exists() && !old.eq_ignore_ascii_case(&new) {
            return Err(Error::Exists { what: "profile", name: new });
        }
        fs::rename(&src, &dst).map_err(io("renaming", &src))?;
        log::info!("profile renamed: {old} -> {new}");
        Ok(new)
    }

    /// Deletes a profile. The last one can't be deleted (a game always has one).
    pub fn delete_profile(&self, name: &str) -> Result<()> {
        let dir = self.existing_profile(name)?;
        if self.profile_names()?.len() <= 1 {
            return Err(Error::InvalidName { name: name.to_owned(), reason: "it is the only profile" });
        }
        fs::remove_dir_all(&dir).map_err(io("deleting", &dir))?;
        log::info!("profile deleted: {name}");
        Ok(())
    }

    /// A profile's load order, brought in step with the mod folders (see [`LoadOrder::sync`]). When the sync added
    /// mods, the load order is saved with them.
    pub fn load_order(&self, profile: &str) -> Result<(LoadOrder, SyncReport)> {
        let dir = self.existing_profile(profile)?;
        let mut order = LoadOrder::load(&dir)?;
        let report = order.sync(&self.mod_names()?);
        if !report.added.is_empty() {
            log::info!("profile {profile}: {} new mod(s) added at the bottom, off", report.added.len());
            order.save(&dir)?;
        }
        if !report.missing.is_empty() {
            log::warn!("profile {profile}: mod folder(s) missing: {}", report.missing.join(", "));
        }
        Ok((order, report))
    }

    /// Saves a profile's load order.
    pub fn save_load_order(&self, profile: &str, order: &LoadOrder) -> Result<()> {
        order.save(&self.existing_profile(profile)?)
    }

    fn existing_profile(&self, name: &str) -> Result<PathBuf> {
        let dir = self.profile_dir(name);
        if dir.is_dir() {
            Ok(dir)
        } else {
            Err(Error::NotFound { what: "profile", name: name.to_owned() })
        }
    }
}

/// The names of the folders in `dir` (none if it doesn't exist), sorted without regard to case.
fn subfolders(dir: &Path) -> Result<Vec<String>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io("reading", dir)(e)),
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    Ok(names)
}

/// Copies a folder and everything in it.
fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).map_err(io("creating", dst))?;
    for entry in fs::read_dir(src).map_err(io("reading", src))?.flatten() {
        let (from, to) = (entry.path(), dst.join(entry.file_name()));
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            copy_dir(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(io("copying", &from))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use load_order::Entry;

    fn setup() -> (tempfile::TempDir, GameSetup) {
        let dir = tempfile::tempdir().unwrap();
        let game = GameSetup::at(dir.path().join("Crimson Desert"));
        game.create_folders().unwrap();
        (dir, game)
    }

    #[test]
    fn a_new_setup_has_its_folders_and_a_default_profile() {
        let (_tmp, game) = setup();
        for sub in ["Mods", "Profiles", "Downloads", "Game Output", "Generated"] {
            assert!(game.dir.join(sub).is_dir(), "{sub}");
        }
        assert!(game.generated_dir().join("README.txt").is_file());
        assert_eq!(game.profile_names().unwrap(), [FIRST_PROFILE]);
        game.create_folders().unwrap(); // (again: nothing changes)
        assert_eq!(game.profile_names().unwrap(), [FIRST_PROFILE]);
    }

    #[test]
    fn mods_join_the_load_order_and_edits_are_kept() {
        let (_tmp, game) = setup();
        for m in ["Outfit Manager", "Barber Unlocked"] {
            fs::create_dir_all(game.mods_dir().join(m)).unwrap();
        }
        let (mut order, report) = game.load_order(FIRST_PROFILE).unwrap();
        assert_eq!(report.added, ["Barber Unlocked", "Outfit Manager"]);
        order.set_enabled("Outfit Manager", true).unwrap();
        game.save_load_order(FIRST_PROFILE, &order).unwrap();

        let (again, report) = game.load_order(FIRST_PROFILE).unwrap();
        assert!(report.added.is_empty() && report.missing.is_empty());
        assert_eq!(again.entries[1], Entry::Mod { name: "Outfit Manager".into(), enabled: true });
    }

    #[test]
    fn profiles() {
        let (_tmp, game) = setup();
        assert!(matches!(game.delete_profile(FIRST_PROFILE), Err(Error::InvalidName { .. })));
        game.create_profile("Testing").unwrap();
        assert!(matches!(game.create_profile("testing "), Err(Error::Exists { .. })));
        assert!(game.create_profile("bad/name").is_err());
        game.copy_profile("Testing", "Vanilla").unwrap();
        game.rename_profile("Vanilla", "Clean").unwrap();
        game.rename_profile("Clean", "clean").unwrap(); // (case only)
        game.delete_profile("Testing").unwrap();
        assert_eq!(game.profile_names().unwrap(), ["clean", FIRST_PROFILE]);
        assert!(matches!(game.load_order("Nope"), Err(Error::NotFound { .. })));
    }
}
