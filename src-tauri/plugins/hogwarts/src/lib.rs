//! Hogwarts Legacy's game plugin for Stroma. What goes where is in the game's file (`hogwarts.toml`, read by [`Described`]);
//! what a file can't say is here:
//!
//! - [`place`]: script mods, and mods in the form the game's own mod browser installs;
//! - [`lua`]: script mods for UE4SS, brought to the version that is there;
//! - [`packs`]: in which order the game takes the packed files, made that of the mod list;
//! - [`containers`]: what is in them;
//! - [`settings`]: the engine's settings that mods bring (`Engine.ini`), put together and packed;
//! - [`there`]: the mods that are in the game's folder already.

use stroma_game_api::described::{Described, Own};
use stroma_game_api::Making;

pub mod containers;
pub mod lua;
pub mod packs;
pub mod place;
pub mod settings;
pub mod there;

/// The game's file.
const FILE: &str = include_str!("../hogwarts.toml");

/// The plugin.
///
/// # Errors
/// The game's file can't be read (a mistake in it).
pub fn plugin() -> std::result::Result<Described, String> {
    Ok(Described::read(FILE)?.with(Own {
        place: Some(place::place),
        whole: Some(place::is_a_mod),
        make: Some(|game, files, _, progress| {
            progress(0.1, "Putting the packed files in order")?;
            let mut making = Making::default();
            packs::make(game, files, &mut making);
            making.notes.extend(packs::unread(files));
            lua::make(game, files, &mut making);
            settings::make(files, &mut making);
            Ok(making)
        }),
        packed: Some(packs::contests),
        shares: Some(|path| lua::is_merged(path) || settings::is_merged(path)),
        ordered: Some(settings::is_merged),
        clashes: Some(|_, files, _| {
            let mut all = settings::clashes(files);
            all.unread.extend(packs::unread(files));
            all
        }),
        unfit: Some(|game, _, files| {
            let mut all = packs::unfit(files);
            all.extend(lua::unfit(game, files));
            all.extend(settings::unfit(files));
            all
        }),
        there: Some(there::mods),
        ..Own::default()
    }))
}
