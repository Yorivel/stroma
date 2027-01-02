---
description: By what you see
---

# Problems & Answers

## Three Things to Try First

1. **Play Without Mods.** If the game has the same problem without mods, it isn't the mods
2. **Check the flags** in the mod list. Rest on one to read what it means
3. **Look at the game's log.** Open **Output** (`Ctrl+Shift+U`) and pick your game in its list. It says what loaded and what didn't

{% hint style="info" %}
**One crash doesn't say who did it.** Games crash now and then without any mod. If it happens again in the same place, [let Stroma look for the mod](faulty-mod.md).
{% endhint %}

## The Game

| What you see                      | What to do                                                                    |
| --------------------------------- | ----------------------------------------------------------------------------- |
| It isn't in Stroma's list         | Stroma finds games installed through Steam. Install it there first            |
| "Wasn't Started"                  | [A Clean Game Folder](../play/clean-folder.md)                                |
| It starts without mods from Steam | Click the plug on its picture on Home, and look which profile is the main one |
| "The mods didn't come in"         | Launch it from Stroma again. Check your virus scanner's quarantine            |
| It crashes since you added mods   | [Find the Faulty Mod](faulty-mod.md): Stroma does it with a few starts        |
| It crashes since a game update    | [After a Game Update](../play/game-update.md)                                 |

## Mods

| What you see                              | What to do                                                                                                         |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| Stroma can't tell how to install it       | [Fix a Mod's Files](../mods/fix-files.md)                                                                          |
| It's on, but dimmed                       | Other mods win every one of its files. Move it lower                                                               |
| It's on, but nothing happens              | Look at its requirements, then right-click it and choose **Show in Game Log**                                      |
| You updated it, but nothing changed       | An older copy may be in the game's folder, put there by hand: right-click the game and choose **Check Game Files** |
| You moved or deleted something by mistake | `Ctrl+Z` for the list. Deleted mods are in Windows' Recycle Bin                                                    |

Something that only happens in your game? Its [own guide](../games/README.md) has a page for that.

## Stroma

| What you see                           | What to do                                                                                                   |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| It's locked                            | A game or tool is running. Close it, or press **Unlock**                                                     |
| **Mod Manager Download** does nothing  | Turn on **Mod Manager Download Opens Stroma** in the settings                                                |
| Your saves are gone                    | They aren't. The profile has **Own Saves**, or the other one does. The **Saves & Settings** view shows which |
| Files can't be dragged in from Windows | It runs as administrator, and Windows blocks that. Close it and start it the normal way                      |
| A part of the window is missing        | [The Window](../setup/window.md)                                                                             |

{% content-ref url="known-issues.md" %}
[Known Issues](known-issues.md)
{% endcontent-ref %}

{% content-ref url="report.md" %}
[Report a Problem](report.md)
{% endcontent-ref %}
