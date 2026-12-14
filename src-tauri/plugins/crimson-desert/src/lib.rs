//! Crimson Desert's game plugin for Stroma: which game it is, and how its mods' archives are laid out (DMM's format,
//! [`dmm`]). Also the example for adding a game: copy this folder, change [`GAME`], and keep in [`GamePlugin`] only
//! what the core can't do for every game (README.md).

use std::path::Path;

use stroma_game_api::{Game, GamePlugin, Prepared, Result};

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
}
