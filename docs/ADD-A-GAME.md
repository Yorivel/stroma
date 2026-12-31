# Adding a game

Stroma starts a game with its mods once it knows how that game takes them. For a game whose mods are files for its own folder, that is
one text file and one line of code. This page adds such a game.

You need the game on Steam, a few of its mods, and Stroma [built from the code](../CONTRIBUTING.md#build-it).

## 1. Write its file

Make `src-tauri/plugins/<game>.toml`, with the game's name in small letters. This is all it has to say:

```toml
# My Game for Stroma (what is in this file is explained in src-tauri\game-api\src\described.rs).

[game]
name = "My Game"
# (the number in its address in Steam's store)
steam-app-id = 123456
# (in the game's folder; Steam: Manage > Browse local files)
exe = 'bin\MyGame.exe'
# Its name in Nexus Mods' addresses, and its number there. Leave both out if it has none.
nexus-mods = "mygame"
nexus-mods-id = 1234

# The game's folders that mods add files to.
[mods]
folders = ["Data"]

# Files that lie loose in a mod's archive, and the folder they belong in.
[mods.loose-files]
"*.pak" = 'Data\Paks'
```

- Paths are in single quotes, so a `\` is just a `\`.
- The number on Nexus Mods: this line in PowerShell shows it, with your game's name from the address. Or leave it to us in the pull request.

  ```powershell
  (irm https://api.nexusmods.com/v2/graphql -Method Post -ContentType application/json -Body '{"query":"{ game(domainName: \"mygame\") { id } }"}').data.game.id
  ```

- Everything else a file can say (a script extender, saves for each profile, packed files, tools) is listed with an example at the top of
  [described.rs](../src-tauri/game-api/src/described.rs). [witcher.toml](../src-tauri/plugins/witcher.toml) is a short real one,
  [skyrimse.toml](../src-tauri/plugins/skyrimse.toml) a long one.

## 2. Name it in the code

In [src-tauri/src/plugins.rs](../src-tauri/src/plugins.rs), add your file to `DESCRIBED`:

```rust
const DESCRIBED: &[&str] = &[
    include_str!("../plugins/witcher.toml"),
    include_str!("../plugins/skyrimse.toml"),
    include_str!("../plugins/mygame.toml"),
];
```

## 3. Check the file

```
cargo test --manifest-path src-tauri/Cargo.toml -p stroma --lib plugins::
```

A name Stroma doesn't know, or a missing one, fails here and says which.

## 4. Try it

`npm run tauri dev`, then **Add a Game...** and your game. Go through this once:

- [ ] A mod with a folder in its archive, and one with loose files: does the mod's page show them where the game needs them?
- [ ] **Launch**: are the mods in the game?
- [ ] Turn one off and launch again: is it gone?
- [ ] After the game closed: is the game's own folder as it was?

If the mods don't show in the game, Steam or its copy protection may start the game anew outside Stroma. Then it may need a `folder-dll`
(`[start]` in described.rs). Not sure? Send what you have and say how far you got.

## 5. Send it

Open a pull request with the file and the line. Say which mods you tried and what you saw. No game files, nothing taken out of them,
and no mods in it, please.

## When a file isn't enough

A game that packs its files, checks them or loads mods in a way of its own needs code. Look at `src-tauri/plugins/cyberpunk2077` (a file and some
code) and `src-tauri/plugins/crimson-desert` ([its README](../src-tauri/plugins/crimson-desert/README.md)). Best open a
[game request](https://github.com/Yorivel/stroma/issues/new?template=game.yml) first, so we can look at it together.
