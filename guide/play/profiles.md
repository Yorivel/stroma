---
description: Several setups for one game, each with its own saves
---

# Profiles, Saves & Settings

A profile is one setup of a game: which mods are on, and in which order. All profiles share the same installed mods, so a second one takes almost no room.

<details>
<summary>Example</summary>

- **Main** is your long playthrough
- **Test** is where you try new mods first
- **Light** has only a few fixes, for a friend who wants to play without surprises

</details>

## Make One

Right-click in the **Profiles** section of the side bar:

- **New Profile...** starts with every mod off
- **Duplicate Profile...** starts as a copy of the one you clicked

Each profile opens in a tab of its own, so you can switch between them with a click. To see two at once, [put them side by side](../setup/window.md#two-things-side-by-side).

{% hint style="info" %}
**One of them is the main profile.** Home's **Launch** and a start from Steam play that one. Right-click another and choose **Set as Main Profile** to change it.
{% endhint %}

## Lock One

Is a setup just right? Right-click its profile and choose **Lock This List**. Its mods and their order can't change by accident then. **Edit This List** takes the lock off again. Profiles made for a collection are locked by themselves: see [Collections](../nexus/collections.md#the-list-is-locked).

## Compare Two

Right-click one profile and choose **Select for Compare**, then the other and **Compare with Selected**. Both lists are side by side then, and what is the same is folded:

![Two profiles compared: some mods are only on the left, others are in another place](../.gitbook/assets/compare-profiles.webp)

| Color     | The mod is                                                  |
| --------- | ----------------------------------------------------------- |
| **Red**   | Only on the left                                            |
| **Green** | Only on the right                                           |
| **Blue**  | In both, at another place. It says where from, and where to |

Two versions of one mod, its options, conflict rules and Skyrim's plugins are compared too. `Alt+F5` goes to the next difference.

Want one of them in the other list as well? Press the arrow beside it, and the list on the right gets it. `Ctrl+Z` takes it back.

## Saves of Its Own

Normally all profiles use the game's saves. Right-click a profile and tick **Own Saves** to give it its own. Stroma asks how they start:

| Your answer                | What the profile gets                      |
| -------------------------- | ------------------------------------------ |
| **Start Empty**            | No saves: a new game                       |
| **Copy the Current Saves** | A copy of the shared saves as they are now |
| **Use the Kept Saves**     | The ones it had before, if you kept some   |

A saved game you download goes here too: see [Install Mods](../mods/install.md#saved-games).

**Own Settings** does the same for the game's settings, like graphics and keys, where the game keeps them in files.

{% hint style="warning" %}
**A profile's own saves only show up when that profile is the one playing.** Steam Cloud doesn't back them up, and neither does the game. Want one in the shared saves? Use **Copy Saves To**, then **Shared Saves**.
{% endhint %}

## Game Output of Its Own

What the game, its mods and tools write while you play goes to [Game Output](../start/how-it-works.md#what-the-game-writes), which all profiles share. If two profiles use the same mod with different settings, tick **Own Game Output** for one of them. From then on, what is written while that profile plays stays with it.

It can start empty, as a copy of the shared one, or as the one it had before.

## Back to Shared Saves

Untick **Own Saves**. Stroma asks what happens to them:

| Your answer                         | What happens                                                  |
| ----------------------------------- | ------------------------------------------------------------- |
| **Keep Them Aside**                 | They stay with the profile, for when you turn it on again     |
| **Move Them into the Shared Saves** | They join the others. Stroma asks before one replaces another |
| **Delete Them**                     | They go to the Recycle Bin                                    |

Not sure? **Keep Them Aside** is always safe. **Own Settings** and **Own Game Output** ask the same.

The **Saves & Settings** view shows the open profile's files, with a menu to copy, find or delete each one. Double-click a settings file to change it in Stroma. Close the game first: it writes that file too.

Each save remembers which mods it was made with. When some of them are off, gone or another version now, the view says so next to the save's name. Rest the pointer on it for the names. If mods are only off, the right-click menu turns them on.

{% hint style="info" %}
Stroma has to be open when the game starts, and it writes this down when the game ends. For saves from before that, it says that it doesn't know. In The Witcher 3 it knows the names for older saves too, as the game notes them itself.
{% endhint %}

### Copies of your saves

What a mod adds to a save, such as an item in your inventory, is gone once you play without the mod and save. Turning the mod on again doesn't bring it back. Only a save from before still has it.

So Stroma looks at your five newest saves each time the game starts. If mods they were made with are off, gone or another version now, it copies those saves first. You find them in **Saves & Settings** under **Copies**, for every profile. To play one again:

1. Turn its mods on again. The save's right-click menu does that
2. Right-click the copy, choose **Copy To** and pick where your saves are: **Shared Saves**, or a profile with its own

Stroma keeps about 20 copies and removes the oldest ones by itself. They take space in the game's folder in your library, under `Save Copies`.

In Skyrim, a yellow **!** marks a save that was made with plugins that aren't loaded now. Rest the pointer on it to see which ones and where they are. If you have them, the right-click menu turns them on. Do that before you load the save: whatever it has from a missing plugin is lost once you play on and save.

{% content-ref url="launch.md" %}
[Start the Game](launch.md)
{% endcontent-ref %}

{% content-ref url="../setup/storage.md" %}
[Libraries & Storage](../setup/storage.md)
{% endcontent-ref %}
