//! The Witcher 2's game plugin for Stroma (#169). What goes where is in the game's file (`witcher2.toml`, read by [`Described`]);
//! what a file can't say is here:
//!
//! - [`scripts`]: the scripts several mods change, made into one package;
//! - [`dzip`]: the packed files its scripts are in.

use std::path::{Path, PathBuf};

use stroma_game_api::described::{Described, Own};
use stroma_game_api::{io, Making, ModFile, Progress, Result};

pub mod dzip;
pub mod scripts;

/// The game's file.
const FILE: &str = include_str!("../witcher2.toml");

/// The plugin.
///
/// # Errors
/// The game's file can't be read (a mistake in it).
pub fn plugin() -> std::result::Result<Described, String> {
    Ok(Described::read(FILE)?.with(Own {
        make: Some(make),
        place: Some(place),
        shares: Some(scripts::is_merged),
        ordered: Some(scripts::is_merged),
        merges_scripts: true,
        clashes: Some(|game, files, _| scripts::clashes(game, files)),
        unfit: Some(|game, _, files| scripts::unfit(game, files)),
        ..Own::default()
    }))
}

/// What the game gets that no mod has: the merged scripts.
fn make(game: &Path, files: &[ModFile], _: &Path, progress: Progress) -> Result<Making> {
    let mut making = Making::default();
    scripts::make(game, files, progress, &mut making)?;
    Ok(making)
}

/// Puts a mod's unpacked scripts where Stroma looks for them, by their paths in the game's package. Beside a package of its own
/// they stay: they are what it was made from.
fn place(root: &Path) -> Result<()> {
    /// The folders in the package.
    const TOPS: [&str; 3] = ["core", "engine", "game"];
    if root.join(scripts::PACKAGE).is_file() {
        return Ok(());
    }
    let (mut folders, mut found) = (vec![PathBuf::new()], Vec::new());
    while let Some(inside) = folders.pop() {
        let dir = root.join(&inside);
        for entry in std::fs::read_dir(&dir).map_err(io("read", &dir))?.flatten() {
            let path = inside.join(entry.file_name());
            if root.join(&path).is_dir() {
                folders.push(path);
            } else if scripts::is_script(&path.to_string_lossy()) && !scripts::is_merged(&path.to_string_lossy()) {
                found.push(path);
            }
        }
    }
    for path in found {
        let parts: Vec<_> = path.iter().collect();
        let top = parts.iter().rposition(|part| TOPS.iter().any(|top| part.eq_ignore_ascii_case(top)));
        let name: PathBuf = parts[top.unwrap_or(parts.len() - 1)..].iter().collect();
        let to = root.join(scripts::LOOSE).join(name);
        if to.exists() {
            continue; // (a second version of it: which one is meant, only the user knows)
        }
        let (from, folder) = (root.join(&path), to.parent().unwrap_or(root));
        std::fs::create_dir_all(folder).map_err(io("make", folder))?;
        std::fs::rename(&from, &to).map_err(io("move", &from))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use stroma_game_api::GamePlugin;

    use super::*;

    /// What `files` become when they are installed.
    fn laid_out(files: &[&str]) -> Vec<String> {
        let tmp = tempfile::tempdir().unwrap();
        for file in files {
            let path = tmp.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        plugin().unwrap().prepare(tmp.path()).unwrap();
        let (mut found, mut folders) = (Vec::new(), vec![tmp.path().to_owned()]);
        while let Some(dir) = folders.pop() {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                if entry.path().is_dir() {
                    folders.push(entry.path());
                } else {
                    found.push(entry.path().strip_prefix(tmp.path()).unwrap().to_string_lossy().into_owned());
                }
            }
        }
        found.sort();
        found
    }

    #[test]
    fn a_mods_files_go_where_the_game_looks() {
        assert_eq!(
            laid_out(&["base_scripts.dzip", r"Items\def_weights.xml", "Readme.txt"]),
            [r"CookedPC\base_scripts.dzip", r"CookedPC\items\def_weights.xml", "Readme.txt"]
        );
        assert_eq!(
            laid_out(&[r"CookedPC\base_scripts.dzip", r"CookedPC\globals\gui\hud.swf"]),
            [r"CookedPC\base_scripts.dzip", r"CookedPC\globals\gui\hud.swf"]
        );
        assert_eq!(laid_out(&["D3D9.dll", "dgVoodoo.conf"]), [r"bin\D3D9.dll", r"bin\dgVoodoo.conf"]);
    }

    #[test]
    fn unpacked_scripts_go_by_their_paths_in_the_package() {
        assert_eq!(laid_out(&["player.ws"]), [r"CookedPC\scripts\player.ws"]);
        assert_eq!(laid_out(&[r"game\player\player.ws"]), [r"CookedPC\scripts\game\player\player.ws"]);
        assert_eq!(laid_out(&[r"My Mod\core\math.ws"]), [r"CookedPC\scripts\core\math.ws"]);
        let beside = [r"CookedPC\base_scripts.dzip", r"source\player.ws"];
        assert_eq!(laid_out(&beside), beside);
    }
}
