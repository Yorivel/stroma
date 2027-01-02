---
description: Leftovers from other mods, and what you can do with them
---

# A Clean Game Folder

Stroma adds your mods while the game runs. Mods that are already in the game's folder load beside them, and two that change the same part of the game can crash it. So Stroma looks at the folder when you add a game and before you play.

You can check it yourself at any time: right-click the game and choose **Check Game Files**.

## If Stroma Finds Something

{% hint style="warning" %}
**Your current setup may not work the same again.** Clean Up takes the ticked files out of the game's folder. You can put them back, but once the game is updated, old mods and changed game files may no longer fit. If you edited game files yourself, Steam puts its own version back, and your edits are only in Stroma's copy.
{% endhint %}

You see a list of the files: extra ones, changed ones, missing ones. Tick the ones to take out, then pick what happens to them.

| Your choice             | What happens                                                                                                                 | Good for                           |
| ----------------------- | ---------------------------------------------------------------------------------------------------------------------------- | ---------------------------------- |
| **Move to Found Files** | They leave the folder, and Stroma keeps them for you                                                                         | Most people. You can put them back |
| **Move to Game Output** | The game still gets them, but from Stroma. A copy stays in Found Files. The game's own files that were changed only go there | A setup you want to keep playing   |
| **Delete for Good**     | They are gone, without a copy                                                                                                | A fresh start                      |

Then press **Clean Up**. The button now says what it will do, such as **Move 12 Files?**. Press it again to go ahead, or **Escape** to go back.

If the game's own files are missing, or you ticked all the changed ones, Steam restores them. Wait until it's done, then press **Check Again**. As long as a changed file stays, Steam isn't asked, as it would replace that one too.

{% hint style="warning" %}
**Delete for Good can't be undone,** not even from the Recycle Bin. Files that look like saves always stay.
{% endhint %}

## If Stroma Doesn't Support Your Game Yet

Then Stroma only shows you what it found, and doesn't take anything out. It can't start the game with your mods yet, so what you play with now has to keep working. [Add Your Game](../games/add-a-game.md) says how to ask for it.

## Or Play Anyway

Happy with your folder as it is? Press **Play Anyway** when you start the game. Your Stroma mods go on top of what's there, and Stroma doesn't stop you again. It only tells you when something new turns up.

One file may have to move: if another program's file is where Stroma's own goes, it goes to Found Files. Stroma says so before you press the button.

If something doesn't work later, clean up first.

## A Mod's File Isn't Used

Sometimes the folder wins over a mod: if it has another version of a mod's DLL, the game takes that one, and the mod seems broken. Most often it's a copy somebody once put there by hand. Stroma marks the mod in the list and asks before the start:

- **Check Game Files** shows what isn't from Steam, so you can take the old copy out
- **Play Anyway** starts the game as it is. You aren't asked about this file again

## Get Files Back

What was moved out is in **Found Files**, at the bottom of the **Explorer** view. It's folded at first, and only there if there is something in it. Double-click a text file to read it. For the rest, right-click a file, or a whole clean-up:

- **Put Back** returns it to where it was. Stroma asks before it replaces anything
- **Make a Mod**, for a whole clean-up, turns it into a mod you can switch on and off
- **Reveal in File Explorer** shows it in Windows
- **Delete** moves it to the Recycle Bin

{% hint style="info" %}
**Coming from Vortex?** Its files aren't ticked. Press **Take Vortex's Mods Out** under the list instead, twice: it removes only what Vortex still has a copy of, brings the game's own files back, and moves the rest to **Found Files**. Close Vortex first. **Deploy Mods** in Vortex puts its mods back.
{% endhint %}

<details>
<summary>Something isn't right</summary>

| What you see                            | What to do                                                                                                          |
| --------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| You want to be really sure              | After a clean check, **Read Every File** looks into every file, not only the ones that changed since the last check |
| A file couldn't be moved                | Something is using it. Close the game and its tools, then try again                                                 |
| "Steam has no list of the game's files" | The game starts all the same. In Steam, **Verify integrity of game files** brings the list back                     |

</details>

{% content-ref url="launch.md" %}
[Start the Game](launch.md)
{% endcontent-ref %}

{% content-ref url="../start/coming-from.md" %}
[Coming from MO2 or Vortex](../start/coming-from.md)
{% endcontent-ref %}
