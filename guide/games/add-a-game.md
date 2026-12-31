---
description: Your game isn't in Stroma yet? Ask for it, or add it
---

# Add Your Game

Stroma can install, sort and update mods for any Steam game. To start a game **with** its mods, it has to know a few things about it: where its exe is, and which folders its mods go into.

Until then, Stroma leaves the game's folder as it is. Mods you put there yourself, or with another mod manager, keep working.

## Ask for it

[Send a game request](https://github.com/Yorivel/stroma/issues/new?template=game.yml) on GitHub. It helps to say how people mod the game today, and which mods you want to use. Is there a request already? Give it a thumbs up.

## Add it yourself

If the mods are files that go into the game's own folder, you don't have to be a programmer. The game is described in a small text file, like this:

```toml
[game]
name = "My Game"
steam-app-id = 123456
exe = 'bin\MyGame.exe'

[mods]
folders = ["Data"]
```

You do have to build Stroma once to try it. [Adding a game](https://github.com/Yorivel/stroma/blob/main/docs/ADD-A-GAME.md) on GitHub goes through all of it. Send your file in, and the next Stroma has the game for everyone.

<details>

<summary>My game packs its files, or needs a special loader</summary>

Then a text file isn't enough, and it needs some code. Send a game request first, so we can look at it together.

</details>
