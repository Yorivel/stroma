//! Copies of saves, made before a start with other mods than they were made with (#128). What a mod has in a save is lost
//! for good once the game saves without it, also when the mod is turned on again later (tried: docs/SAVES.md), so
//! only an older save has it. The game writes over its automatic saves by itself, and the player may too.
//!
//! `Save Copies\<when>\Saves\`: laid out as a profile's own saves, so what lists and copies those takes a set as one.

use std::path::{Path, PathBuf};

use stroma_game_api::GamePlugin;

use super::load_order::LoadOrder;
use super::save_notes::{self, MadeThen};
use super::GameSetup;
use crate::error::{io, Result};
use crate::files;
use crate::games::ManagedGame;
use crate::profile_folders::{copy_save, has, items, offered, Item, Kind};

/// The folder, in the game's library folder.
const DIR: &str = "Save Copies";
/// What a set is called until it is whole.
const PART: &str = "Copying";
/// So many of the newest saves are looked at: those the player may go on with.
const NEWEST: usize = 5;
/// So many copies are kept; the oldest sets go first.
const KEPT: usize = 20;

/// Each set of copies, the oldest first.
pub fn sets(setup: &GameSetup) -> Result<Vec<PathBuf>> {
    let dir = setup.dir.join(DIR);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut names = files::subfolders(&dir)?;
    names.retain(|name| name != PART);
    names.sort_unstable(); // (named by their time)
    Ok(names.into_iter().map(|name| dir.join(name)).collect())
}

/// Every copy, the last written save first.
pub fn listed(setup: &GameSetup, plugin: &dyn GamePlugin) -> Result<Vec<Item>> {
    let mut copies = Vec::new();
    for set in sets(setup)? {
        copies.extend(items(plugin, &set, Kind::Saves)?);
    }
    copies.sort_by_key(|copy| std::cmp::Reverse(copy.modified));
    Ok(copies)
}

/// The set that has the copy at `path`, with the copy; none: it isn't one.
pub fn find(setup: &GameSetup, plugin: &dyn GamePlugin, path: &Path) -> Result<Option<(PathBuf, Item)>> {
    let Some(set) = sets(setup)?.into_iter().find(|set| path.starts_with(set)) else { return Ok(None) };
    let copy = items(plugin, &set, Kind::Saves)?.into_iter().find(|item| item.path == path);
    Ok(copy.map(|copy| (set, copy)))
}

/// Deletes saves (or copies of them) with their parts, as one deletion: what the Recycle Bin refuses is asked about once.
/// Each save goes after its parts: cut short, it is still listed, with those that are left.
pub fn delete<'a>(setup: &GameSetup, saves: impl Iterator<Item = &'a Item> + Clone) -> Result<()> {
    let paths: Vec<PathBuf> = saves.clone().flat_map(|save| save.parts.iter().chain([&save.path])).cloned().collect();
    files::recycle_all(&paths)?;
    saves.for_each(|save| tidy(setup, &save.path));
    Ok(())
}

/// Removes the folders that a deleted save left empty, if it was a copy: a profile's own folder stays, as it being there
/// is what has the profile play its own.
fn tidy(setup: &GameSetup, deleted: &Path) {
    if deleted.starts_with(setup.dir.join(DIR)) {
        files::remove_empty_parents(deleted, &setup.dir);
    }
}

fn loses(made: &MadeThen) -> bool {
    !(made.off.is_empty() && made.gone.is_empty() && made.changed.is_empty())
}

/// The game is about to play the saves of `profile` (its folder; none, or one without its own: the shared ones) with
/// the mods that are on in `order`. Copies the newest saves that were made with mods that are off, gone or another version
/// now, each once. How many it copied.
pub fn before(setup: &GameSetup, plugin: &dyn GamePlugin, profile: Option<&Path>, order: &LoadOrder) -> Result<usize> {
    if !offered(plugin, Kind::Saves) {
        return Ok(0);
    }
    let own = profile.filter(|profile| has(profile, Kind::Saves));
    // (the game's own folder in the library has no saves of its own: the shared ones are listed)
    let from = own.unwrap_or(&setup.dir);
    let mut saves = items(plugin, from, Kind::Saves)?;
    saves.truncate(NEWEST);
    // (what the game itself says of its saves may name mods that are long gone, in each new one too: that counts only
    // until there are copies, or every start would copy)
    let made = if setup.dir.join(DIR).is_dir() {
        save_notes::noted(setup, order, &saves)?
    } else {
        save_notes::made_then(setup, plugin, order, &saves)?
    };
    let there = listed(setup, plugin)?;
    saves.retain(|save| {
        made.get(&save.path).is_some_and(loses)
            && !there.iter().any(|copy| copy.name == save.name && copy.modified == save.modified)
    });
    if saves.is_empty() {
        return Ok(0);
    }
    let dir = setup.dir.join(DIR);
    let part = dir.join(PART);
    files::missing_ok(std::fs::remove_dir_all(&part)).map_err(io("remove", &part))?;
    files::create_dirs([part.join(Kind::Saves.dir())])?;
    for save in &saves {
        copy_save(plugin, from, save, Some(&part))?;
    }
    let set = dir.join(crate::clock::stamp());
    files::rename(&part, &set).map_err(io("rename", &part))?;
    log::info!("{}: {} save(s) copied, made with other mods", set.display(), saves.len());
    keep_newest(setup, plugin)?;
    Ok(saves.len())
}

