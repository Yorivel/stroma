//! A profile's mod list as it was last saved, while it has changes that aren't (a dot on its tab, as VS Code's files).
//!
//! `Load order.toml` is always the list as the user has it, so a crash loses nothing and everything that installs, renames
//! or deletes mods works on one file. The first change puts the list as it was beside it, in `Load order (saved).toml`:
//! saving deletes that copy, and not saving goes back to it. What starts without the user having saved (the game, from
//! Steam) plays the saved one.
//!
//! Mods installed, renamed or deleted meanwhile are no changes to the list: they are in the saved one too.

use serde::{Deserialize, Serialize};

use super::load_order::LoadOrder;
use super::undo::turned;
use super::GameSetup;
use crate::error::{io, Result};
use crate::files::{missing_ok, Document, FolderName};

/// The file's name inside a profile's folder.
pub const FILE: &str = "Load order (saved).toml";

/// The saved list, as its file has it.
#[derive(Serialize, Deserialize)]
#[serde(transparent)]
struct Saved(LoadOrder);

impl Document for Saved {
    const HEADER: &'static str = "This profile's mod list as it was last saved. Load order.toml, beside it, has changes that aren't yet: this file goes
when they are saved in Stroma (Ctrl+S), or takes that one's place when they are given up. Leave it to Stroma.";
}

impl GameSetup {
    fn saved_file(&self, profile: &FolderName) -> std::path::PathBuf {
        self.profile_dir(profile).join(FILE)
    }

    /// The saved list as its file has it; none: there are no changes. One that can't be read is none too (the list the
    /// user sees is whole), and is replaced at the next change.
    fn saved_copy(&self, profile: &FolderName) -> Option<LoadOrder> {
        Saved::read(&self.saved_file(profile))
            .unwrap_or_else(|e| {
                log::warn!("{e}: the changes to profile {profile}'s mod list can't be given up");
                None
            })
            .map(|saved| saved.0)
    }

    /// Before a change to the profile's list `now`: it is kept as the saved one, unless one is.
    pub fn before_change(&self, profile: &FolderName, now: &LoadOrder) -> Result<()> {
        match self.saved_copy(profile) {
            Some(_) => Ok(()),
            None => Saved(now.clone()).write(&self.saved_file(profile)),
        }
    }

    /// The saved list, with the mods there are `now`; none: `now` is saved.
    pub fn saved_beside(&self, profile: &FolderName, now: &LoadOrder) -> Option<LoadOrder> {
        self.saved_copy(profile).map(|saved| turned(now, now, &saved)).filter(|saved| saved != now)
    }

    /// Whether the profile's list `now` has changes that aren't saved. Its copy of the saved one follows the mods, and goes
    /// once the list is as it was.
    pub fn has_changes(&self, profile: &FolderName, now: &LoadOrder) -> Result<bool> {
        let Some(copy) = self.saved_copy(profile) else { return Ok(false) };
        let saved = turned(now, now, &copy);
        if saved == *now {
            self.save_changes(profile)?;
            return Ok(false);
        }
        if saved != copy {
            Saved(saved).write(&self.saved_file(profile))?;
        }
        Ok(true)
    }

    /// Saves the changes to the profile's list.
    pub fn save_changes(&self, profile: &FolderName) -> Result<()> {
        let file = self.saved_file(profile);
        missing_ok(std::fs::remove_file(&file)).map(drop).map_err(io("delete", &file))
    }

    /// Makes a change to the saved list too, where there is one: a mod's new name, the parts an install chose.
    pub fn change_saved(&self, profile: &FolderName, change: impl FnOnce(&mut LoadOrder) -> Result<()>) -> Result<()> {
        let Some(mut saved) = self.saved_copy(profile) else { return Ok(()) };
        change(&mut saved)?;
        Saved(saved).write(&self.saved_file(profile))
    }
}

#[cfg(test)]
mod tests {
    use super::super::load_order::{Entry, EntryRef};
    use super::*;

    fn game() -> (tempfile::TempDir, GameSetup, FolderName) {
        let dir = tempfile::tempdir().unwrap();
        let game = GameSetup::at(dir.path().join("Game"));
        game.create_folders().unwrap();
        for m in ["A", "B", "C"] {
            std::fs::create_dir_all(game.mods_dir().join(m)).unwrap();
        }
        let profile = game.profile_names().unwrap().remove(0);
        game.load_order(&profile).unwrap();
        (dir, game, profile)
    }

    fn change(game: &GameSetup, profile: &FolderName, change: impl FnOnce(&mut LoadOrder)) {
        let (mut order, _) = game.load_order(profile).unwrap();
        game.before_change(profile, &order).unwrap();
        change(&mut order);
        game.save_load_order(profile, &order).unwrap();
    }

    fn unsaved(game: &GameSetup, profile: &FolderName) -> bool {
        let (now, _) = game.load_order(profile).unwrap();
        game.has_changes(profile, &now).unwrap()
    }

