//! The game plugins (`stroma-game-api`): what Stroma knows of each game it supports. The core asks them and knows no
//! game itself (docs/ROADMAP.md, "The core knows no game").
//!
//! Stroma ships with no game plugins and will fetch a game's plugin when it finds the game (asked first). Until that
//! exists, the ones in `src-tauri\plugins\` are linked in here, and only here.

use stroma_game_api::GamePlugin;

/// The linked-in plugins.
static INSTALLED: [&dyn GamePlugin; 1] = [&stroma_crimson_desert::PLUGIN];

/// The plugins this Stroma has.
pub fn installed() -> &'static [&'static dyn GamePlugin] {
    &INSTALLED
}

/// The plugin for the Steam app `app_id`, if Stroma has one.
pub fn for_steam(app_id: u32) -> Option<&'static dyn GamePlugin> {
    installed().iter().copied().find(|p| p.game().steam_app_id == app_id)
}
