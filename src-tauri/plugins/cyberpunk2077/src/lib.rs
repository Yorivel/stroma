//! Cyberpunk 2077's game plugin for Stroma. What goes where is in the game's file (`cyberpunk2077.toml`, read by
//! [`Described`]); what a file can't say is here: its `REDmod`s have to be deployed before the game loads them ([`redmod`]).

use stroma_game_api::described::{Described, Own};

pub mod redmod;

/// The game's file.
const FILE: &str = include_str!("../cyberpunk2077.toml");

/// The plugin.
///
/// # Errors
/// The game's file can't be read (a mistake in it).
pub fn plugin() -> Result<Described, String> {
    Ok(Described::read(FILE)?.with(Own { make: Some(redmod::make), ..Own::default() }))
}
