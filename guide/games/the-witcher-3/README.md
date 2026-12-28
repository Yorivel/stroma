---
description: Many mods change the same scripts, and Stroma merges them
---

# The Witcher 3

This is about **The Witcher 3: Wild Hunt** from Steam, in its DirectX 12 version.

## At a Glance

| What                               | In this game                                                       |
| ---------------------------------- | ------------------------------------------------------------------ |
| Launch from Stroma                 | Yes                                                                |
| Mods when you start from Steam     | Yes, if you turn it on                                             |
| **Own Saves** and **Own Settings** | Both                                                               |
| Needed beforehand                  | Nothing. Script Merger and The Witcher 3 Mod Manager aren't needed |

## Your First Mod

1. Install it from Nexus Mods, or drag its archive into the mod list
2. Does its page tell you to run Script Merger, or to copy lines into the menu's files? Skip that part: Stroma does it for you
3. Press **Launch**

## Where Files Go

| In the archive                   | It goes to                            |
| -------------------------------- | ------------------------------------- |
| A folder like `modBetterTorches` | `Mods`                                |
| A folder like `dlcNewArmor`      | `dlc`                                 |
| Only a `content` folder          | A folder of its own in `Mods`         |
| ASI plugins, DLLs and ReShade    | `bin\x64_dx12`, beside the game's exe |

## Keys and Menus

Many mods have keys of their own, and ask you to paste lines into `input.settings` or `dx12user.settings`. Where a mod brings those lines as a file, Stroma adds them when you launch the game:

- Only what you don't have yet is added, so keys you changed stay as you like them
- Your file as it was stays beside it, as `input.settings.before-mods.bak`
- Does a mod only show the lines on its page? Then add them yourself, or choose the keys in the game under **Settings**, **Key Bindings**

## Settings and Menus of the Game

Some mods change the game's own files in `bin\config`, like `visuals.ini` or `graphics.xml`. Stroma puts them together when you launch the game:

- What each mod changes goes in, also when several mods have the same file
- Do two mods give one setting different values? The mod further down the list counts, and **Conflicts** shows both values
- Nothing is changed in the game's folder

{% content-ref url="scripts.md" %}
[Scripts & Load Order](scripts.md)
{% endcontent-ref %}

{% content-ref url="problems.md" %}
[The Witcher 3 Problems](problems.md)
{% endcontent-ref %}
