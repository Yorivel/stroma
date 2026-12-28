//! The mods that lie in a game's own folder: installed by the game's own mod browser, or put there by hand
//! ([`GamePlugin::mods_there`]). The mod list shows them above its own, as every one of those wins over them, and they are
//! the game's or the user's to change. One can be moved into Stroma ([`GameSetup::move_from_game`]) and back
//! ([`GameSetup::move_to_game`]): its files keep their game paths, so the game finds them in both.

use std::path::{Path, PathBuf};

use serde::Serialize;
use stroma_game_api::{GamePlugin, ModThere};

use super::mod_info::{self, ModInfo};
use super::GameSetup;
use crate::error::{Error, Result};
use crate::files::{self, literal, same_name, to_folder_name, Document, FolderName};
use crate::games::vanilla::move_file;

/// A mod in the game's folder, for the mod list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameMod {
    /// What it is called: no other one, nor a mod of Stroma's, has the same name.
    pub name: String,
    author: Option<String>,
    about: Option<String>,
    page: Option<String>,
    installed: Option<String>,
    /// Where the game's own mod browser got it. None: it was put there by hand.
    from: Option<&'static str>,
    pub enabled: bool,
    update: bool,
    /// Its files and folders in the game's folder.
    pub paths: Vec<String>,
}

/// The mods in the game's `folder`, the one that wins last; `taken`: the names that Stroma's mods have.
pub fn list(plugin: Option<&dyn GamePlugin>, folder: Option<&Path>, taken: &[&str]) -> Vec<GameMod> {
    let Some((plugin, folder)) = plugin.zip(folder) else { return Vec::new() };
    let mut all: Vec<GameMod> = Vec::new();
    for one in plugin.mods_there(folder) {
        let ModThere { name, author, about, page, installed, from, enabled, update, paths } = one;
        let is_free = |name: &str| {
            !taken.iter().any(|other| same_name(other, name)) && !all.iter().any(|other| same_name(&other.name, name))
        };
        let mut free = name.clone();
        let mut number = 1;
        while !is_free(&free) {
            let place = from.unwrap_or("in the game");
            free = if number == 1 { format!("{name} ({place})") } else { format!("{name} ({place}, {number})") };
            number += 1;
        }
        all.push(GameMod { name: free, author, about, page, installed, from, enabled, update, paths });
    }
    all
}

impl GameMod {
    /// Its files in the game's `folder`, by their game paths.
    pub fn files(&self, folder: &Path) -> Vec<String> {
        let inside = |path: &String| -> Vec<String> {
            let at = folder.join(path);
            if !at.is_dir() {
                return vec![path.clone()];
            }
            let files = files::files_in(&at).unwrap_or_default().into_iter();
            files.filter_map(|(file, _)| Some(file.strip_prefix(folder).ok()?.display().to_string())).collect()
        };
        self.paths.iter().flat_map(inside).collect()
    }
}

/// Moves the files at `paths` from one folder to the other; those moved go back when one can't be. `moved` hears of each.
fn move_all(from: &Path, to: &Path, paths: &[String], moved: &mut dyn FnMut(&str)) -> Result<()> {
    for (at, path) in paths.iter().enumerate() {
        if let Err(e) = move_file(&from.join(path), &to.join(path)) {
            for path in &paths[..at] {
                if let Err(e) = move_file(&to.join(path), &from.join(path)) {
                    log::error!("{path} couldn't go back into {}: {e}", from.display());
                }
            }
            return Err(e);
        }
        moved(path);
    }
    Ok(())
}

impl GameSetup {
    /// Moves `one` out of the game's `folder` into a mod of its own, whose name this gives. Its `Mod.toml` is there first and
    /// says what it is, so nothing is lost where the move is cut short.
    pub fn move_from_game(&self, folder: &Path, one: &GameMod, moved: &mut dyn FnMut(&str)) -> Result<FolderName> {
        let paths = one.files(folder);
        let name = self.free_mod_name(&to_folder_name(&one.name, "Mod from the Game"))?;
        let dir = self.mods_dir().join(&name);
        let info = ModInfo {
            author: one.author.clone(),
            description: one.about.clone(),
            page: one.page.clone(),
            installed: one.installed.as_ref().and_then(|date| date.parse().ok()),
            from_game: one.paths.clone(),
            ..ModInfo::default()
        };
        std::fs::create_dir_all(&dir).map_err(crate::error::io("create", &dir))?;
        info.write(&dir.join(mod_info::FILE))?;
        if let Err(e) = move_all(folder, &dir, &paths, moved) {
            // (its folder goes only when no file is left in it)
            if files::files_in(&dir).is_ok_and(|left| left.len() == 1) {
                let _ = files::delete_for_good(&dir);
            }
            return Err(e);
        }
        for path in &one.paths {
            let at = folder.join(path);
            remove_empty(&at);
            // (the folder of the game's own browser stays)
            if one.from.is_none() {
                files::remove_empty_parents(&at, folder);
            }
        }
        log::info!("moved from the game's folder into {name}: {}", one.paths.join(", "));
        Ok(name)
    }

