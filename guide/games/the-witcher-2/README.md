---
description: Script mods that used to work one at a time, merged by Stroma
---

# The Witcher 2

This is about **The Witcher 2: Assassins of Kings Enhanced Edition** from Steam.

## At a Glance

| What                               | In this game                                          |
| ---------------------------------- | ----------------------------------------------------- |
| Launch from Stroma                 | Yes                                                   |
| Mods when you start from Steam     | Yes, if you turn it on                                |
| **Own Saves** and **Own Settings** | Both                                                  |
| Needed beforehand                  | Nothing, and no compilation or merged version of mods |

## Your First Mod

1. Install it from Nexus Mods, or drag its archive into the mod list
2. Does its page tell you to replace `base_scripts.dzip`, and to keep a copy of the old one? Skip that part: Stroma does it for you
3. Press **Launch**

## Scripts Are Merged for You

Most mods that change how the game plays bring the same file, `base_scripts.dzip`, with all of the game's scripts in it. The game can only use one. That's why people picked a single mod, or looked for a compilation that had all they wanted.

Stroma finds out what each mod changed and puts all of it into one file before the game starts. Your mods and the game's own file stay as they are. **How Script Mods Work Together** in the Help menu shows it in three short steps.

<details>
<summary>Example</summary>

Each of these three brings its own `base_scripts.dzip`: **Project Mersey**, a pack of fixes, **GUI Tweaks** for the menus, and **Zoom In-Out Camera**.

- Turn all three on → you get all three
- Where two of them change the same line, the lower one in your list wins there. The **Conflicts** view shows the place

</details>

A compilation still works, also beside mods that are in it already.

## Mods for Your Documents

Some pages tell you to put a folder into `Documents\Witcher 2\UserContent` and to tick it in the game's launcher. Skip both: install the mod in Stroma, and the game finds it. Nothing is put into your documents, and what you have there yourself still works.

- Their scripts are merged with those of your other mods
- New adventures are in the game under **New Game**, then **User Content**

## Two Mods, the Same File

Where two mods bring the same file, the lower one in your list wins, also when the file is inside a package (`.dzip`). Forget the advice to rename packages so that they load last: move the mod down instead. The **Conflicts** view shows each such file.

Files in the game's last patch, `ZZ_UPatch.dzip`, are an exception: a mod's package in `CookedPC` doesn't replace them, as without Stroma. Only one whose own name comes after the patch's does, such as `_my_mod.dzip`.

## Where Files Go

| In the archive                                             | It goes to                    |
| ---------------------------------------------------------- | ----------------------------- |
| Packages (`.dzip`), texts and voices                       | `CookedPC`                    |
| A folder the game has there, like `items` or `globals`     | The same one in `CookedPC`    |
| Single scripts (`.ws`), which the game can't read that way | Stroma merges them in as well |
| A folder with `pack0.dzip` or `scripts.dzip`               | `UserContent`, in the mod     |
| DLLs, dgVoodoo and ReShade                                 | `bin`, beside the game's exe  |

{% content-ref url="problems.md" %}
[The Witcher 2 Problems](problems.md)
{% endcontent-ref %}

{% content-ref url="../../mods/conflicts.md" %}
[Conflicts](../../mods/conflicts.md)
{% endcontent-ref %}
