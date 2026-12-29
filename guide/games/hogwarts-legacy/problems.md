---
description: What to do when a mod or the game misbehaves
---

# Hogwarts Legacy Problems

| What you see                                      | What to do                                                                                                                                                                                                                                                  |
| ------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A mod **needs UE4SS**                             | Install [UE4SS](https://www.nexusmods.com/hogwartslegacy/mods/942) as a mod, or switch it on                                                                                                                                                                |
| A script mod does nothing                         | After a game update, UE4SS often needs a new version first                                                                                                                                                                                                  |
| A mod **needs the .ucas and the .utoc**           | Its three files belong together, and one is missing. Download the mod again                                                                                                                                                                                 |
| An `Engine.ini` mod changes nothing               | Your own `Engine.ini` may say something else about the same setting, and it counts more. It is in `%LOCALAPPDATA%\Phoenix\Saved\Config\WindowsNoEditor`, or `Hogwarts Legacy` in place of `Phoenix`                                                         |
| A mod from the game's menu loses to one of yours  | Yours always win. [Move it to Stroma](in-game-mods.md#move-one-to-stroma), then its place in the list counts                                                                                                                                                |
| Your saves are gone and the game starts as if new | The game may have changed its saves folder, with or without Stroma: from `%LOCALAPPDATA%\Hogwarts Legacy\Saved\SaveGames` to `%LOCALAPPDATA%\Phoenix\Saved\SaveGames`. Close the game and copy the folder with the number from the old one into the new one |
| Two mods change the game's database               | Mods that bring `PhoenixShipData.sqlite` replace all of it, so only the lower one works. Look for a version that has both                                                                                                                                   |

{% content-ref url="../../help/problems.md" %}
[Problems & Answers](../../help/problems.md)
{% endcontent-ref %}
