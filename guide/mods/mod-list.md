---
description: On and off, order, separators, saving, undo and flags
---

# The Mod List

One list, one simple rule: **the lower mod wins**. When two mods change the same file, the game gets it from the one further down.

![A Skyrim profile: its mods in groups, with marks for who wins and what has an update](../.gitbook/assets/mod-list.webp)

## On and Off

Tick a mod to use it, untick it to leave it out. Nothing is installed or removed, so it's quick to try things. `Space` does the same from the keyboard.

## Order

Drag a mod to where you want it. A line shows where it lands. Pick several first with `Ctrl` or `Shift` and a click, and they move together.

![Three mods are picked and dragged into another group. Ctrl+Z puts them back](../.gitbook/assets/order.webp)

| Without dragging    | How                                                                           |
| ------------------- | ----------------------------------------------------------------------------- |
| One step up or down | `Alt+Up`, `Alt+Down`                                                          |
| Far away            | Right-click, **Move To**, then **Top**, **Bottom** or **Mod or Separator...** |

{% hint style="info" %}
**Can't drag?** Sort the list by **Priority** first. In any other order, "between these two mods" has no meaning.
{% endhint %}

## Several at Once

Pick mods with `Ctrl` or `Shift` and a click, then right-click one of them. What you choose is done to all: turn them on or off, move, update, track, endorse or delete them. `Space` turns them all on or off.

## A Mod of Your Own

Right-click the list and choose **New Mod...**, or a mod and **New Mod Above...**. Type its name in the new row. It starts empty. Open it to add files, or let a [tool](../play/tools.md) write into it.

## Names

`F2` renames a mod. Are some called after their file, like "Main File"? **Rename Mods to Their Nexus Pages...** in the Mods menu lists them with their pages' names. Untick the ones that should stay as they are.

## Separators

A separator is a heading you can fold. Right-click the list and choose **New Separator...**, or a mod and **New Separator Above...**, and drag mods under it.

<details>
<summary>Example</summary>

A list that stays easy to read:

- **Frameworks** — what other mods need
- **Gameplay**
- **Looks** — textures and models
- **Patches** — made to win over the mods they fix, so they go last

</details>

## Several Files of One Page

A page on Nexus Mods often has a main file and some optional ones. Each is a mod of its own in your list. When they're next to each other, they show as a group with the page's name, which you can fold.

- The group's tick turns all its files off, and on again the ones that were on
- Drag the group to move all its files, or use its right-click menu
- Drag one file out and it leaves the group. Drag it back beside the others and it joins again
- When you install another file of the page, it goes below the others, so it wins over them

Are a page's files in different places? Right-click one and choose **Bring Page's Files Together**. If that changes which mods win, Stroma tells you before it moves anything.

Groups show while the list is sorted by **Priority**.

## Change How It Looks

The **View** button is at the right above the list.

![The same list with pictures, as tiles, and as plain rows again](../.gitbook/assets/views.webp)

| Choose                      | To                                                                                                                                        |
| --------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| **View as List**            | One mod per row                                                                                                                           |
| **View as List with Icons** | The same, with each mod's picture in front. It comes from Nexus Mods. A mod that isn't from there shows a small package                   |
| **View as Grid**            | The pictures as tiles, in order from left to right. The number on a tile is its place, and the lower one still wins, so the higher number |
| **Groups on Cards**         | Show each separator and its mods on a card, or as a plain table                                                                           |
| **Column Headers**          | Show or hide the titles over the columns. Without them, the version is behind the mod's name                                              |
| **Columns**                 | Pick what shows beside each mod: notes, author, size and more                                                                             |
| **Sort By**                 | Sort inside each separator. **Load Order** brings back the order the game uses                                                            |
| **Reset View**              | Go back to how it was at first                                                                                                            |

It looks the same for all your games.

## Hide Mods That Are Off

Is your list full of mods you don't use now? Press **View** and choose **Hide Mods That Are Off**. You find it in the find box's filters too. It counts for this profile only.

- Above the list, Stroma says how many are hidden. Click there to show them again
- A mod you turn off stays in sight until you open the list again, in case it was a slip
- Hidden mods keep their place, also when you move others around them
- Searching for a hidden mod shows it

## Save

A dot on the list's tab means you changed something that isn't saved yet. Press `Ctrl+S`. When you close the tab or Stroma first, it asks whether to save, and **Don't Save** brings the list back as it was.

- **Launch Profile** saves for you
- Started from Steam, the game plays the list as you last saved it
- Installing, renaming and deleting mods happens at once. There is nothing to save

{% hint style="info" %}
**Rather not think about it?** Turn on **Auto Save Mod Lists** in the File menu.
{% endhint %}

## Undo

`Ctrl+Z` takes back your last change: order, on and off, separators and mod options. `Ctrl+Y` does it again. Stroma remembers the last 50 changes to each profile until you close it.

{% hint style="warning" %}
**Undo doesn't bring back deleted mods.** Those go to Windows' Recycle Bin instead. See [Delete & Clean Up](delete.md).
{% endhint %}

## Flags

Small icons beside a mod tell you something about it. Rest on one to read what.

| Flag           | It means                                                                                                                                                         |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Arrows, green  | The mod wins files that other mods have too                                                                                                                      |
| Arrows, red    | Other mods win files from it                                                                                                                                     |
| Arrows, yellow | Some of both                                                                                                                                                     |
| Warning        | It needs a look: a missing requirement, a place in the list its author doesn't want, files that don't fit the game, or a game update that touched the same files |
| Pencil         | You changed its files yourself                                                                                                                                   |

There are flags for updates and for mods you track or endorsed on Nexus Mods, too.

## Find a Mod

- **`Ctrl+F`** searches this list
- **`Ctrl+P`** jumps to any mod, and to any file of the game
- **Filter Mods**, in the Edit menu, shows only some of them: updates, conflicts, turned off, and more

{% content-ref url="conflicts.md" %}
[Conflicts](conflicts.md)
{% endcontent-ref %}

{% content-ref url="mod-window.md" %}
[A Mod's Page](mod-window.md)
{% endcontent-ref %}
