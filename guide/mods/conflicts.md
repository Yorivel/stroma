---
description: Two mods, one file. Who wins, and how to change it
---

# Conflicts

A conflict isn't an error. It only means that two mods bring the same file, and the game can use one of them. Often that's exactly what you want.

![Skyland is clicked. In the list, the mods it loses to are green and the ones it wins over red](../.gitbook/assets/conflicts.webp)

## See Who Wins

Click a mod in the list. The others light up:

| Color      | It means                                     |
| ---------- | -------------------------------------------- |
| **Green**  | This one wins files from the mod you clicked |
| **Red**    | This one loses files to the mod you clicked  |
| **Yellow** | Some of both                                 |

For the files themselves, open the **Conflicts** view, or right-click the mod and choose **Show Conflicts**. Click a file there and its two mods light up in your list: green wins, red loses.

For Crimson Desert and The Witcher 3, Stroma joins what several mods change in one file, and for Hogwarts Legacy the `Engine.ini` of several mods. The Conflicts view then shows only the places where they contradict each other.

## Change Who Wins

Move the mod you prefer **below** the other one. Or let Stroma do it: double-click a mod, pick the conflict on its **Conflicts** tab and press **Let the Other Win**. Above the button it says who wins now, and why. `Ctrl+Z` takes it back.

In the Conflicts view, right-click a file it loses and choose **Move Below**, and Stroma does it for you.

<details>
<summary>Example</summary>

Two Skyrim mods, from top to bottom: **Static Mesh Improvement Mod** (SMIM), **Skyland Bits and Bobs**

Both remake the barrel you see in every cellar, `barrel01.nif`.

- As it is → you get **Skyland**'s barrel, because it is lower
- Drag **SMIM** below **Skyland** → you get **SMIM**'s, and the same goes for every other file both have
- What only one of them has works as before

</details>

## Always Let One Mod Win

Is the order right for most files, but one mod should win a few of them whatever happens? Give it a rule. Right-click the file, or the mod, and choose **Always Win Over...**

- Pick the other mod, and what the rule is for: **All files**, **A folder** or **A single file**
- The window lists every file that would come from another mod, before you add anything
- **Add Rule**, and it counts wherever the two mods are in the list

To change or remove a rule, right-click one of the two mods and look under **Conflict Rules**. Rules belong to the profile, and **Ctrl+Z** in the mod list takes them back like any other change.

<details>
<summary>Example</summary>

**SMIM** is above **Skyland**, and you want it to stay there. Only the lantern you like better in **SMIM**.

- Right-click `candlelantern01.nif` under **SMIM** and choose **Always Win Over...**
- **For**: A single file
- **Add Rule** → the lantern comes from **SMIM**, everything else as before

</details>

If two rules fit the same file, the more exact one counts: a file over a folder, a folder over all files.

## See Everything at Once

The button at the top of the **Conflicts** view, **Open in Editor**, opens all conflicts in a tab: every two mods that share files, the files by folder, and what decides each one. Type in the search to find a mod or a file.

Double-click two mods to see the winning one on the right, with its place in the list: move it or switch it off there, and the conflicts change in front of you.

Your rules are at the top, each with what it does now. A yellow one does nothing as it is, for example because its mod is gone. **Enter** changes a rule, **Delete** removes it.

The **...** menu takes rules over from another profile, or clears them all.

## Files That Are Merged

In some games, Crimson Desert for one, Stroma puts several mods' changes to one file together. Then you get what all of them change, and that is no conflict.

Only when two mods change the **same thing** in it can the game not have both. The **Conflicts** view shows exactly those places under the file: what the game gets, and what the other mod says. Move the mod you prefer below the other one, as with any file. Where that can't help, there is no **Move Below**, and the file's tooltip says why.

If a file can't be read, the view says so above the list, with **Try Again**: there may be more conflicts in that one.

## Files Inside Archives

Some games pack mods' files into archives of their own, and there the game's own rules decide, not your list. The **Conflicts** view shows these conflicts too, and for some games a rule for all files settles them. How it works for your game is in its guide: see [Choose Your Game](../games/README.md).

## Compare Two Versions

Is it a text file, like a settings file? Right-click it and choose **Compare with** the other mod. You see both side by side, with the differences marked.

![One settings file as two mods have it, side by side, with the differences marked](../.gitbook/assets/compare.webp)

## Ignore What Doesn't Matter

Two mods with a `readme.txt`? Right-click the file and choose **Ignore Conflict**. It stays out of the list and the flags, and the game still gets the same file as before. The eye at the top of the Conflicts view shows ignored ones again.

<details>
<summary>Something isn't right</summary>

| What you see                     | What to do                                                                                 |
| -------------------------------- | ------------------------------------------------------------------------------------------ |
| A mod is dimmed although it's on | Other mods win every one of its files, so it does nothing. Move it lower, or switch it off |
| A patch has no effect            | It has to be below the mods it patches                                                     |

</details>

{% content-ref url="mod-list.md" %}
[The Mod List](mod-list.md)
{% endcontent-ref %}
