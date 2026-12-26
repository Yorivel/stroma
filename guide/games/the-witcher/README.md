---
description: Loose files find their place
---

# The Witcher

This is about **The Witcher: Enhanced Edition**, the first game.

## At a Glance

| What                           | In this game                                                             |
| ------------------------------ | ------------------------------------------------------------------------ |
| Launch from Stroma             | Yes                                                                      |
| Mods when you start from Steam | Yes, if you turn it on                                                   |
| **Own Saves**                  | Yes                                                                      |
| **Own Settings**               | No. The game keeps them in Windows' registry, so all profiles share them |
| Needed beforehand              | Nothing                                                                  |

## Your First Mod

1. Install it from Nexus Mods, or drag its archive into the mod list
2. Does its page tell you to copy files into `Data\Override`? Skip that part: Stroma does it for you
3. Press **Launch**

## Where Files Go

| In the archive                                   | It goes to                      |
| ------------------------------------------------ | ------------------------------- |
| Loose files, like textures, models and dialogues | `Data\Override`                 |
| Adventures (`.adv`)                              | `Data\Modules`                  |
| A folder of the mod's own                        | `Data` or its Override          |
| ReShade and ENB                                  | `System`, beside the game's exe |

## Same Name, Different Folder

The game finds a mod's files by their name alone, whatever folder they are in. So a large pack and a small mod can bring the same model in different folders, and only one of them counts. Stroma gives the game the one of the mod **lower** in your list, and the **Conflicts** view shows where the other one has its own.

- Put large packs **above** the single models and textures you want to see instead of theirs
- A mod is dimmed although it's on? A lower one brings everything it has

{% content-ref url="problems.md" %}
[The Witcher Problems](problems.md)
{% endcontent-ref %}

{% content-ref url="../../mods/conflicts.md" %}
[Conflicts](../../mods/conflicts.md)
{% endcontent-ref %}
