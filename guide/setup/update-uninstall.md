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

Did you set up a game in Steam, like Skyrim? Then it also asks whether to take that out of the game's **Launch Options**. Say yes: with Stroma's line in there, Steam can't start the game any more. Steam restarts for it.

{% hint style="warning" %}
**Does a profile have saves of its own?** The game can't find them without Stroma. Before you uninstall, untick **Own Saves** and choose **Move Them into the Shared Saves**, or copy the ones you want with **Copy Saves To**. See [Profiles, Saves & Settings](../play/profiles.md).
{% endhint %}

{% content-ref url="storage.md" %}
[Libraries & Storage](storage.md)
{% endcontent-ref %}
