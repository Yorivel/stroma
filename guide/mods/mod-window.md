---
description: Look inside a mod, change its files, keep notes
---

# A Mod's Page

Double-click a mod, or press `Enter`. Its page opens on the right, and your list stays where it is.

![TrueHUD's page beside the list, on Files: one file was changed, one was added](../.gitbook/assets/mod-window.webp)

| Tab            | What it's for                               |
| -------------- | ------------------------------------------- |
| **Files**      | Everything in the mod, and what you changed |
| **Conflicts**  | Which files it wins and loses               |
| **Nexus Mods** | Its page, without opening your browser      |
| **Notes**      | Anything you want to remember about it      |

ReShade's page has a tab of its own: see [ReShade](../play/reshade.md).

## Keep It Beside What You're Doing

While the page is open, it follows you: go through the list with the arrow keys and compare one mod after the other. In the conflicts, the downloads or anywhere else outside the mod list, **Show Mod** opens it too, and leaves your tab as it is.

- Turn the mod on or off, or move it up and down, and watch the conflicts change
- See its conflicts, files, page and notes
- Pick a conflict: its two mods light up in the list, and **Let the Other Win** turns it round
- `Alt+Left` goes back to the mod before

**Go to Mod List** takes you to the mod's place in the full list. `Alt+Left` brings you back.

## Make It Large

Press `Ctrl+Enter` on a mod, or the button at the top right of its page. `Alt+Up` and `Alt+Down` go to the previous and the next mod, `Escape` brings your list back. In a very narrow window, a mod opens large by itself.

## Work on Its Files

The Files tab works like a file explorer: rename with `F2`, cut, copy, paste, delete, and drag files into another folder. You can paste from one mod into another as well.

**Files from Windows** go in the same way. Drag them onto a folder, or copy them in Windows and press `Ctrl+V`. The originals stay where they are.

{% hint style="info" %}
**A `.zip` dropped here** is copied into the mod as a file. To install it as a mod, drop it on the mod list instead.
{% endhint %}

## See What You Changed

| Letter | It means                |
| ------ | ----------------------- |
| **M**  | You changed this file   |
| **A**  | You added it            |
| **R**  | You moved or renamed it |

Your changes survive an update, if you want them to. See [Update Mods](update.md).

## Edit Settings

Many mods keep their settings in a text file. Double-click one in **Files**: it opens in a tab of its own. Change it and save with `Ctrl+S`.

![TrueHUD's settings file, open in a tab beside the mod's page](../.gitbook/assets/text-files.webp)

{% hint style="warning" %}
**Close the game first.** While it runs, its mods' files can't be changed.
{% endhint %}

{% content-ref url="update.md" %}
[Update Mods](update.md)
{% endcontent-ref %}

{% content-ref url="fix-files.md" %}
[Fix a Mod's Files](fix-files.md)
{% endcontent-ref %}
