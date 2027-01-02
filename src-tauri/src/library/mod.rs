//! A managed game's setup in its library (`X:\StromaLibrary\<Game>\`, `crate::libraries`), with its mods, profiles and the folders Stroma
//! uses for it (see docs/ROADMAP.md):
//!
//! ```text
//! <Game>\
//!   Mods\<Mod name>\      the mod's files + Mod.toml (mod_info)
//!   Profiles\<Profile>\   Load order.toml (load_order)
//!   Downloads\            archives (the default; the user may choose another folder)
//!   Game Output\          what the game or its ASIs write while running
//!   Generated\            what launches need (the index, files made from several mods); made again at any time
//!   Update notes.toml     the game updates' notes on mods (games::update)
//!   Save Notes.toml       which mods each save was made with (save_notes)
//!   Save Copies\          copies of saves whose mods are no longer the same (save_copies)
//!   Tools.toml            the game's tools, for the Tools view (tools)
//! ```
//!
//! Names from the interface are checked ([`FolderName`]) and matched to the folders on disk without regard to case,
//! as Windows does: asking for profile `default` finds `Default`.
//!
//! - [`archive_check`] compares a mod with the archive it came from.
//! - [`downloads`] lists the archives in the game's downloads folder.
//! - [`downloaded_saves`] puts saved games from an archive into a profile's own saves.
//! - [`saves_back`] copies a profile's own saves to the game's, for when Stroma goes.
//! - [`undo`] takes back the last changes to a profile's load order.
//! - [`install`] installs a mod from an archive.
//! - [`fomod`] reads a FOMOD installer and works out its questions and files.
//! - [`found`] lists what clean-ups took out of the game's folder, and puts it back.
//! - [`mod_info`] reads and writes `Mod.toml`.
//! - [`meta_ini`] reads what Mod Organizer 2 says about a mod folder that came from there.
//! - [`mod_files`] lists a mod's files and hides them from the game, and takes care of `Game Output`.
//! - [`check`] tells whether the game gets anything from a mod.
//! - [`layout`] is which of an archive's files make up the mod, and where they go.
//! - [`load_order`] reads and writes `Load order.toml`, and edits it.
//! - [`save_copies`] copies saves before a start with other mods than they were made with.
//! - [`save_notes`] knows which mods each save was made with (`Save Notes.toml`).
//! - [`tools`] reads and writes the game's tools (`Tools.toml`).

pub mod archive_check;
pub mod check;
pub mod collections;
pub mod downloaded_saves;
pub mod downloads;
pub mod fault_search;
pub mod fomod;
pub mod found;
pub mod from_game;
pub mod install;
pub mod layout;
pub mod list_lock;
pub mod load_order;
pub mod made_with;
pub mod meta_ini;
pub mod mod_additions;
pub mod mod_changes;
pub mod mod_files;
pub mod mod_info;
pub mod mod_texts;
pub mod own_output;
pub mod put_right;
pub mod recipe;
pub mod relations;
pub mod rules;
pub mod save_copies;
pub mod save_notes;
pub mod saved_order;
pub mod saves_back;
pub mod take_over;
pub mod tools;
pub mod undo;

/// The mods' folder's name, in a game's library folder.
pub const MODS_DIR: &str = "Mods";
/// What a clean-up of the game's folder moved out of it (`games/vanilla.rs`), a dated folder per clean-up.
pub const FOUND_DIR: &str = "Found in Game Folder";
/// Where the old version of a mod being replaced waits until the new one is in its place.
pub const REPLACED_DIR: &str = "Replaced";

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{io, Error, Result};
use crate::files::{self, same_name, Document, FolderName};
use crate::profile_folders::Kind;
use load_order::{Choice, LoadOrder, SyncReport};
use mod_info::{ModInfo, PartsChoice as _};

/// The profile a new game setup starts with.
pub const FIRST_PROFILE: &str = "Default";

/// What `Generated\README.txt` says.
const GENERATED_README: &[u8] =
    b"Stroma builds this folder from your mods every time the game starts (merged files and the list of\r\n\
      files the game is given). Don't edit anything here: it is replaced on the next start.\r\n";

/// One game's setup in the library.
#[derive(Debug, Clone)]
pub struct GameSetup {
    /// `X:\StromaLibrary\<Game>\`: the game's folder in its library.
    pub dir: PathBuf,
    /// The profile it is worked on with, which may have its own `Game Output\` ([`Self::output_dir`]).
    profile: Option<FolderName>,
}

