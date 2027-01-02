//! The scripts of the Witcher games (`.ws`), which mods bring whole: several mods' copies of one are made into one ([`merge`]).
//! Only texts are known here. Where a game keeps its scripts, and which of them are whose, is its plugin's.
//!
//! - [`merge`]: what each mod changed of the game's script, put together;
//! - [`whole`]: whatever a mod adds is in it;
//! - [`functions`]: a script's functions, and whether it holds together.

mod by_words;
#[cfg(test)]
mod cases;
pub mod functions;
pub mod merge;
mod together;
pub mod whole;
