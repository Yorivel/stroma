---
description: Bring your mods, profiles and order along
---

# Coming from MO2 or Vortex

Stroma can copy your setup from Mod Organizer 2 or Vortex. The other manager's own files stay as they are, so you can go back to it. Not enough room for a second set of mods? A setup of Mod Organizer 2 can be [moved instead](#copy-or-move), or [tried out](#try-out) first.

## Bring Your Setup In

The first time you start Stroma, press **Bring My Mods Over** beside your setup, tick your profiles and press **Copy**. **Get Started** in the Help menu opens that card again. Any other time:

1. Choose **Import from Another Mod Manager...** in the File menu
2. Pick the setup. Is it not in the list? Use **Choose Folder...** and show Stroma where Mod Organizer 2 or its instance is
3. Choose **Copy**, **Move** or **Try Out**, tick the profiles you want and confirm
4. Press **Show Report** in the message at the end. It names what needs a look, what didn't come along and why. **Show Import Report** in the File menu opens it again later

When you add a game that one of them has mods for, its empty mod list offers this too.

| Comes along                                                         | Doesn't                           |
| ------------------------------------------------------------------- | --------------------------------- |
| The mods, with their versions, Nexus Mods pages and your notes      | Vortex's choices for single files |
| Your profiles: their order, separators, and what is on              |                                   |
| The order of plugins, and which are on                              |                                   |
| Mod Organizer 2's Overwrite folder, as a mod                        |                                   |
| Mod Organizer 2's executables, as tools                             |                                   |
| Settings and saves that a profile of Mod Organizer 2 has of its own |                                   |

## Copy or Move

|                     | Copy                                  | Move                                                                                                                       |
| ------------------- | ------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| The other manager   | Stays as it is                        | Can't use the mods any more. Its profiles, lists and downloads stay                                                        |
| Room it needs       | As much as all the mods               | None, when Mod Organizer 2 and the game's Stroma library are on the same drive. Else as much as the largest mod, meanwhile |
| For                 | Mod Organizer 2 and Vortex            | Mod Organizer 2                                                                                                            |
| You stop it halfway | Import again: only the rest is copied | **Resume** goes on, also after a restart. **Cancel** leaves what was moved in Stroma                                       |

**Move** takes one mod after the other, and deletes the original only once all of the mod is in Stroma. On another drive every copied file is compared with its original first. So a power cut loses nothing: each mod is whole in one of the two places, and Stroma offers to go on at its next start.

Close Mod Organizer 2 while the mods move. If the drive with its mods is gone all at once, the move stops, and goes on when the drive is back. A mod that Stroma has to unpack first is copied, and its original stays: the import report names it.

**Going back:** press **Move Back...** in the import report. The mods return to Mod Organizer 2 with what you changed in them, to their old places in its lists. What you changed in those lists meanwhile stays. If Stroma can't tell where a file you added belongs, that mod stays in Stroma and is named. This needs the folder `Moved Here` in the game's library folder, so delete that only when you are sure that you stay.

## Try Out

Do you only want to see your mods in Stroma first? **Try Out** takes almost no room and nearly no time: Stroma and Mod Organizer 2 share the mods' files. It works where the mods of Mod Organizer 2 and the game's Stroma library are on the same drive.

What the game and its tools write while you play through Stroma doesn't touch the shared files, and neither does Stroma. But a program that you open a mod's file with, or a tool you start from Mod Organizer 2, may change a file in both. So use it for a while only. **Try Out** in the status bar stays there until you choose:

| Choose                     | What happens                                                                                                                                                                      |
| -------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Keep Only in Stroma...** | The mods leave Mod Organizer 2, as with **Move**, and **Move Back...** still works afterwards. A mod that isn't the same in both by now stays there too                           |
| **Keep in Both...**        | Stroma gets files of its own. Needs as much room as a copy                                                                                                                        |
| **Stop Trying...**         | The mods leave Stroma. Mod Organizer 2 has them as before. A mod that you changed in Stroma stays, as does one that Mod Organizer 2 no longer has in full. Your profiles stay too |

{% hint style="warning" %}
**Still using Vortex for this game?** Vortex puts its mods into the game's folder. Before you play with Stroma, press **Take Vortex's Mods Out** in the import report, or **Purge Mods** in Vortex. Otherwise the game gets them twice. Vortex keeps its own copies either way.
{% endhint %}

If the game had no mods in Stroma yet, the profile you used last in the other manager becomes its [main profile](../play/profiles.md): the one that starts from Home, Steam and a shortcut.

## Mods You Edited

After the import Stroma compares your mods with the archives they came from. This runs by itself while you go on, and **Cancel** stops it. The import report then shows:

| In the report                              | What to do                                                                                                                         |
| ------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------- |
| A mod that isn't as its archive has it     | Did you change it yourself? Press **Keep as My Edits**. Stroma then asks before [an update](../mods/update.md) replaces your files |
| A mod whose installer choices aren't known | It works as it is. Press **Choose Again...** if you want updates to remember your choices                                          |
| Mods that aren't compared yet              | Press **Compare Now**. It goes on where it stopped                                                                                 |

A mod can only be compared while its archive is still on your PC.

## What Is Called What

| Mod Organizer 2     | Stroma                                                                         |
| ------------------- | ------------------------------------------------------------------------------ |
| Left pane           | [The mod list](../mods/mod-list.md). The lower mod wins, as you know it        |
| Right pane, Plugins | The **Plugins** view, for games that have plugins                              |
| Right pane, Data    | The **Explorer** view: the game's folder as the game sees it                   |
| Overwrite           | **Game Output**, a row in the mod list                                         |
| Executables         | The **Tools** view                                                             |
| Root Builder        | Nothing to set up. What is in a mod's `Root` folder goes beside the game's exe |

| Vortex                  | Stroma                                                        |
| ----------------------- | ------------------------------------------------------------- |
| Deploy Mods, Purge Mods | Nothing to press. The mods are only there while the game runs |
| Rules between two mods  | Their order in the list: the lower mod wins                   |
| Staging folder          | The game's folder in a `StromaLibrary`                        |
| Dashboard               | **Tools**, and **Home** for your games                        |

<details>
<summary>Something isn't right</summary>

| What you see                                | What to do                                                                                                                                                         |
| ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| A mod is marked after the import            | Choose **Filter Mods** in the Edit menu, then **Needs Fixing**. It shows the mods whose files Stroma couldn't place: see [Fix a Mod's Files](../mods/fix-files.md) |
| There isn't enough room                     | Choose [Move](#copy-or-move), or move the game to a library on another drive first: see [Libraries & Storage](../setup/storage.md)                                 |
| The setup is for a game Stroma doesn't find | Stroma works with games installed through Steam                                                                                                                    |

</details>

{% content-ref url="how-it-works.md" %}
[How Stroma Works](how-it-works.md)
{% endcontent-ref %}

{% content-ref url="../mods/mod-list.md" %}
[The Mod List](../mods/mod-list.md)
{% endcontent-ref %}