    /// "A* B": A is on.
    fn shown(order: &LoadOrder) -> String {
        let show = |e: &Entry| match e {
            Entry::Separator { label } => format!("{label}:"),
            Entry::Mod { name, enabled, .. } => format!("{name}{}", if *enabled { "*" } else { "" }),
        };
        order.entries.iter().map(show).collect::<Vec<_>>().join(" ")
    }

    fn saved(game: &GameSetup, profile: &FolderName) -> Option<String> {
        let (now, _) = game.load_order(profile).unwrap();
        game.saved_beside(profile, &now).map(|order| shown(&order))
    }

    fn last(o: &mut LoadOrder, name: &str) {
        o.move_entries(&[EntryRef { name: name.into(), separator: false }], None).unwrap();
    }

    #[test]
    fn changes_are_unsaved_until_saved_or_taken_back() {
        let (_dir, game, p) = game();
        assert!(!unsaved(&game, &p));
        change(&game, &p, |o| o.set_enabled("A", true).unwrap());
        change(&game, &p, |o| last(o, "A"));
        assert!(unsaved(&game, &p));
        assert_eq!(saved(&game, &p).unwrap(), "A B C", "as before the first of them");

        change(&game, &p, |o| {
            o.set_enabled("A", false).unwrap();
            last(o, "B");
            last(o, "C");
        });
        assert!(!unsaved(&game, &p), "by hand back to what it was");
        assert!(!game.profile_dir(&p).join(FILE).exists());

        change(&game, &p, |o| o.set_enabled("B", true).unwrap());
        game.save_changes(&p).unwrap();
        assert!(!unsaved(&game, &p) && saved(&game, &p).is_none());
        change(&game, &p, |o| o.set_enabled("C", true).unwrap());
        assert_eq!(saved(&game, &p).unwrap(), "A B* C");
    }

    #[test]
    fn mods_that_come_go_or_get_another_name_are_no_changes() {
        let (_dir, game, p) = game();
        change(&game, &p, |o| last(o, "A"));
        std::fs::create_dir_all(game.mods_dir().join("New")).unwrap();
        let (mut now, _) = game.load_order(&p).unwrap();
        now.set_enabled("New", true).unwrap();
        game.save_load_order(&p, &now).unwrap();
        game.rename_mod("B", "Bee").unwrap();
        assert!(unsaved(&game, &p));
        assert_eq!(saved(&game, &p).unwrap(), "A New* Bee C");
        std::fs::remove_dir_all(game.mods_dir().join("C")).unwrap();
        assert!(unsaved(&game, &p));

        // (a change to a mod that came meanwhile is one)
        change(&game, &p, |o| o.set_enabled("New", false).unwrap());
        change(&game, &p, |o| {
            last(o, "Bee");
            last(o, "New");
        });
        assert!(saved(&game, &p).unwrap().contains("New*"));
    }

    /// The game's plugin files (Skyrim's) are part of the list.
    #[test]
    fn the_order_of_plugins_is_saved_with_the_list() {
        use super::super::load_order::PluginEntry;
        let plugins =
            |names: &[&str]| names.iter().map(|n| PluginEntry { name: (*n).into(), enabled: true }).collect::<Vec<_>>();
        let (_dir, game, p) = game();
        change(&game, &p, |o| o.plugins = plugins(&["a.esp", "b.esp"]));
        assert!(unsaved(&game, &p));
        game.save_changes(&p).unwrap();
        change(&game, &p, |o| o.plugins = plugins(&["b.esp", "a.esp"]));
        std::fs::create_dir_all(game.mods_dir().join("New")).unwrap();
        assert!(unsaved(&game, &p));
        let (now, _) = game.load_order(&p).unwrap();
        assert_eq!(game.saved_beside(&p, &now).unwrap().plugins, plugins(&["a.esp", "b.esp"]));
        change(&game, &p, |o| o.plugins = plugins(&["a.esp", "b.esp"]));
        assert!(!unsaved(&game, &p), "back as it was, a mod installed meanwhile or not");
    }

    #[test]
    fn a_copy_of_a_profile_is_saved_and_a_broken_one_harmless() {
        let (_dir, game, p) = game();
        change(&game, &p, |o| o.set_enabled("A", true).unwrap());
        let copy = game.copy_profile(&p, "Copy").unwrap();
        assert!(!unsaved(&game, &copy));
        assert!(!game.unused_mods().unwrap().iter().any(|m| m.as_str() == "A"));
        change(&game, &p, |o| o.set_enabled("A", false).unwrap());
        std::fs::write(game.profile_dir(&p).join(FILE), "not = [toml").unwrap();
        assert!(!unsaved(&game, &p));
        change(&game, &p, |o| o.set_enabled("B", true).unwrap());
        assert!(unsaved(&game, &p));
    }
}
