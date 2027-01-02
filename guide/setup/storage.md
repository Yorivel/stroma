---
description: Where mods live, how to move them and how to back them up
---

# Libraries & Storage

A library is a folder that holds your games' mods, profiles and downloads. Usually it's `StromaLibrary` on the game's drive. Choose **Storage** in the File menu to see them all, and what takes up space.

In the same menu, **Add Library...** makes one in a folder you pick, for example on a bigger drive. Did you install Windows again? **Find Libraries** brings back the ones on your drives.

## Move a Game's Mods

Drag the game onto another library, or right-click it and choose **Move to Library...**. The game itself stays where Steam put it.

On another drive, Stroma compares every copied file with its original before it deletes the old one. If the PC turns off meanwhile, start Stroma again: it finishes the move or takes it back, and tells you which.

{% hint style="info" %}
**Keep mods on the game's drive if you can.** It's the first place Stroma suggests.
{% endhint %}

## Back Up

Right-click a game and choose **Back Up...**. Everything goes into one plain `.zip`:

| Part                                 |                                                          |
| ------------------------------------ | -------------------------------------------------------- |
| Mods you made, and files you changed | Always                                                   |
| **Mods You Can Download Again**      | Ticked. Without them it's a [Lite backup](#lite-backups) |
| **Profiles**                         | Ticked. They have your order, and saves of their own     |
| **Downloads**                        | Not ticked. They're big, and you can get them again      |

**Back Up All Games...** in the File menu does all of them. The backups you made are listed at the bottom of the Storage page.

To bring one back, choose **Import Backup...** in the File menu.

{% hint style="warning" %}
**A backup on the same drive doesn't help when that drive breaks.** Copy the `.zip` somewhere else now and then.
{% endhint %}

## Lite Backups

A Lite backup leaves out the mods that Nexus Mods still offers, and notes how to put them together again. 800 MB of mods can become 3 MB.

Untick **Mods You Can Download Again**. Stroma asks Nexus Mods about each download, then tells you how big both kinds of backup would be. A mod goes in whole when it isn't on Nexus Mods, when you changed its files, or when its download is no longer on your PC.

**Import Backup...** restores it. Stroma first looks for every file:

- **Still on your PC:** used from there
- **On Nexus Mods:** downloaded. With a free account you press **Mod Manager Download** on each file's page
- **Nowhere:** Stroma names the mod and stops before it changes anything. **Choose Files...** takes the file from you, under any name, if it's the very same one. **Restore Anyway** goes on without it, so you don't get back all you had

No internet? Stroma says so, and you can still restore what is on your PC.

Mods without their files keep their place in the list, and the game starts without them. Right-click one and choose **Files > Get Its Files...** to see what is missing.

{% hint style="warning" %}
**A Lite backup depends on Nexus Mods.** Authors can take their files down. Make a full backup of a setup you can't lose.
{% endhint %}

## Another PC

- **A drive you plug in:** open `Library.stromalibrary` in its library folder, and Stroma adds it
- **A new PC:** make a backup, copy the `.zip` over and import it there

## Remove a Game

Right-click it and choose **Remove Game from Stroma...**. Its mods and profiles go to the Recycle Bin, and you can keep the downloads. The game itself stays installed.

<details>
<summary>Something isn't right</summary>

| What you see                      | What to do                                                                                                                 |
| --------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| A library isn't connected         | Its drive is missing. Plug it in, and it's back. **Remove Library from List...** takes it off the list and deletes nothing |
| A mod says it waits for its files | It comes from a Lite backup. Right-click it and choose **Files > Get Its Files...**                                        |
| Sizes look wrong                  | Right-click the game and choose **Recount Sizes**                                                                          |

</details>

{% content-ref url="../play/profiles.md" %}
[Profiles, Saves & Settings](../play/profiles.md)
{% endcontent-ref %}

{% content-ref url="update-uninstall.md" %}
[Update & Uninstall Stroma](update-uninstall.md)
{% endcontent-ref %}