impl GameSetup {
    /// The setup at `dir` (nothing is read or created yet).
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into(), profile: None }
    }

    /// The same setup, worked on with `profile`: what the game wrote is that profile's.
    pub fn with_profile(&self, profile: &FolderName) -> Self {
        Self { dir: self.dir.clone(), profile: Some(profile.clone()) }
    }

    /// `Mods\`.
    pub fn mods_dir(&self) -> PathBuf {
        self.dir.join(MODS_DIR)
    }

    /// `Profiles\`.
    pub fn profiles_dir(&self) -> PathBuf {
        self.dir.join("Profiles")
    }

    /// `Profiles\<name>\`.
    pub fn profile_dir(&self, name: &FolderName) -> PathBuf {
        self.profiles_dir().join(name)
    }

    /// `Downloads\` (the default downloads folder).
    pub fn downloads_dir(&self) -> PathBuf {
        self.dir.join("Downloads")
    }

    /// Where the files go that the game writes: the own `Game Output\` of the profile it is worked on with
    /// ([`Self::with_profile`]) when that has one (#147), else the one all the others share.
    pub fn output_dir(&self) -> PathBuf {
        let own = self.profile.as_ref().map(|profile| self.profile_dir(profile).join(Kind::Output.dir()));
        own.filter(|own| own.is_dir()).unwrap_or_else(|| self.shared_output_dir())
    }

    /// The `Game Output\` that every profile without its own shares.
    pub fn shared_output_dir(&self) -> PathBuf {
        self.dir.join(Kind::Output.dir())
    }

    /// Every `Game Output\` there is: the shared one, then the profiles' own.
    pub fn output_dirs(&self) -> Vec<PathBuf> {
        let profiles = self.profile_names().unwrap_or_default();
        let own = profiles.iter().map(|name| self.profile_dir(name).join(Kind::Output.dir()));
        std::iter::once(self.shared_output_dir()).chain(own).filter(|dir| dir.is_dir()).collect()
    }

    /// How many files all of them hold.
    pub fn output_count(&self) -> usize {
        self.output_dirs().iter().map(|dir| files::files_in(dir).map_or(0, |files| files.len())).sum()
    }

    /// `Generated\`.
    pub fn generated_dir(&self) -> PathBuf {
        self.dir.join("Generated")
    }

    /// `Found in Game Folder\`.
    pub fn found_dir(&self) -> PathBuf {
        self.dir.join(FOUND_DIR)
    }

    /// Where the old versions of replaced mods wait to be deleted; one stays when neither the Recycle Bin took it nor the
    /// user let it go for good.
    pub fn replaced_dir(&self) -> PathBuf {
        self.dir.join(REPLACED_DIR)
    }

    /// The clean-ups' folders in `Found in Game Folder\`, the newest first.
    pub fn found_folders(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.found_dir()) else { return Vec::new() };
        let mut found: Vec<(std::time::SystemTime, String)> = entries
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| {
                let when = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                (when, e.file_name().to_string_lossy().into_owned())
            })
            .collect();
        found.sort_by(|a, b| b.cmp(a));
        found.into_iter().map(|(_, name)| name).collect()
    }

    /// Makes a clean-up's folder (`folder`, else the newest) a mod: moved into `Mods\` as "Found in Game Folder
    /// <folder>" (its paths are the game folder's, as a mod's are), where the load order takes it in turned off.
    /// `Found in Game Folder\` goes when it is empty after. Answers with the mod's name.
    pub fn mod_from_found(&self, folder: Option<&str>) -> Result<FolderName> {
        let folder = match folder {
            Some(name) => FolderName::new(name)?.to_string(),
            None => self.found_folders().into_iter().next().ok_or_else(|| Error::not_found("folder", FOUND_DIR))?,
        };
        let from = self.found_dir().join(&folder);
        if !from.is_dir() {
            return Err(Error::not_found("folder", format!("{FOUND_DIR}\\{folder}")));
        }
        let name = self.free_mod_name(&FolderName::new(&format!("{FOUND_DIR} {folder}"))?)?;
        let to = self.mods_dir().join(&name);
        fs::create_dir_all(self.mods_dir()).map_err(io("create", self.mods_dir()))?;
        fs::rename(&from, &to).map_err(io("move", &from))?;
        let _ = fs::remove_dir(self.found_dir()); // (only when empty)
        log::info!("mod made from {}: {name}", from.display());
        Ok(name)
    }

    /// Creates the setup's folders that are missing, and the first profile when there is none.
    pub fn create_folders(&self) -> Result<()> {
        files::create_dirs([
            self.mods_dir(),
            self.profiles_dir(),
            self.downloads_dir(),
            self.shared_output_dir(),
            self.generated_dir(),
        ])?;
        let readme = self.generated_dir().join("README.txt");
        if !readme.exists() {
            files::write_atomic(&readme, GENERATED_README)?;
        }
        if self.profile_names()?.is_empty() {
            self.create_profile(FIRST_PROFILE)?;
        }
        Ok(())
    }

    /// The mods: the folders in `Mods\`, sorted as Windows sorts them.
    pub fn mod_names(&self) -> Result<Vec<FolderName>> {
        folder_names(&self.mods_dir(), "mod")
    }

    /// What `Mod.toml` says about a mod (nothing when it has none, or it is broken: that is logged).
    pub fn mod_info(&self, name: &FolderName) -> ModInfo {
        ModInfo::read_or_default(&self.mod_info_file(name))
    }

    /// A mod's `Mod.toml` to change and write again: an error when it is broken, as its content would be lost.
    pub fn mod_info_to_change(&self, name: &FolderName) -> Result<ModInfo> {
        ModInfo::read_to_change(&self.mod_info_file(name))
    }

    /// Where a mod's `Mod.toml` is.
    fn mod_info_file(&self, name: &FolderName) -> PathBuf {
        self.mods_dir().join(name).join(mod_info::FILE)
    }

    /// Changes a mod's `Mod.toml`.
    pub fn edit_mod_info(&self, name: &str, edit: impl FnOnce(&mut ModInfo)) -> Result<()> {
        let name = self.existing_mod(name)?;
        let mut info = self.mod_info_to_change(&name)?;
        edit(&mut info);
        info.write(&self.mod_info_file(&name))
    }

    /// Sets what Stroma does with a mod's updates (`Mod.toml`'s `updates`; none: shows them).
    pub fn set_mod_updates(&self, name: &str, updates: Option<mod_info::Updates>) -> Result<()> {
        self.edit_mod_info(name, |info| info.updates = updates)
    }

    /// Notes what the user said about a file that could be a mod's update: that it is, or (`Err`) that it is something else.
    pub fn answer_update(&self, name: &str, said: std::result::Result<u64, mod_info::DifferentFile>) -> Result<()> {
        self.edit_mod_info(name, |info| {
            let answers = &mut info.update_answers;
            match said {
                Ok(file) => answers.update = Some(file),
                Err(other) => {
                    answers.update = answers.update.filter(|&file| file != other.file);
                    answers.different.retain(|one| one.file != other.file);
                    answers.different.push(other);
                }
            }
        })
    }

    /// Forgets those answers: Stroma asks again.
    pub fn ask_update_again(&self, name: &str) -> Result<()> {
        self.edit_mod_info(name, |info| info.update_answers = mod_info::UpdateAnswers::default())
    }

    /// Marks a mod as a tool, with where its files go, or (None) as an ordinary mod again (#65).
    pub fn set_mod_tool(&self, name: &str, tool: Option<mod_info::ToolFiles>) -> Result<()> {
        self.edit_mod_info(name, |info| info.tool = tool)
    }

    /// The mod `name` refers to, as its folder is named on disk.
    pub fn existing_mod(&self, name: &str) -> Result<FolderName> {
        let wanted = FolderName::new(name)?;
        self.mod_names()?.into_iter().find(|m| same_name(m, &wanted)).ok_or_else(|| Error::not_found("mod", wanted))
    }

    /// Renames a mod (a change of case only is fine): its folder, then its entry in every profile, which keeps its
    /// place, whether it is on and its parts. Every profile is read first, and a failure while writing puts all of it
    /// back: a profile left with the old name would lose the mod's place. Answers with the new name.
    pub fn rename_mod(&self, old: &str, new: &str) -> Result<FolderName> {
        let old = self.existing_mod(old)?;
        let new = FolderName::new(new)?;
        if self.mod_names()?.iter().any(|m| same_name(m, &new) && *m != old) {
            return Err(Error::exists("mod", new));
        }
        if new == old {
            return Ok(new);
        }
        let orders = self.saved_load_orders()?;
        tools::tools(self)?;
        let (src, dst) = (self.mods_dir().join(&old), self.mods_dir().join(&new));
        fs::rename(&src, &dst).map_err(io("rename", &src))?;
        let written = orders
            .iter()
            .try_for_each(|(profile, order)| {
                let mut order = order.clone();
                order.rename_mod(&old, &new);
                self.save_load_order(profile, &order)
            })
            .and_then(|()| tools::rename_mod(self, &old, &new));
        if let Err(e) = written {
            for (profile, order) in &orders {
                if let Err(e) = self.save_load_order(profile, order) {
                    log::error!("profile {profile}: its load order couldn't be put back: {e}");
                }
            }
            if let Err(e) = fs::rename(&dst, &src) {
                log::error!("{}: couldn't be put back to {old}: {e}", dst.display());
            }
            return Err(e);
        }
        for (profile, _) in &orders {
            // (the saved lists go along: only giving up changes hangs on them, so the renaming isn't undone for one)
            let renamed = self.change_saved(profile, |order| {
                order.rename_mod(&old, &new);
                Ok(())
            });
            let renamed = renamed.and(fault_search::FaultSearch::rename_mod(&self.profile_dir(profile), &old, &new));
            let renamed = renamed.and(self.rename_in_lock(profile, &old, &new));
            if let Err(e) = renamed {
                log::warn!("profile {profile}: {e}");
            }
        }
        save_notes::rename_mod(self, &old, &new);
        log::info!("mod renamed: {old} -> {new}");
        Ok(new)
    }

    /// Deletes mods: their folders go to the Recycle Bin, whole (as a profile does), and their entries leave every
    /// profile. Of those whose folder is gone already only the entries go; those nobody knows are left out (asked again after
    /// the bin refused one), unless all are. Every profile is read first: with one that can't be, nothing is deleted.
    pub fn delete_mods(&self, names: &[String]) -> Result<()> {
        let orders = self.saved_load_orders()?;
        let listed = |name: &str| {
            let mut entries =
                orders.iter().flat_map(|(_, order)| &order.entries).filter_map(load_order::Entry::mod_name);
            entries.find(|listed| same_name(listed, name)).cloned()
        };
        let mut mods = Vec::new();
        let mut missing = None;
        for name in names {
            match self.existing_mod(name) {
                Ok(name) => mods.push(name),
                Err(e @ Error::NotFound { .. }) => match listed(name) {
                    Some(name) => mods.push(name),
                    None => missing = Some(e),
                },
                Err(e) => return Err(e),
            }
        }
        if let Some(e) = missing.filter(|_| mods.is_empty()) {
            return Err(e);
        }
        let folders: Vec<PathBuf> = mods.iter().map(|name| self.mods_dir().join(name)).collect();
        let deleted = files::recycle_all(&folders);
        // (the entries of those that went, also when another couldn't)
        mods.retain(|name| !self.mods_dir().join(name).exists());
        for name in &mods {
            log::info!("mod deleted: {name}");
        }
        deleted.and(self.forget_in(orders, &mods))
    }

    /// Takes the mod `name` out of the game and of every profile, without the Recycle Bin: its files are elsewhere now.
    /// Out of the mods it goes in one step, to `held` on the same drive; `is_whole`, asked of its folder then, whether it is as it
    /// was there. False: it isn't, and the mod is back in its place.
    ///
    /// # Errors
    ///
    /// Something can't be moved or written. The mod may be at `held` then, whole: nothing clears that.
    pub fn take_away(&self, name: &FolderName, held: &Path, is_whole: &dyn Fn(&Path) -> Result<bool>) -> Result<bool> {
        let orders = self.saved_load_orders()?;
        let (at, away) = (self.mods_dir().join(name), self.staging_place());
        files::create_dirs(held.parent().into_iter().chain(away.parent()))?;
        files::rename(&at, held).map_err(io("move", &at))?;
        crate::mover::cut();
        let whole = is_whole(held);
        if !matches!(whole, Ok(true)) {
            files::rename(held, &at).map_err(io("move", held))?;
            return whole;
        }
        files::rename(held, &away).map_err(io("move", held))?;
        crate::mover::cut();
        // (what stays of it is cleared at the next start)
        if let Err(e) = crate::mover::remove_all(&away) {
            log::warn!("what is left of {name} is cleared later: {e}");
        }
        self.forget_in(orders, std::slice::from_ref(name)).map(|()| true)
    }

    /// Takes the entries of `mods`, which are gone, out of every profile.
    fn forget_mods(&self, mods: &[FolderName]) -> Result<()> {
        self.forget_in(self.saved_load_orders()?, mods)
    }

    fn forget_in(&self, orders: Vec<(FolderName, LoadOrder)>, mods: &[FolderName]) -> Result<()> {
        // (every profile, also when one before it couldn't be written)
        let mut written = Ok(());
        for (profile, mut order) in orders {
            for name in mods {
                order.remove_mod(name);
            }
            written = written.and(self.save_load_order(&profile, &order));
        }
        written
    }

    /// Every profile's saved load order (not brought in step with the mod folders: opening a profile does that).
    fn saved_load_orders(&self) -> Result<Vec<(FolderName, LoadOrder)>> {
        let read = |p: FolderName| self.saved_load_order(&p).map(|order| (p, order));
        self.profile_names()?.into_iter().map(read).collect()
    }

    /// The mods no profile has on (left behind by a collection's update, say): what Clean Up Unused Mods offers to
    /// remove. A tool (`Mod.toml`'s `tool`) is run rather than turned on, so it is never one.
    pub fn unused_mods(&self) -> Result<Vec<FolderName>> {
        let mut on = Vec::new();
        for profile in self.profile_names()? {
            let order = LoadOrder::load(&self.profile_dir(&profile))?;
            // (on in the saved list counts too: that may be gone back to)
            let saved = self.saved_beside(&profile, &order).unwrap_or_default();
            for entry in order.entries.into_iter().chain(saved.entries) {
                if let load_order::Entry::Mod { name, enabled: true, .. } = entry {
                    on.push(name);
                }
            }
        }
        Ok(self
            .mod_names()?
            .into_iter()
            .filter(|m| !on.iter().any(|o| same_name(o, m)) && self.mod_info(m).tool.is_none())
            .collect())
    }

    /// The profiles: the folders in `Profiles\`, sorted as Windows sorts them.
    pub fn profile_names(&self) -> Result<Vec<FolderName>> {
        folder_names(&self.profiles_dir(), "profile")
    }

    /// The profile `name` refers to, as its folder is named on disk.
    pub fn existing_profile(&self, name: &str) -> Result<FolderName> {
        let wanted = FolderName::new(name)?;
        self.profile_names()?
            .into_iter()
            .find(|p| same_name(p, &wanted))
            .ok_or_else(|| Error::not_found("profile", wanted))
    }

    /// `name` checked, and free: no profile has it, other than `except` (the one being renamed).
    fn free_profile(&self, name: &str, except: Option<&FolderName>) -> Result<FolderName> {
        let name = FolderName::new(name)?;
        let taken = self.profile_names()?.into_iter().any(|p| same_name(&p, &name) && Some(&p) != except);
        if taken {
            return Err(Error::exists("profile", name));
        }
        Ok(name)
    }

    /// Creates an empty profile; answers with its name as created.
    pub fn create_profile(&self, name: &str) -> Result<FolderName> {
        let name = self.free_profile(name, None)?;
        LoadOrder::default().save(&self.profile_dir(&name))?;
        log::info!("profile created: {name}");
        Ok(name)
    }

    /// Copies a profile (its load order and anything else in its folder, but not the saves, settings and Game Output it only
    /// keeps aside: those stay its own) under a new name. The copy is made in
    /// `Generated\Copying` and renamed into place once whole, so a copy cut short (a failure, a crash) never shows as
    /// a profile; what is left there is cleared by the next copy.
    pub fn copy_profile(&self, from: &str, to: &str) -> Result<FolderName> {
        let from = self.existing_profile(from)?;
        let to = self.free_profile(to, None)?;
        let partial = self.generated_dir().join("Copying");
        files::missing_ok(fs::remove_dir_all(&partial)).map_err(io("clear", &partial))?;
        let part = partial.join(&to);
        let aside = Kind::EVERY.map(Kind::kept_dir);
        let src = self.profile_dir(&from);
        fs::create_dir_all(&part).map_err(io("create", &part))?;
        for entry in fs::read_dir(&src).map_err(io("read", &src))? {
            let entry = entry.map_err(io("read", &src))?;
            let (path, to) = (entry.path(), part.join(entry.file_name()));
            if entry.file_name() == saved_order::FILE || entry.file_name() == list_lock::FILE {
                continue; // (the copy starts as the list is now, and is the user's own)
            }
            if !path.is_dir() {
                fs::copy(&path, &to).map_err(io("copy", &path))?;
            } else if !aside.iter().any(|a| entry.file_name().eq_ignore_ascii_case(a)) {
                files::copy_dir(&path, &to)?;
            }
        }
        if let Err(e) = collections::copied(&part, &from) {
            log::warn!("profile {to}: its collections stay as the copied file has them: {e}");
        }
        files::rename(&part, &self.profile_dir(&to)).map_err(io("move", &part))?;
        log::info!("profile copied: {from} -> {to}");
        Ok(to)
    }

    /// Renames a profile (a change of case only is fine); answers with the new name.
    pub fn rename_profile(&self, old: &str, new: &str) -> Result<FolderName> {
        let old = self.existing_profile(old)?;
        let new = self.free_profile(new, Some(&old))?;
        if new != old {
            let src = self.profile_dir(&old);
            fs::rename(&src, self.profile_dir(&new)).map_err(io("rename", src))?;
            log::info!("profile renamed: {old} -> {new}");
            for other in self.profile_names()? {
                if let Err(e) = collections::original_renamed(&self.profile_dir(&other), &old, &new) {
                    log::warn!("profile {other}: still names \"{old}\" as its original: {e}");
                }
            }
        }
        Ok(new)
    }

    /// Deletes a profile: its folder goes to the Recycle Bin, whole (so it can be restored, and a failure half way
    /// can't leave half a profile; what the bin doesn't take is asked about). The last one can't be deleted: a game always has one.
    pub fn delete_profile(&self, name: &str) -> Result<()> {
        let name = self.existing_profile(name)?;
        if self.profile_names()?.len() <= 1 {
            return Err(Error::refused("profile", name, "it is the only one, and a game always has a profile"));
        }
        files::recycle(&self.profile_dir(&name))?;
        log::info!("profile deleted (to the Recycle Bin): {name}");
        Ok(())
    }

    /// A profile's load order as saved (not brought in step with the mod folders).
    pub fn saved_load_order(&self, profile: &FolderName) -> Result<LoadOrder> {
        LoadOrder::load(&self.existing_dir(profile)?)
    }

    /// A profile's load order, brought in step with the mod folders (see [`LoadOrder::sync`]); saved when that
    /// changed it. Where it can't be saved (a full drive), it is still the list: the next look comes to the same.
    pub fn load_order(&self, profile: &FolderName) -> Result<(LoadOrder, SyncReport)> {
        let dir = self.existing_dir(profile)?;
        let mut order = LoadOrder::load(&dir)?;
        let report = order.sync(&self.mod_names()?);
        if !report.added.is_empty() {
            log::info!("profile {profile}: {} new mod(s) added at the bottom, off", report.added.len());
            report.added.iter().for_each(|name| self.take_meta_ini(name));
        }
        if !report.duplicates.is_empty() {
            log::warn!("profile {profile}: listed twice, later entries dropped: {}", report.duplicates.join(", "));
        }
        if !report.missing.is_empty() {
            log::warn!("profile {profile}: mod folder(s) missing: {}", report.missing.join(", "));
        }
        if report.changed() {
            if let Err(e) = order.save(&dir) {
                log::warn!("profile {profile}: in step with the mod folders, but not saved: {e}");
            }
        }
        Ok((order, report))
    }

    /// A mod folder that came from Mod Organizer 2 brings its Nexus Mods page along: into a `Mod.toml`, as it has none.
    fn take_meta_ini(&self, name: &str) {
        let dir = self.mods_dir().join(name);
        if dir.join(mod_info::FILE).exists() {
            return;
        }
        let Some(info) = meta_ini::read(&dir) else { return };
        match info.write(&dir.join(mod_info::FILE)) {
            Ok(()) => log::info!("{name}: its Nexus Mods page is {} (meta.ini)", info.nexus_id.unwrap_or_default()),
            Err(e) => log::warn!("{name}: {e}"),
        }
    }

    /// Says which page of Nexus Mods a mod is from, and which of its files it is (`file`: that and its version; none:
    /// not known). What was known of another page goes.
    pub fn set_nexus_page(&self, name: &str, page: u64, file: Option<(u64, Option<String>)>) -> Result<()> {
        self.edit_mod_info(name, |info| {
            if info.nexus_id != Some(page) {
                info.requirement.clear();
                info.ignored_requirements.clear();
                info.update_answers = mod_info::UpdateAnswers::default();
                info.nexus_file_id = None;
            }
            info.nexus_id = Some(page);
            if let Some((file, version)) = file {
                info.nexus_file_id = Some(file);
                info.version = version.or_else(|| info.version.take());
            }
        })
    }

    /// Saves a profile's load order.
    pub fn save_load_order(&self, profile: &FolderName, order: &LoadOrder) -> Result<()> {
        order.save(&self.existing_dir(profile)?)
    }

    /// Sets which parts of the mod `name` (`Mod.toml`'s) are used: in `profile`, or in every profile (installing). The
    /// choice is checked against the mod's parts first (required modules stay on).
    pub fn choose_parts(&self, name: &FolderName, profile: Option<&FolderName>, choice: Choice) -> Result<()> {
        let parts =
            self.mod_info(name).parts().ok_or_else(|| Error::refused("Mod", name.as_str(), "it has no parts"))?;
        let choice = parts.check(choice)?;
        let profiles = match profile {
            Some(p) => vec![p.clone()],
            None => self.profile_names()?,
        };
        // (all of them read and changed before the first is written)
        let mut orders = Vec::new();
        for p in &profiles {
            let (mut order, _) = self.load_order(p)?;
            order.set_choice(name.as_str(), choice.clone())?;
            orders.push((p, order));
        }
        orders.iter().try_for_each(|(p, order)| self.save_load_order(p, order))?;
        if profile.is_none() {
            // (an install's choice is no change to the list)
            for p in &profiles {
                self.change_saved(p, |order| {
                    let listed = order.entries.iter().any(|e| e.separator().is_none() && same_name(e.name(), name));
                    if listed {
                        order.set_choice(name.as_str(), choice.clone())
                    } else {
                        Ok(())
                    }
                })?;
            }
        }
        Ok(())
    }

    /// A profile's folder, which must be there (a profile deleted outside Stroma isn't made again by saving).
    fn existing_dir(&self, profile: &FolderName) -> Result<PathBuf> {
        let dir = self.profile_dir(profile);
        if dir.is_dir() {
            Ok(dir)
        } else {
            Err(Error::not_found("profile", profile.as_str()))
        }
    }
}

