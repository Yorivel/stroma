//! Crimson Desert's game plugin for Stroma: which game it is, and how its mods' archives are laid out (DMM's format,
//! [`dmm`]). Also the example for adding a game: copy this folder, change [`GAME`], and keep in [`GamePlugin`] only
//! what the core can't do for every game (README.md).

use std::path::Path;

use stroma_game_api::{is_under, FolderDll, Game, GamePlugin, Prepared, Result};

pub mod dmm;

/// Crimson Desert on Steam, and on Nexus Mods.
pub const GAME: Game = Game {
    steam_app_id: 3_321_460,
    exe: r"bin64\CrimsonDesert.exe",
    nexus_domain: "crimsondesert",
    nexus_game_id: 8969,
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
    fn content_folders(&self) -> &'static [&'static str] {
        &["files", "bin64"]
    }

    /// Crimson Desert's mods come in DMM's format: wrapper folders, a metadata file, modules and variants.
    fn prepare(&self, root: &Path) -> Result<Prepared> {
        dmm::prepare(root)
    }

    /// `bin64\`: the ASI loader and the ASI mods with their files, real files there for a session (DMM puts them
    /// there too). The packed data (`files\`) waits for this plugin's loader, which serves it from the game's own
    /// pack lookups (`MO2CDLoader` is the reference); until it exists, nothing is served.
    fn deploys(&self, path: &str) -> bool {
        is_under(path, "bin64")
    }

    /// The game imports `pdh.dll` (two clean-up functions of it) and no mod loader goes by that name, as they do by
    /// `winmm.dll`, `dxgi.dll` and the like (DMM's, `ReShade`). The folder DLL also loads the ASI mods, before the
    /// game's code runs. No anti-cheat checks the game's folder.
    fn folder_dll(&self) -> Option<FolderDll> {
        Some(FolderDll { path: r"bin64\pdh.dll", asi_exe: Some(GAME.exe) })
    }

    /// The packed data (`files\`): the game reads it from its packs, not as files.
    fn needs_loader(&self, path: &str) -> bool {
        is_under(path, "files")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asi_mods_go_into_bin64_for_a_session() {
        assert!(PLUGIN.deploys(r"bin64\OutfitManager.asi"));
        assert!(PLUGIN.deploys(r"BIN64\sub\x.ini"));
        assert!(!PLUGIN.deploys("bin64"));
        assert!(!PLUGIN.deploys(r"bin64x\a"));
        assert!(!PLUGIN.deploys(r"files\gamedata\x.xml"));
        assert!(!PLUGIN.serves(r"files\gamedata\x.xml"), "no loader yet");
        assert!(PLUGIN.needs_loader(r"files\gamedata\x.xml"));
        assert!(!PLUGIN.needs_loader(r"bin64\OutfitManager.asi"));
    }
}
