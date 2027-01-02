//! The Witcher 2's game plugin for Stroma (#169). What goes where is in the game's file (`witcher2.toml`, read by [`Described`]);
//! what a file can't say is here:
//!
//! - [`scripts`]: the scripts several mods change, made into one package;
//! - [`packages`]: the mods that go into the player's documents;
//! - [`packs`]: in which order the game takes the packed files, made that of the mod list;
//! - [`dzip`]: the packed files its scripts are in.

use std::path::{Path, PathBuf};

use stroma_game_api::described::{Described, Own};
use stroma_game_api::{io, Making, ModFile, Progress, Result};

pub mod dzip;
pub mod packages;
pub mod packs;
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
        variants: Some(packages::variants),
        whole: Some(packages::is_whole),
        order: Some(packages::ORDER),
        shares: Some(scripts::is_merged),
        ordered: Some(scripts::is_merged),
        merges_scripts: true,
        clashes: Some(|game, files, _| {
            let mut all = scripts::clashes(game, files);
            all.unread.extend(packs::unread(files));
            all
        }),
        packed: Some(packs::contests),
        unfit: Some(|game, _, files| scripts::unfit(game, files)),
        ..Own::default()
    }))
}

/// What the game gets that no mod has: the merged scripts, and its list of packages.
fn make(game: &Path, files: &[ModFile], _: &Path, progress: Progress) -> Result<Making> {
    let mut making = Making::default();
    let more = packs::for_the_list(game, files, &mut making);
    packages::make(files, &more, &mut making);
    making.notes.extend(packs::unread(files));
    scripts::make(game, files, progress, &mut making)?;
    Ok(making)
}

/// Puts a mod's packages into their folder, and its unpacked scripts where Stroma looks for them, by their paths in the game's package. Beside a package of its own
/// they stay: they are what it was made from.
fn place(root: &Path) -> Result<()> {
    /// The folders in the package.
    const TOPS: [&str; 3] = ["core", "engine", "game"];
    packages::settle(root)?;
    if root.join(scripts::PACKAGE).is_file() || packages::has_scripts(root)? {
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
    use stroma_game_api::{GamePlugin, PartsKind};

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
    fn packages_for_the_documents_go_into_their_folder() {
        let mod_ = [r"slow_mo\config.ini", r"slow_mo\pack0.dzip", r"slow_mo\scripts.dzip"];
        assert_eq!(laid_out(&mod_), mod_.map(|file| format!(r"UserContent\{file}")));
        // (scripts to choose from stay beside it, and so do those for another mod)
        assert_eq!(
            laid_out(&[r"fov\more\scripts_90.dzip", r"fov\Pack0.dzip"]),
            [r"UserContent\fov\Pack0.dzip", r"UserContent\fov\more\scripts_90.dzip"]
        );
        let optional = [r"CookedPC\base_scripts.dzip", r"Optional\25_fov\scripts.dzip"];
        assert_eq!(laid_out(&optional), optional);
        assert_eq!(
            laid_out(&[r"Documents\Witcher 2\UserContent\a\scripts.dzip", r"CookedPC\z_a.dzip"]),
            [r"CookedPC\z_a.dzip", r"UserContent\a\scripts.dzip"]
        );
        assert_eq!(
            laid_out(&[r"Game Folder\CookedPC\z.dzip", r"User Folder\Documents\Witcher 2\UserContent\a\pack0.dzip"]),
            [r"CookedPC\z.dzip", r"UserContent\a\pack0.dzip"]
        );
    }

    #[test]
    fn a_package_without_a_folder_gets_one() {
        assert_eq!(
            laid_out(&["scripts.dzip", "es_user.w2strings", "cook.hash"]),
            ["cook.hash", "es_user.w2strings", "scripts.dzip"]
                .map(|file| format!(r"UserContent\package_0000000000000000\{file}"))
        );
        // (the game's own, changed)
        assert_eq!(
            laid_out(&["base_scripts.dzip", "pack0.dzip"]),
            [r"CookedPC\base_scripts.dzip", r"CookedPC\pack0.dzip"]
        );
    }

    #[test]
    fn of_packages_that_change_one_script_each_in_its_way_one_is_chosen() {
        let tmp = tempfile::tempdir().unwrap();
        let packed = |text: &str| {
            let entry = dzip::Entry { name: r"game\a.ws".to_owned(), time: 1, content: text.into() };
            dzip::write(&[entry]).unwrap()
        };
        let put = |name: &str, text: &str| {
            let dir = tmp.path().join("UserContent").join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("scripts.dzip"), packed(text)).unwrap();
            std::fs::write(dir.join("config.ini"), format!("[Configuration]\nDescription=Is {text}")).unwrap();
        };
        put("a", "1");
        put("b", "1");
        assert_eq!(plugin().unwrap().prepare(tmp.path()).unwrap().parts, None, "they say the same");
        put("b", "2");
        let parts = plugin().unwrap().prepare(tmp.path()).unwrap().parts.unwrap();
        let said: Vec<_> = parts.list.iter().map(|part| (&*part.folder, part.description.as_deref())).collect();
        assert_eq!((parts.kind, said), (PartsKind::Variants, vec![("a", Some("Is 1")), ("b", Some("Is 2"))]));
        assert!(tmp.path().join(r"b\UserContent\b\scripts.dzip").is_file());
    }

    #[test]
    fn unpacked_scripts_go_by_their_paths_in_the_package() {
        assert_eq!(laid_out(&["player.ws"]), [r"CookedPC\scripts\player.ws"]);
        assert_eq!(laid_out(&[r"game\player\player.ws"]), [r"CookedPC\scripts\game\player\player.ws"]);
        assert_eq!(laid_out(&[r"My Mod\core\math.ws"]), [r"CookedPC\scripts\core\math.ws"]);
        let beside = [r"CookedPC\base_scripts.dzip", r"source\player.ws"];
        assert_eq!(laid_out(&beside), beside);
        let beside = [r"UserContent\my_mod\scripts.dzip", r"source\player.ws"];
        assert_eq!(laid_out(&beside).iter().filter(|path| scripts::is_script(path)).collect::<Vec<_>>(), [beside[1]]);
    }
}
