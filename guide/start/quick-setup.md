---
description: From the download to a running game with its first mod
---

# Quick Setup

{% hint style="info" %}
**Modded this game before?** That's fine. Stroma can [copy your setup from Mod Organizer 2 or Vortex](coming-from.md), and it helps you with files that are still in the game's folder.
{% endhint %}

## 1. Install Stroma

Download `StromaSetup.exe` from the [latest release](https://github.com/Yorivel/stroma/releases/latest) and run it. No administrator rights needed. Leave these two boxes ticked:

- **Open Nexus Mods download links with Stroma** — _Mod Manager Download_ on Nexus Mods then goes straight to Stroma
- **Add "Install with Stroma" to the right-click menu** — for `.zip`, `.7z` and `.rar` files you already have

## 2. Sign in

![The first start](../.gitbook/assets/first-start.png)

Press **Continue with Nexus Mods**. Your browser opens; copy your **Personal API Key** there, paste it into Stroma and press **Sign In**. Then pick a theme and press **Get Started**: Stroma walks you through the next steps.

The key is only for Stroma's test versions. Once Nexus Mods has registered Stroma, you sign in on their site in your browser instead.

No account yet? **Continue without Signing In** works too.

{% hint style="warning" %}
**Your API key works like a password.** Stroma keeps it in Windows' credential store and sends it only to Nexus Mods. Paste it only into Stroma, never into a chat, a screenshot or a bug report.
{% endhint %}

## 3. Add your game

Press your game's button on Home, or **Add a Game...** for every Steam game you have.

![Where the mods live](../.gitbook/assets/add-game.png)

Stroma asks where its mods should live. The first answer is right for most people. Then it compares the game's folder with what Steam installed:

| Stroma says                     | What to do                                                                                                                              |
| ------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| **Is as Steam Installed It**    | Press **Continue**                                                                                                                      |
| **Isn't as Steam Installed It** | Press **Clean Up**. The files Stroma ticked move to **Found Files**, where you can get them back. Or press **Not Now** and decide later |

[A Clean Game Folder](../play/clean-folder.md) explains the other choices.

Last, Stroma asks if your mods should also load when you start the game from Steam. **Turn On** is handy; for a game you play online, choose **Keep It Off**.

## 4. Install a mod

Press **Mod Manager Download** on a mod's Nexus Mods page. When it's there, press **Install**.

A tick in the list means the mod is on.

{% hint style="info" %}
**Tip** — Already have the file? Drag it from Windows onto the mod list.
{% endhint %}

## 5. Play

Press the play button at the top right of the mod list (**Launch Profile**, `Ctrl+F5`). The first start takes longer, because Stroma reads the game's files first.

That's it! Stroma locks itself while the game runs, so nothing changes under it, and shows what loaded.

<details>
<summary>Something isn't right</summary>

| What you see                              | What to do                                                                                                                                |
| ----------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| Your game isn't in the list               | Stroma finds games installed through Steam. Install it there first                                                                        |
| "Wasn't Started", with a list of files    | Press **Clean Up**, let Steam restore its own files, then **Check Again**. Or press **Play Anyway**: your mods go on top of what is there |
| The game runs without a mod               | Look for its tick, then at the flags beside its name: they show conflicts and missing requirements                                        |
| "Open a game to install the archive into" | Open the game in Stroma, then choose **Install with Stroma** again                                                                        |

</details>

{% content-ref url="../games/README.md" %}
[Choose Your Game](../games/README.md)
{% endcontent-ref %}

{% content-ref url="../mods/README.md" %}
[Mods](../mods/README.md)
{% endcontent-ref %}

{% content-ref url="../play/README.md" %}
[Play](../play/README.md)
{% endcontent-ref %}
