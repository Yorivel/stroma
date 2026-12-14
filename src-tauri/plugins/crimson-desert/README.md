# Crimson Desert for Stroma

Stroma's core knows no game. Everything that only one game needs comes from that game's plugin, and this folder is
Crimson Desert's. It is also the example to copy when adding a game.

## What a plugin gives

A plugin implements `GamePlugin` from `stroma-game-api` (`src-tauri\game-api`):

- `game()`: which game it is. The Steam app id, the exe inside the install folder, and its names on Nexus Mods.
- `prepare(root)`: how an unpacked mod archive is laid out for this game. Crimson Desert's mods come in DMM's format
  (`src/dmm.rs`): wrapper folders such as `files\0012\`, a `manifest.json`, packs of modules and sets of variants,
  and native files (`.asi`, `.dll`) that belong in `bin64\`. A game whose archives hold the files as the game sees them
  needs no `prepare` at all: the default leaves them alone.

More joins as Stroma's core gets those steps: merges, load-order files, launching, and (for games like this one,
whose data sits in packed archives) an in-game loader.

## Adding a game

1. Copy this folder to `src-tauri\plugins\<game>\` and rename the crate in `Cargo.toml`.
2. Change `GAME` in `src/lib.rs` to the new game's facts.
3. Keep only what is truly that game's. Anything another game would need too belongs in Stroma's core instead.
4. Write tests for every rule, on folders the tests make themselves, never on the game's files.

## How Stroma gets it

Stroma ships with no game plugins: it offers a game's plugin when it finds the game (asked first, as VS Code offers an
extension). Until fetching exists, the app links the plugins in `src-tauri\plugins\`.
