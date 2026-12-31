# Crimson Desert for Stroma

Stroma's core knows no game. Everything that only one game needs comes from that game's plugin, and this folder is
Crimson Desert's. It is also the example to copy when adding a game.

## What a plugin gives

A plugin implements `GamePlugin` from `stroma-game-api` (`src-tauri\game-api`):

- `game()`: which game it is. The Steam app id, the exe inside the install folder, and its names on Nexus Mods.
- `prepare(root)`: how an unpacked mod archive is laid out for this game. Crimson Desert's mods come in DMM's format
  (`src/dmm.rs`): wrapper folders such as `files\0012\`, a `manifest.json`, packs of modules and sets of variants,
  prebuilt packs, whose files are taken out of them (`src/prebuilt.rs`),
  and native files (`.asi`, `.dll`) that belong in `bin64\`. A game whose archives hold the files as the game sees them
  needs no `prepare` at all: the default leaves them alone.
- `uses(path, file, game)`: what the game does with a mod's file where it is now (`src/uses.rs`): uses it, has no use for
  it (a readme), would use it elsewhere, or can't use it. A mod none of whose files is used is broken: installing it asks
  the user to sort its files, the mod list greys it out, and launches leave it out. When in doubt, say `Used`; the
  default does.
- `folder_dll()`: the system DLL the game imports whose place Stroma's own takes, so the mods load however the game is
  started, and the plugin's in-game loader.
- `serves(path)`: which files that loader gives the game (`src/place.rs` decides each file's place). Only for games like this one, whose data sits in packed archives.
- `make(game, files, into, progress)`: what has to be made from the mods' files first (`src/make.rs`): here, several mods' changes
  to one packed file put together (`src/merge.rs`, `src/partial.rs`), read out of the game's packs (`src/packs.rs`), and
  their changes to the game's data tables (`src/tables/`, which learns the layouts from the game's exe: `src/exe/`).
  `cargo run --release -p stroma-crimson-desert --example make` tries it on real mods without starting anything.

### Telling the user how far it is

Stroma shows one progress for every game, in its window and in the notice of a start outside it; a plugin only says what
it does, in a few words for the user:

- in `make`, through `progress(how_far, "Merging ui\menu.xml")`: name what takes long, and one text for the rest;
- in the game, the loader appends to the session log (`stroma_vfs::access::tell`): `part(1, 2, "Finding ...")` for how far
  it is, `mounted("482 packed files")` for what is in, `loader(false, "why")` for what couldn't be. Stroma's virtual file
  system tells the steps around it, the plugins (ASI) by name, and that all is in.

`loader\` is the in-game loader, a DLL of its own which the plugin carries (`build.rs`). Most games need none: Stroma's
virtual file system gives them mods' files as files.

## After a game update

The plugin takes the layouts of the tables from the game's exe, and the loader finds the game's functions by their code. Whether both still work, the
ignored tests say, with the new exe named by its full path in `STROMA_GAME_EXE`. Run the loader's one at a time:

```
cargo test -p stroma-crimson-desert -- --ignored
cargo test -p stroma-crimson-desert-loader -- --ignored
```

The one for the tables reads every record of every table. In game 2.07 it knew 209 of 212: not `gameplaytrigger.dlc_01`, `aieventtableinfo` and
`aimemoryinfo`, which no mod changes. The examples `unpack` and `record` show a record of the game with its fields.

## Where it comes from

This plugin is Stroma's own code, and what it knows of the game comes from reverse engineering and investigating the game itself:

- **The game's tables:** their layouts and field names are read from the game's own exe, on the user's PC (`src/exe/`). What is
  written down in `src/tables/` is mostly the names and forms mods use where the game has others; how those were found is said there.
  Some of the first names for characters and shops came by way of our own older plugin for Mod Organizer 2, which had used notes of
  CDUMM, another manager. Each of those was checked again on 2026-12-27 against the sources here: by the rows of real mods beside the
  game's own, and by small test mods with a value of its own under each name. All were right, so none had to go.
- **Its packs and files:** worked out from the game's files, and checked against all of a kind where a rule is taken from them (its
  shops, for example).
- **What mods contain:** from the mods themselves, and from the public description and release notes of DMM, the mod manager most of
  them are made for. `docs/CRIMSON-DESERT-FORMATS.md` has each form, how it was looked into, and what Stroma does differently.

Credit for the mod formats goes to DMM's makers: Definitive Mod Manager is by AerowynX (RicePaddySoftware), and most of the game's mods
exist in the form they set. Their parser has a licence of its own that restricts its use in other tools, so it is no source for this
plugin: see `THIRD_PARTY_NOTICES.md`.

No code of another mod manager is in it, and DMM was never opened or decompiled. Stroma isn't affiliated with DMM or with the game's
makers. CDUMM and other managers are no
source either. Whoever adds to this plugin keeps to these sources, and says in the code or the commit where a fact was found.

## Adding a game

A game whose mods are files for its own folder needs a text file and one line of code: [Adding a game](../../../docs/ADD-A-GAME.md).
For a game that needs more:

1. Copy this folder to `src-tauri\plugins\<game>\` and rename the crate in `Cargo.toml`.
2. Change `GAME` in `src/lib.rs` to the new game's facts.
3. Keep only what is truly that game's. Anything another game would need too belongs in Stroma's core instead.
4. Write tests for every rule, on folders the tests make themselves, never on the game's files.

## How Stroma gets it

Stroma ships with no game plugins: it offers a game's plugin when it finds the game (asked first, as VS Code offers an
extension). Until fetching exists, the app links the plugins in `src-tauri\plugins\`.