/// [`before`], for a start that nobody waits for an answer of: with the default profile's `order`, or without mods (none).
pub fn before_quietly(game: &ManagedGame, order: Option<&LoadOrder>) {
    let Some(plugin) = game.plugin() else { return };
    let copied = match order {
        None => before(&game.setup, plugin, None, &LoadOrder::default()),
        Some(order) => game
            .setup
            .existing_profile(game.default_profile())
            .and_then(|name| before(&game.setup, plugin, Some(&game.setup.profile_dir(&name)), order)),
    };
    if let Err(e) = copied {
        log::warn!("{}: the saves made with other mods aren't copied: {e}", game.name);
    }
}

/// Removes the oldest sets, until there are at most [`KEPT`] copies.
fn keep_newest(setup: &GameSetup, plugin: &dyn GamePlugin) -> Result<()> {
    let mut kept = 0;
    for set in sets(setup)?.into_iter().rev() {
        kept += items(plugin, &set, Kind::Saves)?.len();
        if kept > KEPT {
            std::fs::remove_dir_all(&set).map_err(io("remove", &set))?;
        }
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::testing::{files as write, keeps_under_local};

    #[test]
    fn a_save_is_copied_before_its_mod_is_missing_and_only_once() {
        let tmp = tempfile::tempdir().unwrap();
        let Some(game) = keeps_under_local(tmp.path()) else { return };
        let setup = GameSetup::at(tmp.path().join("Library"));
        setup.create_folders().unwrap();
        write(&setup.mods_dir(), &[(r"Swords\a", "a")]);
        let mut order = LoadOrder::default();
        order.sync(&setup.mod_names().unwrap());
        order.set_enabled("Swords", true).unwrap();
        let saved = |name: &str, text: &str, at: u64| {
            write(tmp.path(), &[(name, text)]);
            let file = std::fs::File::options().write(true).open(tmp.path().join(name)).unwrap();
            file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(at)).unwrap();
        };
        saved(r"Saves\1.sav", "with swords", 1000);
        save_notes::begin(&setup, Some(&order), 900);
        save_notes::end(&setup, &game);
        saved(r"Saves\2.sav", "not known", 1100);

        assert_eq!(before(&setup, &game, None, &order).unwrap(), 0, "(the same mods)");
        assert!(!setup.dir.join(DIR).exists());
        order.set_enabled("Swords", false).unwrap();
        assert_eq!(before(&setup, &game, None, &order).unwrap(), 1);
        assert_eq!(before(&setup, &game, None, &order).unwrap(), 0, "(it is there)");
        let copies = listed(&setup, &game).unwrap();
        assert_eq!(copies.iter().map(|copy| copy.name.as_str()).collect::<Vec<_>>(), ["1.sav"]);

        // (the game writes over it: the copy keeps its note, and can go back)
        saved(r"Saves\1.sav", "without", 2000);
        save_notes::begin(&setup, Some(&order), 1900);
        save_notes::end(&setup, &game);
        assert_eq!(save_notes::noted(&setup, &order, &copies).unwrap()[&copies[0].path].off, ["Swords"]);
        let (set, copy) = find(&setup, &game, &copies[0].path).unwrap().unwrap();
        copy_save(&game, &set, &copy, None).unwrap();
        assert_eq!(std::fs::read_to_string(tmp.path().join(r"Saves\1.sav")).unwrap(), "with swords");
        assert!(find(&setup, &game, &tmp.path().join(r"Saves\1.sav")).unwrap().is_none(), "(not a copy)");

        delete(&setup, [&copy].into_iter()).unwrap();
        assert!(!setup.dir.join(DIR).exists());
        let own = setup.profiles_dir().join(r"Default\Saves\Saves");
        std::fs::create_dir_all(&own).unwrap();
        tidy(&setup, &own.join("deleted.sav"));
        assert!(own.exists(), "(a profile's own stay on)");
    }

    #[cfg(windows)]
    #[test]
    fn a_save_whose_deletion_is_cut_short_is_still_there_to_delete() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library"));
        let names = ["one.json", "one.png", "one.sav", "two.sav"];
        write(tmp.path(), &names.map(|name| (name, "")));
        let there = || names.into_iter().filter(|name| tmp.path().join(name).exists()).collect::<Vec<_>>();
        let save = |name: &str, parts: &[&str]| Item {
            name: name.into(),
            path: tmp.path().join(name),
            size: 0,
            modified: Some(0),
            folder: false,
            parts: parts.iter().map(|part| tmp.path().join(part)).collect(),
        };
        let saves = [save("one.sav", &["one.json", "one.png"]), save("two.sav", &[])];
        let held = std::fs::File::options().read(true).share_mode(0).open(tmp.path().join("one.png")).unwrap();
        assert!(delete(&setup, saves.iter()).is_err());
        assert_eq!(there(), ["one.png", "one.sav", "two.sav"], "(the save goes after its parts)");
        drop(held);
        delete(&setup, saves.iter()).unwrap();
        assert_eq!(there(), [""; 0]);
    }

    #[test]
    fn the_oldest_sets_go_first() {
        let tmp = tempfile::tempdir().unwrap();
        let Some(game) = keeps_under_local(tmp.path()) else { return };
        let setup = GameSetup::at(tmp.path().join("Library"));
        for set in ["2026-01-01 10.00.00", "2026-01-02 10.00.00", "2026-01-03 10.00.00"] {
            for save in 0..9 {
                write(&setup.dir.join(DIR), &[(&format!(r"{set}\Saves\Saves\{save}.sav"), "a")]);
            }
        }
        write(&setup.dir.join(DIR), &[(r"Copying\Saves\Saves\cut short.sav", "a")]);
        keep_newest(&setup, &game).unwrap();
        let names: Vec<_> = sets(&setup).unwrap().iter().map(|set| set.file_name().unwrap().to_owned()).collect();
        assert_eq!(names, ["2026-01-02 10.00.00", "2026-01-03 10.00.00"]);
        assert_eq!(listed(&setup, &game).unwrap().len(), 18);
    }
}
