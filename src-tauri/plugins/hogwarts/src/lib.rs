//! Hogwarts Legacy's game plugin for Stroma. What goes where is in the game's file (`hogwarts.toml`, read by [`Described`]);
//! what a file can't say is here:
//!
//! - [`place`]: script mods, and mods in the form the game's own mod browser installs;
//! - [`containers`]: what is in the packed files.

use stroma_game_api::described::{Described, Own};

pub mod containers;
pub mod place;

/// The game's file.
const FILE: &str = include_str!("../hogwarts.toml");

/// The plugin.
///
/// # Errors
/// The game's file can't be read (a mistake in it).
pub fn plugin() -> std::result::Result<Described, String> {
    Ok(Described::read(FILE)?.with(Own { place: Some(place::place), whole: Some(place::is_a_mod), ..Own::default() }))
}
