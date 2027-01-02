//! The lock on a profile's mod list (#147): a list somebody made (a collection's) stays as they made it until the user says
//! otherwise. `Lock.toml` in the profile's folder says whether it is locked, and what the user has changed in it since.
//!
//! The mods' files belong to the game, not to a profile, so a change to a mod another profile's locked list uses is a change
//! to that list: it is refused too, until the user agreed to it ([`GameSetup::allow_changes`]). A new version goes beside the
//! old one instead ([`GameSetup::use_instead`]).

use serde::{Deserialize, Serialize};

use super::load_order::{Entry, LoadOrder};
use super::GameSetup;
use crate::error::{Error, Result};
use crate::files::{same_name, Document, FolderName};

/// The file's name in a profile's folder. A profile copied from a locked one doesn't get it: the copy is the user's own.
pub const FILE: &str = "Lock.toml";

/// `Lock.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct Lock {
    /// The list isn't changed.
    pub locked: bool,
    /// The user has unlocked it once: it may not be as it was made any more.
    pub edited: bool,
    /// Its mods whose files the user changed, or deleted, though it is locked.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changed_mods: Vec<String>,
}

impl Document for Lock {
    const HEADER: &'static str = "Whether this profile's mod list is locked, so that it stays as it was made. Stroma asks before it changes a locked
list. Edit it while Stroma is closed.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("locked", "true: the list isn't changed, but by the next revision of its collection."),
        ("edited", "true: the list was unlocked once, so it may not be as it was made."),
        ("changed-mods", "Mods of the list whose files you changed or deleted all the same."),
    ];
}

impl Lock {
    fn has_changed(&self, name: &str) -> bool {
        self.changed_mods.iter().any(|known| same_name(known, name))
    }

    /// Whether the list may not be as it was made any more.
    pub fn is_edited(&self) -> bool {
        self.edited || !self.changed_mods.is_empty()
    }
}

/// A locked list, and those of the mods asked about that it has on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Locked {
    pub profile: String,
    pub mods: Vec<String>,
}

/// Whether `order` has the mod `name` on.
fn uses(order: &LoadOrder, name: &str) -> bool {
    let is_on = |e: &Entry| matches!(e, Entry::Mod { name: of, enabled: true, .. } if same_name(of, name));
    order.entries.iter().any(is_on)
}

impl GameSetup {
    fn lock_file(&self, profile: &FolderName) -> std::path::PathBuf {
        self.profile_dir(profile).join(FILE)
    }

    /// The lock on a profile's list, to show it. One that can't be read counts as none here; changing the list is refused
    /// then, with why.
    pub fn lock_of(&self, profile: &FolderName) -> Lock {
        Lock::read_or_default(&self.lock_file(profile))
    }

    fn edit_lock(&self, profile: &FolderName, edit: impl FnOnce(&mut Lock)) -> Result<()> {
        let file = self.lock_file(profile);
        let mut lock = Lock::read_to_change(&file)?;
        let before = lock.clone();
        edit(&mut lock);
        if lock == before {
            return Ok(());
        }
        lock.write(&file)
    }

    /// Locks a profile's list as it is now, or unlocks it: from then on it counts as edited. What the user agreed to change
    /// under an earlier lock is asked about again under a new one.
    ///
    /// # Errors
    ///
    /// When `Lock.toml` can't be read or written.
    pub fn set_locked(&self, profile: &FolderName, locked: bool) -> Result<()> {
        self.edit_lock(profile, |lock| {
            lock.edited |= lock.locked && !locked;
            if locked && !lock.locked {
                lock.edited |= !lock.changed_mods.is_empty();
                lock.changed_mods.clear();
            }
            lock.locked = locked;
        })
    }

    /// Whether a profile's list may be changed.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`]: it is locked. Another: its `Lock.toml` can't be read, so nobody knows.
    pub fn may_change_list(&self, profile: &FolderName) -> Result<()> {
        if Lock::read_to_change(&self.lock_file(profile))?.locked {
            return Err(Error::refused("Profile", profile.as_str(), "its mod list is locked"));
        }
        Ok(())
    }

    /// Every profile with whether its list is locked, and the list.
    fn lists(&self) -> Result<Vec<(FolderName, Lock, LoadOrder)>> {
        let read = |profile: FolderName| {
            let lock = Lock::read_to_change(&self.lock_file(&profile))?;
            // (a list that can't be read keeps nobody from changing a mod, unless it is a locked one)
            let order = match self.saved_load_order(&profile) {
                Err(e) if !lock.locked => {
                    log::warn!("{e}");
                    LoadOrder::default()
                }
                read => read?,
            };
            Ok((profile, lock, order))
        };
        self.profile_names()?.into_iter().map(read).collect()
    }

    /// The locked lists that have the mod `name` on: a new version of it goes beside it, whatever else the user has agreed to.
    ///
    /// # Errors
    ///
    /// When a profile can't be read: it could be a locked one that has it.
    pub fn locked_lists_using(&self, name: &str) -> Result<Vec<Locked>> {
        self.locked_lists(&[name], |_, _| true)
    }

