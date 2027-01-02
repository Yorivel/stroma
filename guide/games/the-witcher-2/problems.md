---
description: What to do when a mod or the game misbehaves
---

# The Witcher 2 Problems

| What you see                                                      | What to do                                                                                                                                                                      |
| ----------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Stroma says a mod has all of the game's scripts in one            | Its author put them into a single file, so they can't be merged with others. Put that mod below the other script mods to use its scripts alone, or above them to use the others |
| Stroma says the game's own `base_scripts.dzip` isn't the original | A mod was once copied over it. In Steam, verify the game's files, then install that mod in Stroma                                                                               |
| Two mods change the same thing                                    | The lower one wins. The **Conflicts** view shows the line                                                                                                                       |
| `fmod_event_net.dll` was not found, when you start from Steam     | `Launcher.exe` was replaced with a copy of `witcher2.exe` to skip the launcher, and that doesn't work from there. In Steam, verify the game's files                             |
| A mod's page says to put it into your documents                   | Install it in Stroma and skip that step, and the one in the game's launcher too                                                                                                 |
| A new adventure isn't in the game's main menu                     | Press **New Game** there: it's under **User Content**                                                                                                                           |

{% content-ref url="../../help/problems.md" %}
[Problems & Answers](../../help/problems.md)
{% endcontent-ref %}
