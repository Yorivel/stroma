---
description: Get the new version, or leave without losing anything
---

# Update & Uninstall Stroma

## Update

Stroma tells you when there is a new version, downloads it, and installs it when you press **Restart to Update** or quit. To look now, choose **Check for Updates...** in the Help menu.

What's new is in the [changelog](https://github.com/Yorivel/stroma/blob/main/CHANGELOG.md), and in the Release Notes tab after the update.

## Uninstall

Remove Stroma in Windows' settings, under Installed apps. It asks what else should go:

| Your answer                                   | What goes besides Stroma                                               |
| --------------------------------------------- | ---------------------------------------------------------------------- |
| **Keep Them**                                 | Nothing. Install Stroma again, and it's all there                      |
| **Remove Settings and Sign-In**               | Your settings and your Nexus Mods sign-in                              |
| **Remove Settings, Sign-In and Libraries...** | Those, and your mods, profiles and downloads. It asks for each library |

Your games stay installed, and Stroma's own file leaves their folders in every case. From then on they start without mods.

Does a profile have [saves of its own](../play/profiles.md)? The game doesn't find those without Stroma, so it offers **Copy Them to the Game**. None of the game's saves is replaced: one whose name is taken gets a new name. A file that can't have another name goes into `Saves from Stroma` in your Documents, and Stroma says so.

Did you set up a game in Steam, like Skyrim? Then it also asks whether to take that out of the game's **Launch Options**. Say yes: with Stroma's line in there, Steam can't start the game any more. Steam restarts for it.

{% hint style="warning" %}
**Saves made with mods may not load without them**, or things in them may be missing or broken. That goes for all saves you played with mods. Keep the original, or start a new game when you play without mods.
{% endhint %}

{% content-ref url="storage.md" %}
[Libraries & Storage](storage.md)
{% endcontent-ref %}
