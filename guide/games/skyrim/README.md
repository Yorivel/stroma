---
description: SKSE, plugins and the usual tools
---

# Skyrim Special Edition

## At a Glance

| What                               | In this game                                         |
| ---------------------------------- | ---------------------------------------------------- |
| Launch from Stroma                 | Yes, through SKSE when you have it                   |
| Mods when you start from Steam     | Yes, after [one step in Steam](#start-it-from-steam) |
| **Own Saves** and **Own Settings** | Both                                                 |
| Needed beforehand                  | SKSE, for many mods                                  |

## Your First Mods

1. Install **SKSE64** from Nexus Mods like any other mod. Take the version made for your version of the game
2. Install **Address Library for SKSE Plugins**. Many SKSE mods need it
3. Install a mod you like. Stroma asks before it installs one that needs others, and can bring those along
4. Press **Launch**

As long as SKSE is on in your list, the game starts through it. You don't copy anything into the game's folder.

{% hint style="info" %}
**Is SKSE running?** Open the console in the game with the key above `Tab` and type `getskseversion`.
{% endhint %}

## Start It from Steam

Steam starts Skyrim without SKSE. For your mods, it has to go through Stroma, and that needs one line in Steam:

1. Click the plug on Skyrim's picture on Home and press **Copy Line and Open Steam**
2. In Steam, under **General**, paste the line into **Launch Options**
3. Press **Play** in Steam. Stroma opens and launches your main profile

Did you have something in there already? Put it after the line.

You can switch the plug off at any time and leave the line in: Skyrim then starts without mods.

{% hint style="warning" %}
**Take the line out before you uninstall Stroma.** Steam can't start Skyrim with it once Stroma is gone.
{% endhint %}

## Two Orders

Skyrim has two orders, and each profile has its own of both:

- **The mod list** decides who wins loose files
- **[Plugins](plugins.md)** decide the rest: what is inside plugins, and which archive counts

{% content-ref url="plugins.md" %}
[Plugins](plugins.md)
{% endcontent-ref %}

{% content-ref url="archives.md" %}
[Skyrim's Archives](archives.md)
{% endcontent-ref %}

{% content-ref url="tools.md" %}
[Skyrim's Tools](tools.md)
{% endcontent-ref %}

{% content-ref url="problems.md" %}
[Skyrim Problems](problems.md)
{% endcontent-ref %}
