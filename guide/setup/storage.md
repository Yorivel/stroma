---
description: Where mods live, how to move them and how to back them up
---

# Libraries & Storage

A library is a folder that holds your games' mods, profiles and downloads. Usually it's `StromaLibrary` on the game's drive. Choose **Storage** in the File menu to see them all, and what takes up space.

## Move a Game's Mods

Drag the game onto another library, or right-click it and choose **Move to Library...**. The game itself stays where Steam put it.

{% hint style="info" %}
**Keep mods on the game's drive if you can.** It's the first place Stroma suggests.
{% endhint %}

## Back Up

Right-click a game and choose **Back Up...**. Everything goes into one plain `.zip`:

| Part          |                                                      |
| ------------- | ---------------------------------------------------- |
| Your mods     | Always                                               |
| **Profiles**  | Ticked. They have your order, and saves of their own |
| **Downloads** | Not ticked. They're big, and you can get them again  |

**Back Up All Games...** in the File menu does all of them. The backups you made are listed at the bottom of the Storage page.

To bring one back, choose **Import Backup...** in the File menu.

{% hint style="warning" %}
**A backup on the same drive doesn't help when that drive breaks.** Copy the `.zip` somewhere else now and then.
{% endhint %}

## Another PC

- **A drive you plug in:** open `Library.stromalibrary` in its library folder, and Stroma adds it
- **A new PC:** make a backup, copy the `.zip` over and import it there

## Remove a Game

Right-click it and choose **Remove Game from Stroma...**. Its mods and profiles go to the Recycle Bin, and you can keep the downloads. The game itself stays installed.

<details>
<summary>Something isn't right</summary>

| What you see              | What to do                                                                                                                 |
| ------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| A library isn't connected | Its drive is missing. Plug it in, and it's back. **Remove Library from List...** takes it off the list and deletes nothing |
| Sizes look wrong          | Right-click the game and choose **Recount Sizes**                                                                          |

</details>

{% content-ref url="../play/profiles.md" %}
[Profiles, Saves & Settings](../play/profiles.md)
{% endcontent-ref %}

{% content-ref url="update-uninstall.md" %}
[Update & Uninstall Stroma](update-uninstall.md)
{% endcontent-ref %}