    /// The locked lists that have any of `mods` on, each with those; not with the mods the user has agreed to change in it.
    ///
    /// # Errors
    ///
    /// When a profile can't be read: it could be a locked one that has them.
    pub fn locked_lists_with<S: AsRef<str>>(&self, mods: &[S]) -> Result<Vec<Locked>> {
        self.locked_lists(mods, |lock, name| !lock.has_changed(name))
    }

    fn locked_lists<S: AsRef<str>>(&self, mods: &[S], counts: impl Fn(&Lock, &str) -> bool) -> Result<Vec<Locked>> {
        let lists = self.lists()?.into_iter().filter(|(_, lock, _)| lock.locked);
        let with = lists.map(|(profile, lock, order)| {
            let theirs = mods.iter().map(AsRef::as_ref).filter(|name| counts(&lock, name) && uses(&order, name));
            Locked { profile: profile.into(), mods: theirs.map(ToOwned::to_owned).collect() }
        });
        Ok(with.filter(|of| !of.mods.is_empty()).collect())
    }

    /// Whether the files of `mods` may be changed.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`]: a locked list uses one of them, and the user hasn't agreed ([`GameSetup::allow_changes`]).
    pub fn may_change_mods<S: AsRef<str>>(&self, mods: &[S]) -> Result<()> {
        match self.locked_lists_with(mods)?.first() {
            None => Ok(()),
            Some(Locked { profile, mods }) => {
                let reason = format!("the locked mod list of profile \"{profile}\" uses it");
                Err(Error::refused("Mod", mods[0].as_str(), reason))
            }
        }
    }

    /// The user agreed to changes to the files of `mods`: every locked list that uses them says so from now on.
    pub fn allow_changes(&self, mods: &[String]) -> Result<()> {
        for Locked { profile, mods } in self.locked_lists_with(mods)? {
            log::info!("profile {profile}: mods of its locked list are changed: {}", mods.join(", "));
            self.edit_lock(&FolderName::new(&profile)?, |lock| lock.changed_mods.extend(mods))?;
        }
        Ok(())
    }

    /// The mods that only locked lists have on: those get their updates with the list's next revision alone.
    pub fn only_in_locked_lists(&self) -> Result<Vec<FolderName>> {
        let (locked, own): (Vec<_>, Vec<_>) = self.lists()?.into_iter().partition(|(_, lock, _)| lock.locked);
        if locked.is_empty() {
            return Ok(Vec::new());
        }
        let is_on =
            |lists: &[(FolderName, Lock, LoadOrder)], name: &str| lists.iter().any(|(.., order)| uses(order, name));
        Ok(self.mod_names()?.into_iter().filter(|name| is_on(&locked, name) && !is_on(&own, name)).collect())
    }

    /// Every list that isn't locked uses the mod `new` from now on where it used `old`: in its place, on or off as it was,
    /// with its rules. `old` stays installed for the locked ones, off in the others.
    ///
    /// # Errors
    ///
    /// When a list can't be read, before the first is written; or when one can't be written.
    pub fn use_instead(&self, old: &FolderName, new: &FolderName) -> Result<()> {
        let mut lists = Vec::new();
        for profile in self.profile_names()? {
            if !Lock::read_to_change(&self.lock_file(&profile))?.locked {
                // (one that can't be read goes on naming the old mod, which stays: no reason to refuse the new one, which is
                // in `Mods\\` by now)
                match self.load_order(&profile) {
                    Ok((order, _)) => lists.push((profile, order)),
                    Err(e) => log::warn!("{profile} keeps {old}, not {new}: {e}"),
                }
            }
        }
        for (profile, mut order) in lists {
            order.use_instead(old, new);
            self.save_load_order(&profile, &order)?;
            self.change_saved(&profile, |saved| {
                saved.use_instead(old, new);
                Ok(())
            })?;
        }
        Ok(())
    }

