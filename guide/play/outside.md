---
description: Your mods from Steam, a shortcut or another launcher
---

# Start It Outside Stroma

You can start your game from Steam or from a desktop shortcut and still have your mods. Stroma doesn't have to be open.

## Turn It On or Off

It is on for each game you add. Only a game whose anti-cheat may ban for mods stays off, and Stroma tells you so. To change it, click the plug on the game's picture on Home, or right-click the game and tick **Load Mods When Started Outside Stroma**.

{% hint style="warning" %}
**You play online?** Online modes can ban modded games. Turn it off before you play online, or use **Play Without Mods**.
{% endhint %}

| It is   | Started from Steam, the game       |
| ------- | ---------------------------------- |
| **On**  | plays the mods of its main profile |
| **Off** | plays without mods                 |

Some games need one more step in Steam. Stroma tells you when you turn it on, and the [game's guide](../games/README.md) shows how. No plug on the picture? Then this game can't do it yet.

It plays the mod list as you last saved it. A dot on the list's tab means there are changes to save with `Ctrl+S`.

{% hint style="info" %}
**The main profile, not the one you looked at last.** Its name is on the game's card on Home. Right-click another profile and choose **Set as Main Profile** to change it.
{% endhint %}

## The Notice

A small notice in the bottom right corner of the screen says which profile plays, then shrinks to an icon. It never shows over the game. **Don't Show Again** turns it off, and the setting **Notice When a Game Starts with Mods** turns it on again.

After a game update the notice asks first:

| Your answer           | What happens                                                        |
| --------------------- | ------------------------------------------------------------------- |
| **Play**              | Stroma gets the mods ready for the new version, and the game starts |
| **Play Without Mods** | The game starts without them, this time                             |
| **Cancel**            | The game doesn't start                                              |

## Online Games

{% hint style="warning" %}
**Online modes can ban modded games.** Turn this off, or use **Play Without Mods**, before you play online. Stroma warns you when it knows that a game's anti-cheat bans for mods.
{% endhint %}

<details>
<summary>What does Stroma put into the game's folder?</summary>

One small DLL of its own, and a note beside it that says what it is. The game loads it, and it brings your mods in.

- It's on → both stay there, except while you use **Play Without Mods**
- It's off → both are only there while you play from Stroma
- You remove the game from Stroma → both are gone

</details>

{% content-ref url="profiles.md" %}
[Profiles, Saves & Settings](profiles.md)
{% endcontent-ref %}

{% content-ref url="../games/README.md" %}
[Choose Your Game](../games/README.md)
{% endcontent-ref %}
