---
description: Two mods, one file. Who wins, and how to change it
---

# Conflicts

A conflict isn't an error. It only means that two mods bring the same file, and the game can use one of them. Often that's exactly what you want.

![Conflicts](../.gitbook/assets/conflicts.png)

## See Who Wins

Click a mod in the list. The others light up:

| Colour     | It means                                     |
| ---------- | -------------------------------------------- |
| **Green**  | This one wins files from the mod you clicked |
| **Red**    | This one loses files to the mod you clicked  |
| **Yellow** | Some of both                                 |

For the files themselves, open the **Conflicts** view, or right-click the mod and choose **Show Conflicts**.

## Change Who Wins

Move the mod you prefer **below** the other one. In the Conflicts view, right-click a file it loses and choose **Move Below**, and Stroma does it for you.

<details>
<summary>Example</summary>

Your list, from top to bottom: **HD Roads**, **Better Rain**

Both have `road_wet.dds`.

- As it is → the game uses **Better Rain**'s, because it is lower
- Drag **HD Roads** below **Better Rain** → the game uses **HD Roads**'s
- All their other files work as before. Only the shared one changes

</details>

## Files Inside Archives

Some games pack mods' files into archives of their own, and there the game's own rules decide, not your list. The **Conflicts** view shows these conflicts too, and a file's right-click menu changes who wins. How it works for your game is in its guide: see [Choose Your Game](../games/README.md).

## Compare Two Versions

Is it a text file, like a settings file? Right-click it and choose **Compare with** the other mod. You see both side by side, with the differences marked.

![Two mods, one text file](../.gitbook/assets/compare.png)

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