/// The folders in `dir` whose names are valid folder names (any other is logged and left out: Stroma can't build
/// paths to it safely). `what` names them in the log.
fn folder_names(dir: &Path, what: &str) -> Result<Vec<FolderName>> {
    Ok(files::subfolders(dir)?
        .into_iter()
        .filter_map(|name| match FolderName::new(&name) {
            Ok(n) => Some(n),
            Err(e) => {
                log::warn!("{what} folder left out: {e}");
                None
            }
        })
        .collect())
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

    fn profile(name: &str) -> FolderName {
        FolderName::new(name).unwrap()
    }

    fn profile_list(game: &GameSetup) -> Vec<String> {
        game.profile_names().unwrap().into_iter().map(String::from).collect()
    }

    #[test]
    fn a_list_that_cannot_be_saved_is_shown_all_the_same() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_tmp, game) = setup();
        game.new_mod("One").unwrap();
        let default = profile("Default");
        game.load_order(&default).unwrap();
        game.new_mod("Two").unwrap();
        // (a full drive refuses the new file; here nobody may replace the one that is there)
        let file = game.profile_dir(&default).join(load_order::FILE);
        let held = std::fs::File::options().read(true).share_mode(1).open(&file).unwrap();
        assert!(game.save_load_order(&default, &LoadOrder::default()).is_err());
        let names = |order: &LoadOrder| order.entries.iter().map(|e| e.name().to_owned()).collect::<Vec<_>>();
        for _ in 0..2 {
            let (order, report) = game.load_order(&default).unwrap();
            assert_eq!((names(&order), report.added.len()), (vec!["One".to_owned(), "Two".to_owned()], 1));
        }
        drop(held);
        game.load_order(&default).unwrap();
        assert_eq!(names(&game.saved_load_order(&default).unwrap()), ["One", "Two"]);
    }

    #[test]
    fn a_new_setup_has_its_folders_and_a_default_profile() {
        let (_tmp, game) = setup();
        for sub in ["Mods", "Profiles", "Downloads", "Game Output", "Generated"] {
            assert!(game.dir.join(sub).is_dir(), "{sub}");
        }
        assert!(game.generated_dir().join("README.txt").is_file());
        assert_eq!(profile_list(&game), [FIRST_PROFILE]);
        game.create_folders().unwrap(); // (again: nothing changes)
        assert_eq!(profile_list(&game), [FIRST_PROFILE]);
    }

    #[test]
    fn found_files_become_a_mod_and_their_folder_goes_when_empty() {
        let (_tmp, game) = setup();
        assert_eq!(game.found_folders(), Vec::<String>::new());
        assert!(game.mod_from_found(None).is_err());
        let older = game.found_dir().join("2026-12-20").join("bin").join("x64");
        fs::create_dir_all(&older).unwrap();
        fs::write(older.join("d3d11.dll"), "x").unwrap();
        fs::create_dir_all(game.mods_dir().join("Found in Game Folder 2026-12-20")).unwrap(); // (the name is taken)
        let made = game.mod_from_found(Some("2026-12-20")).unwrap();
        assert_eq!(made.as_str(), "Found in Game Folder 2026-12-20 (2)");
        assert!(game.mods_dir().join(&made).join(r"bin\x64\d3d11.dll").is_file());
        assert!(!game.found_dir().exists());
        assert!(game.mod_from_found(Some(r"..\Mods")).is_err()); // (a folder name only)
    }

    #[test]
    fn unused_mods_are_those_no_profile_has_on_tools_aside() {
        let (_tmp, game) = setup();
        for m in ["A", "B", "C", "Save Editor"] {
            fs::create_dir_all(game.mods_dir().join(m)).unwrap();
        }
        game.edit_mod_info("Save Editor", |info| info.tool = Some(mod_info::ToolFiles::Own)).unwrap();
        let first = profile(FIRST_PROFILE);
        let (mut order, _) = game.load_order(&first).unwrap();
        order.set_enabled("A", true).unwrap();
        game.save_load_order(&first, &order).unwrap();
        let other = game.create_profile("Other").unwrap();
        let (mut order, _) = game.load_order(&other).unwrap();
        order.set_enabled("A", false).unwrap();
        order.set_enabled("B", true).unwrap();
        game.save_load_order(&other, &order).unwrap();
        assert_eq!(game.unused_mods().unwrap(), [profile("C")]);
    }

    #[test]
    fn mods_join_the_load_order_and_edits_are_kept() {
        let (_tmp, game) = setup();
        for m in ["Outfit Manager", "Barber Unlocked"] {
            fs::create_dir_all(game.mods_dir().join(m)).unwrap();
        }
        let first = profile(FIRST_PROFILE);
        let (mut order, report) = game.load_order(&first).unwrap();
        assert_eq!(report.added, ["Barber Unlocked", "Outfit Manager"]);
        assert_eq!(game.saved_load_order(&first).unwrap(), order, "the added mods are saved");
        order.set_enabled("Outfit Manager", true).unwrap();
        game.save_load_order(&first, &order).unwrap();

        let (again, report) = game.load_order(&first).unwrap();
        assert!(!report.changed() && report.missing.is_empty());
        assert_eq!(again.entries[1], Entry::Mod { name: profile("Outfit Manager"), enabled: true, choice: None });
    }

    #[test]
    fn a_mods_nexus_page_can_be_said_and_comes_with_a_folder_from_mod_organizer() {
        let (_tmp, game) = setup();
        let dir = game.mods_dir().join("Outfits");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("meta.ini"), "[General]\nmodid=107\nversion=1.2\n").unwrap();
        game.load_order(&profile(FIRST_PROFILE)).unwrap();
        let info = || game.mod_info(&profile("Outfits"));
        assert_eq!((info().nexus_id, info().version.as_deref()), (Some(107), Some("1.2")));

        game.edit_mod_info("Outfits", |i| i.ignored_requirements = vec![3]).unwrap();
        game.set_nexus_page("Outfits", 107, Some((9, None))).unwrap();
        assert_eq!((info().nexus_file_id, info().version.as_deref()), (Some(9), Some("1.2")));
        assert_eq!(info().ignored_requirements, [3]);
        game.set_nexus_page("Outfits", 8, None).unwrap();
        assert_eq!((info().nexus_id, info().nexus_file_id), (Some(8), None));
        assert!(info().ignored_requirements.is_empty(), "they were the other page's");
    }

    #[test]
    fn renaming_or_deleting_a_mod_reaches_every_profile() {
        let (_tmp, game) = setup();
        for m in ["Outfit Manager", "Barber Unlocked"] {
            fs::create_dir_all(game.mods_dir().join(m)).unwrap();
        }
        game.create_profile("Testing").unwrap();
        let (first, testing) = (profile(FIRST_PROFILE), profile("Testing"));
        let (mut order, _) = game.load_order(&first).unwrap();
        order.set_enabled("Outfit Manager", true).unwrap();
        game.save_load_order(&first, &order).unwrap();
        game.load_order(&testing).unwrap();

        assert!(matches!(game.rename_mod("Outfit Manager", "barber unlocked"), Err(Error::Exists { .. })));
        assert_eq!(game.rename_mod("outfit manager", "Outfits").unwrap().as_str(), "Outfits");
        let (order, report) = game.load_order(&first).unwrap();
        assert!(!report.changed() && report.missing.is_empty(), "nothing added or missing: {report:?}");
        assert_eq!(order.entries[1], Entry::Mod { name: profile("Outfits"), enabled: true, choice: None });
        assert_eq!(game.saved_load_order(&testing).unwrap().entries[1].name(), "Outfits");

        game.delete_mods(&["BARBER UNLOCKED".into(), "Nope".into()]).unwrap();
        assert!(!game.mods_dir().join("Barber Unlocked").exists());
        for p in [&first, &testing] {
            let names: Vec<_> = game.saved_load_order(p).unwrap().entries.iter().map(|e| e.name().to_owned()).collect();
            assert_eq!(names, ["Outfits"]);
        }
        assert!(matches!(game.delete_mods(&["Nope".into()]), Err(Error::NotFound { .. })));

        fs::remove_dir_all(game.mods_dir().join("Outfits")).unwrap();
        assert_eq!(game.load_order(&first).unwrap().1.missing, ["Outfits"], "deleted in Windows: it keeps its place");
        game.delete_mods(&["outfits".into()]).unwrap();
        assert!([&first, &testing].iter().all(|p| game.saved_load_order(p).unwrap().entries.is_empty()));
    }

    #[test]
    fn a_profile_that_cant_be_read_stops_a_rename_or_a_deletion_before_anything_changed() {
        let (_tmp, game) = setup();
        fs::create_dir_all(game.mods_dir().join("Outfits")).unwrap();
        game.create_profile("Testing").unwrap();
        let first = profile(FIRST_PROFILE);
        let (order, _) = game.load_order(&first).unwrap();
        fs::write(game.profile_dir(&profile("Testing")).join("Load order.toml"), "not = [toml").unwrap();
        assert!(game.rename_mod("Outfits", "New").is_err());
        assert!(game.delete_mods(&["Outfits".into()]).is_err());
        assert!(game.mods_dir().join("Outfits").is_dir());
        assert_eq!(game.saved_load_order(&first).unwrap(), order);
    }

    #[test]
    fn profiles() {
        let (_tmp, game) = setup();
        assert!(matches!(game.delete_profile(FIRST_PROFILE), Err(Error::Refused { .. })));
        game.create_profile("Testing").unwrap();
        assert!(matches!(game.create_profile("testing "), Err(Error::Exists { .. })));
        let kept = ["Saves (off)\\Slot\\a.sav", "Settings\\a.ini", "notes.txt"];
        crate::testing::touch(&game.profile_dir(&profile("Testing")), &kept);
        game.copy_profile("testing", "Vanilla").unwrap();
        let copied = kept.map(|f| game.profile_dir(&profile("Vanilla")).join(f).exists());
        assert_eq!(copied, [false, true, true], "saves kept aside stay with their profile");
        assert!(matches!(game.copy_profile("Testing", "default"), Err(Error::Exists { .. })));
        assert!(matches!(game.rename_profile("Vanilla", "DEFAULT"), Err(Error::Exists { .. })));
        assert_eq!(game.rename_profile("Vanilla", "Clean").unwrap().as_str(), "Clean");
        assert_eq!(game.rename_profile("clean", "clean").unwrap().as_str(), "clean", "case only");
        game.delete_profile("TESTING").unwrap();
        assert_eq!(profile_list(&game), ["clean", FIRST_PROFILE]);
        assert!(matches!(game.existing_profile("Nope"), Err(Error::NotFound { .. })));
        assert!(matches!(game.load_order(&profile("Nope")), Err(Error::NotFound { .. })));
    }

    #[test]
    fn names_from_outside_never_leave_the_profiles_folder() {
        let (tmp, game) = setup();
        fs::create_dir_all(tmp.path().join("Victim")).unwrap();
        for bad in [r"..\..\Victim", "../x", r"C:\Windows", "..", "a/b", "con"] {
            assert!(matches!(game.create_profile(bad), Err(Error::InvalidName { .. })), "{bad}");
            assert!(matches!(game.delete_profile(bad), Err(Error::InvalidName { .. })), "{bad}");
            assert!(game.rename_profile(FIRST_PROFILE, bad).is_err(), "{bad}");
        }
        assert!(tmp.path().join("Victim").is_dir());
        assert_eq!(profile_list(&game), [FIRST_PROFILE]);
    }
}
