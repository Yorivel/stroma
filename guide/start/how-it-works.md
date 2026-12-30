---
description: Why your game's own files stay as they are
---

# How Stroma Works

You don't need this page to use Stroma. It's here if you like to know what happens.

## Mods Are Laid Over the Game

Each mod lives in a folder of its own, outside the game. When the game starts, Stroma shows it one folder made of both: the game's files, with your mods' files on top. The game reads that as if everything were really there.

<details>
<summary>Example</summary>

Skyrim has a barrel, `barrel01.nif`. The mod **Static Mesh Improvement Mod** has a better one.

- The game asks for `barrel01.nif` → it gets the mod's
- You turn the mod off → at the next start it gets its own again
- The game's own file was never touched

</details>

## What the Game Writes

Some mods write settings or logs while you play. Those files don't land in the game's folder either: they go to **Game Output**, a row in the mod list. Double-click it to see them. You can leave them there, or right-click the row:

- **Create Mod from Files...** makes a mod of them, which you can switch on and off
- **Move Files to Mod...** puts them into a mod you have

## Where Everything Is

| What                              | Where                                                                |
| --------------------------------- | -------------------------------------------------------------------- |
| Your mods, profiles and downloads | A `StromaLibrary` folder on the game's drive, or a folder you picked |
| Stroma's settings                 | `%APPDATA%\Stroma`                                                   |
| The game                          | Where Steam put it                                                   |

{% hint style="info" %}
**One file of Stroma's may stay in the game's folder:** a small DLL that brings the mods in when you start the game from Steam. Turn that off, and it's only there while you play. Remove the game from Stroma, and it's gone. See [Start It Outside Stroma](../play/outside.md).
{% endhint %}

## Why a Clean Folder Matters

If mods from before are still in the game's folder, they load beside the ones Stroma brings. Two that change the same part of the game can get in each other's way. That's why Stroma looks at the folder first, and helps you tidy it: see [A Clean Game Folder](../play/clean-folder.md).

{% content-ref url="../mods/README.md" %}
[Mods](../mods/README.md)
{% endcontent-ref %}

{% content-ref url="../play/README.md" %}
[Play](../play/README.md)
{% endcontent-ref %}
