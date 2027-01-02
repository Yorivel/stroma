---
description: From the download to a running game with its first mod
---

# Quick Setup

{% hint style="info" %}
**Modded this game before?** That's fine. Stroma can [copy your setup from Mod Organizer 2 or Vortex](coming-from.md), and it helps you with files that are still in the game's folder.
{% endhint %}

## 1. Install Stroma

Download [StromaSetup.exe](https://github.com/Yorivel/stroma/releases/latest/download/StromaSetup.exe) and run it. No administrator rights needed. Leave these two boxes ticked:

- **Open Nexus Mods download links with Stroma** — _Mod Manager Download_ on Nexus Mods then goes straight to Stroma
- **Add "Install with Stroma" to the right-click menu of .zip, .7z and .rar archives** — for mods you already have on your PC

## 2. Pick your game

The first time, Stroma shows the games it found on your PC. Click the one you want to mod first; you can add the others at any time with **Add a Game...** on Home. Did you use Mod Organizer 2 or Vortex before? Then **Bring My Mods Over** stands above them.

![The first start: the games Stroma found, as covers](../.gitbook/assets/first-start.webp)

Your game's mod list opens, still empty. It shows where your mods live, with **Change...** if you want them somewhere else.

Stroma compares the game's folder with what Steam installed, and only says something when it finds other files there. **Clean Up...** then moves the ones you tick to **Found Files**, where you can get them back. [A Clean Game Folder](../play/clean-folder.md) explains the other choices.

Your mods also load when you start the game from Steam or a shortcut. For a game you play online, [turn that off](../play/outside.md).

## 3. Sign in at your first download

Press **Browse Nexus Mods** in the empty list and pick a mod. The first time, Stroma asks you to sign in: press **Continue with Nexus Mods**. Your browser opens; copy your **Personal API Key** there, paste it into Stroma and press **Sign In**. The download then goes on.

The key is only for Stroma's test versions. Once Nexus Mods has registered Stroma, you sign in on their site in your browser instead.

{% hint style="warning" %}
**Your API key works like a password.** Stroma keeps it in Windows' credential store and sends it only to Nexus Mods. Paste it only into Stroma, never into a chat, a screenshot or a bug report.
{% endhint %}

## 4. Install a mod

With Nexus Mods Premium, the mod you picked downloads and installs by itself. With a free account its page opens in your browser: press **Mod Manager Download** there, and it arrives in Stroma and installs.

Did you start on the website instead? Then press **Install** when the download is there.

A tick in the list means the mod is on.

{% hint style="info" %}
**Tip** — Already have the file? Drag it from Windows onto the mod list.
{% endhint %}

## 5. Play

Under your first mods it says **Ready to play**: press **Play**. Later, use the play button at the top right of the mod list (**Launch Profile**, `Ctrl+F5`). The first start takes longer, because Stroma reads the game's files first.

That's it! Stroma locks itself while the game runs, so nothing changes under it, and shows what loaded.

<details>
<summary>Something isn't right</summary>

| What you see                              | What to do                                                                                                                                      |
| ----------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| Your game isn't in the list               | Stroma finds games installed through Steam. Install it there first                                                                              |
| "Wasn't Started", with a list of files    | Press **Clean Up** twice, let Steam restore its own files, then **Check Again**. Or press **Play Anyway**: your mods go on top of what is there |
| The game runs without a mod               | Look for its tick, then at the flags beside its name: they show conflicts and missing requirements                                              |
| "Open a game to install the archive into" | Open the game in Stroma, then choose **Install with Stroma** again                                                                              |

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