    /// Moves a mod that came from the game's `folder` back there: its files as they are now. It is none of Stroma's then.
    pub fn move_to_game(&self, folder: &Path, name: &str, moved: &mut dyn FnMut(&str)) -> Result<()> {
        let name = self.existing_mod(name)?;
        let dir = self.mods_dir().join(&name);
        let info = self.mod_info_to_change(&name)?;
        let refused = |why: String| Error::refused("Mod", name.to_string(), why);
        if info.from_game.is_empty() {
            return Err(refused("it didn't come from the game's folder".to_owned()));
        }
        let own = [Some(mod_info::FILE.to_owned()), info.picture.clone()];
        let paths: Vec<String> = files::files_in(&dir)?
            .into_iter()
            .filter_map(|(file, _)| Some(file.strip_prefix(&dir).ok()?.display().to_string()))
            .filter(|path| !own.iter().flatten().any(|its| same_name(its, path)))
            .collect();
        if let Some(there) = paths.iter().find(|path| literal(&folder.join(path)).exists()) {
            return Err(refused(format!("the game's folder has its own {there} by now")));
        }
        move_all(&dir, folder, &paths, moved)?;
        files::delete_for_good(&dir)?;
        self.forget_mods(std::slice::from_ref(&name))?;
        log::info!("{name}: back in the game's folder");
        Ok(())
    }
}

/// Removes the folder `at` with the folders in it, as far as they are empty.
fn remove_empty(at: &Path) {
    let inside = files::subfolders(at).unwrap_or_default().into_iter().map(|name| at.join(name));
    inside.collect::<Vec<PathBuf>>().iter().for_each(|dir| remove_empty(dir));
    let _ = std::fs::remove_dir(at);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::load_order::Entry;
    use crate::testing::touch;

    struct Game;
    impl GamePlugin for Game {
        fn game(&self) -> &stroma_game_api::Game {
            unreachable!()
        }
        fn mods_there(&self, _: &Path) -> Vec<ModThere> {
            let one = |name: &str, from, paths: &[&str]| ModThere {
                name: name.into(),
                from,
                enabled: true,
                page: Some("https://robe".into()),
                installed: Some("2025-07-26T02:42:51".into()),
                paths: paths.iter().map(|path| (*path).to_owned()).collect(),
                ..ModThere::default()
            };
            vec![
                one("Robe | Black", Some("Forge"), &["Mods\\Robe"]),
                one("Hat", Some("Forge"), &["Mods\\Hat"]),
                one("hat", None, &["Paks\\mods\\hat.pak", "Paks\\mods\\hat.txt"]),
            ]
        }
    }

    #[test]
    fn a_mod_goes_from_the_games_folder_into_stroma_and_back() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        touch(&game, &["Mods\\Robe\\a.txt", "Mods\\Robe\\In\\b.txt", "Paks\\mods\\hat.pak", "Paks\\mods\\hat.txt"]);
        let setup = GameSetup::at(tmp.path().join("Library"));
        setup.create_folders().unwrap();
        let all = list(Some(&Game), Some(&game), &["Hat"]);
        let names: Vec<_> = all.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["Robe | Black", "Hat (Forge)", "hat (in the game)"]);
        assert_eq!(list(Some(&Game), None, &[]), []);

        let mut told = Vec::new();
        let robe = setup.move_from_game(&game, &all[0], &mut |path| told.push(path.to_owned())).unwrap();
        assert_eq!((robe.as_str(), told.len()), ("Robe  Black", 2));
        assert!(game.join("Mods").is_dir() && !game.join("Mods\\Robe").exists());
        let dir = setup.mods_dir().join(&robe);
        assert!(dir.join("Mods\\Robe\\In\\b.txt").is_file());
        let info = setup.mod_info(&robe);
        assert_eq!((info.page.as_deref(), info.from_game), (Some("https://robe"), vec!["Mods\\Robe".to_owned()]));
        assert_eq!(info.installed.unwrap().to_string(), "2025-07-26T02:42:51");
        setup.move_from_game(&game, &all[2], &mut |_| {}).unwrap();
        assert!(!game.join("Paks").exists(), "nothing else was in it");

        let profile = &setup.profile_names().unwrap()[0];
        assert_eq!(setup.load_order(profile).unwrap().0.entries.len(), 2);
        touch(&game, &["Mods\\Robe\\a.txt"]);
        let taken = setup.move_to_game(&game, &robe, &mut |_| {}).unwrap_err().to_string();
        assert!(taken.contains("has its own Mods\\Robe\\a.txt"), "{taken}");
        std::fs::remove_dir_all(game.join("Mods\\Robe")).unwrap();
        setup.move_to_game(&game, &robe, &mut |_| {}).unwrap();
        assert!(game.join("Mods\\Robe\\In\\b.txt").is_file() && !dir.exists());
        let left = setup.saved_load_order(profile).unwrap().entries;
        assert!(matches!(&left[..], [Entry::Mod { name, .. }] if name.as_str() == "hat (in the game)"), "{left:?}");
    }

    #[test]
    fn a_move_that_fails_leaves_everything_where_it_was() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        touch(&game, &["Paks\\mods\\hat.pak"]); // (and no hat.txt)
        let setup = GameSetup::at(tmp.path().join("Library"));
        setup.create_folders().unwrap();
        let all = list(Some(&Game), Some(&game), &[]);
        assert!(setup.move_from_game(&game, &all[2], &mut |_| {}).is_err());
        assert!(game.join("Paks\\mods\\hat.pak").is_file());
        assert_eq!(setup.mod_names().unwrap(), []);
    }
}
