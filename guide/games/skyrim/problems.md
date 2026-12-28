---
description: What to do when a mod or the game misbehaves
---

# Skyrim Problems

| What you see                                | What to do                                                                                                                                  |
| ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| No mods when started from Steam             | Look for the plug on its picture, and for Stroma's line in Steam's Launch Options: see [Start It from Steam](README.md#start-it-from-steam) |
| Steam can't start the game                  | Did you uninstall Stroma? Take its line out of the Launch Options in Steam                                                                  |
| A message that SKSE isn't among the mods    | Some of your mods only work with SKSE. Install it, or turn it on in the mod list                                                            |
| SKSE isn't found                            | Look for its tick in the mod list, and use the version made for your version of the game                                                    |
| A message about the Address Library         | It is missing or too old for your version of the game. Install or update it                                                                 |
| The game closes before the menu             | Look for marks in the **Plugins** view: a plugin without the one it needs does that                                                         |
| A plugin was made for the old Skyrim        | Most of it may work. Look on its mod page for a version for Special Edition                                                                 |
| A plugin is made for a newer version        | Update the game, or install Backported Extended ESL Support                                                                                 |
| The game can't start with too many plugins  | Stroma tells you when you launch, and the top of the Plugins view counts them. Turn some off, or use light versions of them                 |
| A plugin can't be dragged higher            | Master files load before the others. The label at the pointer says so                                                                       |
| Characters stand with their arms spread out | The animations aren't built. Run Nemesis or Pandora again, and turn on its output mod                                                       |

{% content-ref url="plugins.md" %}
[Plugins](plugins.md)
{% endcontent-ref %}

{% content-ref url="../../play/game-update.md" %}
[After a Game Update](../../play/game-update.md)
{% endcontent-ref %}

{% content-ref url="../../help/problems.md" %}
[Problems & Answers](../../help/problems.md)
{% endcontent-ref %}
