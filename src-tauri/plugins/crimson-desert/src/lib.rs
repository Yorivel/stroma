//! Crimson Desert's game plugin for Stroma: which game it is, how its mods' archives are laid out (DMM's format,
//! [`dmm`]), where each of their files belongs ([`place`]), what has to be made from them ([`make`](mod@make)) and the
//! loader that serves them inside the game (`loader\`). Also the example for adding a game: copy this folder, change
//! [`GAME`], and keep in [`GamePlugin`] only what the core can't do for every game (README.md).

use std::collections::HashMap;
use std::path::Path;

use stroma_game_api::{
    is_leftover, Clashes, FolderDll, Game, GamePlugin, Loader, Making, ModFile, Needs, Prepared, ProfileFolders,
    Progress, Result, SaveForm, Use,
};

mod alternatives;
mod by_group;
pub mod clashes;
pub mod dmm;
pub mod exe;
pub mod make;
mod merge;
mod older;
mod packages;
pub mod packs;
mod pages;
mod partial;
pub mod place;
mod prebuilt;
mod sounds;
pub mod tables;
mod textures;
mod uses;
mod xml;

use place::Place;

/// The game's exe in its folder.
const EXE: &str = r"bin64\CrimsonDesert.exe";

/// Crimson Desert on Steam, and on Nexus Mods.
pub const GAME: Game = Game {
    name: "Crimson Desert",
    steam_app_id: 3_321_460,
    exe: EXE,
    nexus_domain: "crimsondesert",
    nexus_game_id: 8969,
};

/// The loader (`loader\`), as this build of the plugin carries it.
const LOADER: Loader = Loader {
    name: "StromaCrimsonDesert.dll",
    dll: include_bytes!(concat!(env!("OUT_DIR"), "/StromaCrimsonDesert.dll")),
};

/// The plugin: the value Stroma asks.
pub struct CrimsonDesert;

/// The one instance, for Stroma's list of plugins.
pub static PLUGIN: CrimsonDesert = CrimsonDesert;

impl GamePlugin for CrimsonDesert {
    fn game(&self) -> &Game {
        &GAME
    }

    /// DMM's `files\` and the game's `bin64\`.
    fn is_content(&self, folder: &str) -> bool {
        ["files", "bin64"].iter().any(|known| known.eq_ignore_ascii_case(folder)) || dmm::is_game_root(folder)
    }

    /// Crimson Desert's mods come in DMM's format: wrapper folders, a metadata file, modules and variants.
    fn prepare(&self, root: &Path) -> Result<Prepared> {
        dmm::prepare(root)
    }

    fn has_dlc(&self, game: &Path) -> bool {
        packs::has_dlc(game)
    }

    /// `bin64\`: the ASI loader and the ASI mods with their files, real files there for a session (DMM puts them
    /// there too).
    fn deploys(&self, path: &str) -> bool {
        stroma_game_api::is_under(path, "bin64")
    }

    /// The packed data, served from the game's own pack lookups (`loader\`).
    fn serves(&self, path: &str) -> bool {
        place::of(path) == Place::Packed
    }

    /// The game imports `pdh.dll` (two clean-up functions of it) and no mod loader goes by that name, as they do by
    /// `winmm.dll`, `dxgi.dll` and the like (DMM's, `ReShade`). The folder DLL also loads the plugin's loader and the
    /// ASI mods, before the game's code runs. No anti-cheat checks the game's folder.
    fn folder_dll(&self) -> Option<FolderDll> {
        Some(FolderDll { path: r"bin64\pdh.dll", asi_exe: Some(GAME.exe), loader: Some(LOADER), most_processors: None })
    }

    /// Its saves are in a folder per account (Steam's id) beside its settings files.
    fn profile_folders(&self) -> ProfileFolders {
        ProfileFolders {
            saves: &[r"%LOCALAPPDATA%\Pearl Abyss\CD\save\*"],
            settings: &[
                r"%LOCALAPPDATA%\Pearl Abyss\CD\save\user_engine_option_save.xml",
                r"%LOCALAPPDATA%\Pearl Abyss\CD\save\user_input.save",
                r"%LOCALAPPDATA%\Pearl Abyss\CD\save\initialize_input.save",
            ],
            optional: &[],
            save: Some(SaveForm::Folder { with: "save.save", unnamed: "slot100" }),
        }
    }

    /// XML, partial files and JSON changes are merged; readmes are nothing to the game.
    fn shares(&self, path: &str) -> bool {
        is_leftover(path) || make::shares(path)
    }

    fn ordered(&self, path: &str) -> bool {
        place::of(path) == place::Place::Packed && tables::merges(path)
    }

    /// The values that merging leaves to one mod, and files at different paths that are the same one to the game
    /// ([`clashes`]).
    fn clashes(&self, game: &Path, files: &[ModFile], _: &Path) -> Clashes {
        clashes::find(game, files)
    }

    /// `bin64\`, the folders of the packs, and what becomes a packed file ([`mod@uses`]).
    fn uses(&self, path: &str, file: &Path, game: Option<&Path>) -> Use {
        uses::uses(path, file, game)
    }

    /// The mods' packed files at their places, merged and patched, in the packs' form ([`make`](mod@make)).
    fn make(&self, game: &Path, files: &[ModFile], into: &Path, progress: Progress) -> Result<Making> {
        make::make(game, files, into, progress)
    }

    /// The mod managers its mods' pages ask for, as their formats are theirs: DMM, JSON Mod Manager, CDUMM, Ultimate JSON
    /// Mod Manager and Crimson Sharp.
    fn needs(&self) -> Option<&Needs> {
        static KNOWN: std::sync::LazyLock<Needs> =
            std::sync::LazyLock::new(|| Needs { by_stroma: vec![633, 113, 207, 2454, 84], ..Needs::default() });
        Some(&KNOWN)
    }

    /// By the packs' own lists and bytes ([`packs::marks`]).
    fn packed_marks(&self, game: &Path, paths: &[String]) -> Result<HashMap<String, String>> {
        packs::marks(game, paths)
    }

    /// The exe, and the list of the pack groups.
    fn version_files(&self) -> Vec<&'static str> {
        vec![GAME.exe, packs::GROUPS]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asi_mods_go_into_bin64_and_packed_files_to_the_loader() {
        assert!(PLUGIN.deploys(r"bin64\OutfitManager.asi"));
        assert!(PLUGIN.deploys(r"BIN64\sub\x.ini"));
        assert!(!PLUGIN.deploys("bin64"));
        assert!(!PLUGIN.deploys(r"bin64x\a"));
        assert!(!PLUGIN.deploys(r"gamedata\x.xml"));
        assert!(PLUGIN.serves(r"gamedata\x.xml"));
        assert!(!PLUGIN.serves(r"ui\x.css.merge"));
        assert!(!PLUGIN.serves(r"bin64\x.asi"));
        assert!(!PLUGIN.serves("readme.txt"));
    }

    #[test]
    fn merged_files_are_shared() {
        for path in [r"ui\x.XML", r"ui\x.css.merge", "changes.json", "readme.txt", r"gamedata\x.staticinfobody"] {
            assert!(PLUGIN.shares(path), "{path}");
        }
        for path in [r"ui\x.css", r"ui\x.dds", r"bin64\x.xml", r"0036\0.paz"] {
            assert!(!PLUGIN.shares(path), "{path}");
        }
    }
}
