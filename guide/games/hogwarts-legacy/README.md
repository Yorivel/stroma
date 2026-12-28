---
description: Packed mods, script mods and the mods from the game's own menu
---

# Hogwarts Legacy

This is about **Hogwarts Legacy** from Steam.

## At a Glance

| What                               | In this game                                                                                                          |
| ---------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| Launch from Stroma                 | Yes                                                                                                                   |
| Mods when you start from Steam     | Yes, if you turn it on                                                                                                |
| **Own Saves** and **Own Settings** | Both                                                                                                                  |
| Needed beforehand                  | [UE4SS](https://www.nexusmods.com/hogwartslegacy/mods/942) for script mods and blueprint mods. Nothing for the others |

## Your First Mod

1. Install it from Nexus Mods, or drag its archive into the mod list
2. Does its page tell you to make a `~mods` folder, or to rename files so that they load last? Skip that part: Stroma does it for you
3. Press **Launch**

## Where Files Go

| In the archive                    | It goes to                                      |
| --------------------------------- | ----------------------------------------------- |
| `.pak`, `.ucas` and `.utoc` files | `Phoenix\Content\Paks\~mods`                    |
| Blueprint mods                    | `Phoenix\Content\Paks\LogicMods`                |
| A folder with `Scripts\main.lua`  | The `Mods` folder of your UE4SS                 |
| A folder with a `.uplugin` file   | `Phoenix\Mods`                                  |
| `Engine.ini` and `Input.ini`      | `Phoenix\Config`, see below                     |
| DLLs and ReShade                  | `Phoenix\Binaries\Win64`, beside the game's exe |

## Who Wins

The game decides by the names of the packed files, which is why many mods come with names like `zzz_MyMod_P`. With Stroma your mod list decides: **the lower mod wins**, whatever it is called. Where two mods change the same thing, Stroma gives their files other names for the game. The files in the mods stay as they are.

## Script Mods

- They need UE4SS. Install it as a mod like any other
- A script mod is on when it is on in your list. You don't have to edit `mods.txt`, and need no `enabled.txt`
- Older and newer versions of UE4SS look in different folders. Stroma puts the mods where yours looks

## Engine.ini Mods

Mods against stutter or fog often are just an `Engine.ini` that you should copy over your own. Install them like any other mod:

- Your own `Engine.ini` isn't touched, and with the mod switched off everything is as before
- Several of them work together. Where two say something else about one setting, the lower one wins, and the **Conflicts** view shows it
- What you wrote into your own `Engine.ini` counts more than any mod. Did you copy a mod's lines into it earlier? Take them out, or the mod in Stroma changes nothing there
- `GameUserSettings.ini` is left out: the game's settings menu writes that file itself

{% content-ref url="in-game-mods.md" %}
[Mods from the Game's Menu](in-game-mods.md)
{% endcontent-ref %}

{% content-ref url="problems.md" %}
[Hogwarts Legacy Problems](problems.md)
{% endcontent-ref %}
