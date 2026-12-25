//! The game plugins (`stroma-game-api`): what Stroma knows of each game it supports. The core asks them and knows no
//! game itself (docs/ROADMAP.md, "The core knows no game").
//!
//! Stroma ships with no game plugins and will fetch a game's plugin when it finds the game (asked first). Until that
//! exists, the ones in `src-tauri\plugins\` are linked in here, and only here.

use std::sync::LazyLock;

use stroma_game_api::described::Described;
use stroma_game_api::GamePlugin;

/// The games described by a file (`stroma_game_api::described`).
const DESCRIBED: &[&str] = &[
    include_str!("../plugins/cyberpunk2077.toml"),
    include_str!("../plugins/witcher.toml"),
    include_str!("../plugins/skyrimse.toml"),
];

/// The plugins linked in, read once.
static INSTALLED: LazyLock<Vec<Box<dyn GamePlugin + Send>>> = LazyLock::new(|| {
    let mut all: Vec<Box<dyn GamePlugin + Send>> = vec![Box::new(stroma_crimson_desert::CrimsonDesert)];
    for text in DESCRIBED {
        match Described::read(text) {
            Ok(game) => all.push(Box::new(game)),
            Err(e) => log::error!("a game's file can't be read: {e}"),
        }
    }
    all
});

/// The plugins this Stroma has.
pub fn installed() -> impl Iterator<Item = &'static dyn GamePlugin> {
    INSTALLED.iter().map(|plugin| &**plugin as &dyn GamePlugin)
}

/// The plugin for the Steam app `app_id`, if Stroma has one.
pub fn for_steam(app_id: u32) -> Option<&'static dyn GamePlugin> {
    installed().find(|p| p.game().steam_app_id == app_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_described_game_can_be_read() {
        for text in DESCRIBED {
            Described::read(text).unwrap();
        }
        assert_eq!(installed().count(), 1 + DESCRIBED.len());
    }
}