    /// The mod `old` is called `new` now.
    pub(super) fn rename_in_lock(&self, profile: &FolderName, old: &str, new: &FolderName) -> Result<()> {
        if !self.lock_file(profile).exists() {
            return Ok(());
        }
        self.edit_lock(profile, |lock| {
            for name in lock.changed_mods.iter_mut().filter(|name| same_name(name, old)) {
                *name = new.to_string();
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(of: &str) -> FolderName {
        FolderName::new(of).unwrap()
    }

    /// A game with the mods A, B and C, and the profiles `Theirs` (locked, with A and B on) and `Mine` (A on).
    fn game() -> (tempfile::TempDir, GameSetup) {
        let dir = tempfile::tempdir().unwrap();
        let game = GameSetup::at(dir.path().join("Game"));
        game.create_folders().unwrap();
        for m in ["A", "B", "C"] {
            std::fs::create_dir_all(game.mods_dir().join(m)).unwrap();
        }
        for (profile, on) in [("Theirs", vec!["A", "B"]), ("Mine", vec!["A"])] {
            let profile = game.create_profile(profile).unwrap();
            let (mut order, _) = game.load_order(&profile).unwrap();
            for m in on {
                order.set_enabled(m, true).unwrap();
            }
            game.save_load_order(&profile, &order).unwrap();
        }
        game.set_locked(&name("Theirs"), true).unwrap();
        (dir, game)
    }

    fn on(game: &GameSetup, profile: &str) -> Vec<String> {
        let (order, _) = game.load_order(&name(profile)).unwrap();
        let on = |e: &Entry| matches!(e, Entry::Mod { enabled: true, .. }).then(|| e.name().to_owned());
        order.entries.iter().filter_map(on).collect()
    }

    #[test]
    fn unlocking_marks_the_list_for_good() {
        let (_dir, game) = game();
        let theirs = name("Theirs");
        assert!(game.may_change_list(&theirs).is_err());
        assert!(game.may_change_list(&name("Mine")).is_ok());
        assert!(!game.lock_of(&theirs).is_edited());
        game.set_locked(&theirs, false).unwrap();
        assert!(game.may_change_list(&theirs).is_ok());
        game.set_locked(&theirs, true).unwrap();
        assert!(game.may_change_list(&theirs).is_err());
        assert!(game.lock_of(&theirs).is_edited());
    }

    #[test]
    fn a_new_lock_asks_again_about_mods_changed_under_the_last() {
        let (_dir, game) = game();
        game.allow_changes(&["A".to_owned()]).unwrap();
        assert!(game.may_change_mods(&["A"]).is_ok());
        // (locking a locked list changes nothing)
        game.set_locked(&name("Theirs"), true).unwrap();
        assert!(game.may_change_mods(&["A"]).is_ok());
        game.set_locked(&name("Theirs"), false).unwrap();
        game.set_locked(&name("Theirs"), true).unwrap();
        assert!(game.may_change_mods(&["A"]).is_err());
        assert!(game.lock_of(&name("Theirs")).is_edited());
    }

    #[test]
    fn a_lock_that_cant_be_read_keeps_the_list_as_it_is() {
        let (_dir, game) = game();
        std::fs::write(game.profile_dir(&name("Theirs")).join(FILE), "locked = maybe").unwrap();
        assert!(game.may_change_list(&name("Theirs")).is_err());
        assert!(game.may_change_mods(&["C"]).is_err());
    }

    #[test]
    fn a_mod_of_a_locked_list_is_changed_only_once_agreed() {
        let (_dir, game) = game();
        assert!(game.may_change_mods(&["C"]).is_ok());
        let asked = game.locked_lists_with(&["a", "C"]).unwrap();
        assert_eq!(asked, [Locked { profile: "Theirs".into(), mods: vec!["a".into()] }]);
        assert!(game.may_change_mods(&["A"]).is_err());
        game.allow_changes(&["A".into(), "C".into()]).unwrap();
        assert!(game.may_change_mods(&["A"]).is_ok());
        assert_eq!(game.locked_lists_using("A").unwrap().len(), 1);
        assert!(game.may_change_mods(&["B"]).is_err());
        let lock = game.lock_of(&name("Theirs"));
        assert!(lock.locked && lock.is_edited());
        assert_eq!(lock.changed_mods, ["A"]);

        game.rename_mod("A", "A new").unwrap();
        assert!(game.may_change_mods(&["A new"]).is_ok());
    }

    #[test]
    fn a_copy_of_a_locked_list_is_the_users_own() {
        let (_dir, game) = game();
        let copy = game.copy_profile("Theirs", "Copy").unwrap();
        assert!(game.may_change_list(&copy).is_ok());
        assert_eq!(on(&game, "Copy"), ["A", "B"]);
    }

    #[test]
    fn a_new_version_beside_the_old_one_takes_its_place_in_the_other_lists() {
        let (_dir, game) = game();
        assert_eq!(game.only_in_locked_lists().unwrap(), [name("B")]);
        std::fs::create_dir_all(game.mods_dir().join("A (2)")).unwrap();
        game.use_instead(&name("A"), &name("A (2)")).unwrap();
        assert_eq!(on(&game, "Theirs"), ["A", "B"]);
        assert_eq!(on(&game, "Mine"), ["A (2)"]);
        let (order, _) = game.load_order(&name("Mine")).unwrap();
        let names: Vec<&str> = order.entries.iter().map(Entry::name).collect();
        assert_eq!(names, ["A", "A (2)", "B", "C"]);
        assert_eq!(game.only_in_locked_lists().unwrap(), [name("A"), name("B")]);
    }

    #[test]
    fn a_list_that_cant_be_read_keeps_no_new_version_out_of_the_others() {
        let (_dir, game) = game();
        let broken = game.copy_profile("Mine", "Broken").unwrap();
        let file = game.profile_dir(&broken).join("Load order.toml");
        assert!(file.is_file());
        std::fs::write(&file, "entries = [oops").unwrap();
        std::fs::create_dir_all(game.mods_dir().join("A (2)")).unwrap();
        game.use_instead(&name("A"), &name("A (2)")).unwrap();
        assert_eq!(on(&game, "Mine"), ["A (2)"]);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "entries = [oops");
    }
}
