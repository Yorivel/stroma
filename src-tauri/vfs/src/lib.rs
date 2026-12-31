//! Stroma's virtual file system (docs/VFS.md): mods put over a game without writing into the game's folder.
//!
//! Milestone 1: the **compiled index**, pure logic with no game. From a profile's mods, in
//! priority order ([`Layer`]s), [`Index::compile`] works out every path a mod provides and the file that wins it, and
//! the merged listing of every folder a mod adds to (the game's own entries included), as NTFS names and sorts them.
//! What no mod touches isn't in it: the hook falls through to the real game folder there.
//!
//! [`stored`] is the index as the hook DLL will read it: one flat, versioned buffer of sorted tables and UTF-16
//! strings, searched where it lies (mapped into the game's process), never parsed into objects.
//!
//! Milestone 2: [`launch`] starts a game paused with `StromaVFS.dll` (crate `stroma-vfs-hook`) first in its import
//! table, so the hook is in before any of the game's own code or DLLs. Milestone 4: [`access`], the log of which mods'
//! files it opened. [`folder`]: the note of a game's folder DLL, which starts the VFS however the game is started.
//! [`made`]: which of the game's files the mods were made from, so a game update is noticed.
//!
//! Its own crate (a workspace member beside the app) so the hook DLL, and other managers' launchers (the MO2 Crimson
//! Desert plugin), share it.

pub mod access;
pub mod folder;
pub mod image;
pub mod index;
#[cfg(windows)]
pub mod inject;
#[cfg(windows)]
pub mod launch;
#[cfg(windows)]
pub mod made;
pub mod name;
pub mod stored;

pub use index::{Child, Clash, Index, Layer, Order, Provided, Side};
pub use name::{is_hidden, shown_name, COPYING, HIDDEN};
