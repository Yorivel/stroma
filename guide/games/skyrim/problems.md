---
description: What to do when a mod or the game misbehaves
---

# Skyrim Problems

| What you see                                | What to do                                                                                                                                  |
| ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| No mods when started from Steam             | Look for the plug on its picture, and for Stroma's line in Steam's Launch Options: see [Start It from Steam](README.md#start-it-from-steam) |
| Steam can't start the game                  | Did you uninstall Stroma? Take its line out of the Launch Options in Steam                                                                  |
| A message that SKSE isn't among the mods    | Some of your mods only work with SKSE. Press the button beside it: Stroma installs the right one, or switches yours on                      |
| SKSE isn't found                            | Look for its tick in the mod list. Is it for another version of the game, a launch offers the right one                                     |
| A message about the Address Library         | It is missing or too old for your version of the game. The button beside it installs the right one                                          |
| The game closes before the menu             | Look for marks in the **Plugins** view: a plugin without the one it needs does that                                                         |
| A plugin was made for the old Skyrim        | Most of it may work. Look on its mod page for a version for Special Edition                                                                 |
| A plugin is made for a newer version        | Update the game, or install Backported Extended ESL Support                                                                                 |
| A yellow mark that starts with "LOOT"       | LOOT's team knows something about that plugin: see [LOOT's Messages](plugins.md#loots-messages)                                             |
| The game can't start with too many plugins  | Stroma tells you when you launch, and the top of the Plugins view counts them. Turn some off, or use light versions of them                 |
| A plugin can't be dragged higher            | Master files load before the others. The label at the pointer says so                                                                       |
| Characters stand with their arms spread out | The animations aren't built. Run Nemesis or Pandora again, and turn on its output mod                                                       |

## When It Crashes

Install [Crash Logger](https://www.nexusmods.com/skyrimspecialedition/mods/59818) like any other mod. When the game crashes, it writes a log, and Stroma reads it for you:

- **"crashed in Example.dll, a file of the mod 'Example'":** start with that mod. Look for an update, or turn it off and see whether that ends it
- **"names 'A', 'B'":** they were at work at that moment, but it may be something else
- **"names none of your mods":** press **Show Crash Log**. The file is what others need to help you
- **Nothing:** the game crashed while it was closing. Some mods do that each time, and nothing is lost by it

Still no idea? [Find the Faulty Mod](../../help/faulty-mod.md) starts the game a few times and narrows it down.

{% content-ref url="plugins.md" %}
[Plugins](plugins.md)
{% endcontent-ref %}

{% content-ref url="../../play/game-update.md" %}
[After a Game Update](../../play/game-update.md)
{% endcontent-ref %}

{% content-ref url="../../help/problems.md" %}
[Problems & Answers](../../help/problems.md)
{% endcontent-ref %}
