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

1. Install a mod you like. Stroma asks before it installs one that needs others, and can bring those along: **SKSE64**, for many of them, and **Address Library for SKSE Plugins**
2. Press **Launch**. Is SKSE or the Address Library missing, or made for another version of the game? Stroma says so first, with a button that installs the right one

As long as SKSE is on in your list, the game starts through it. You don't copy anything into the game's folder.

{% hint style="info" %}
**Is SKSE running?** Open the console in the game with the key above `Tab` and type `getskseversion`.
{% endhint %}

## Start It from Steam

Steam starts Skyrim without SKSE. For your mods, it has to go through Stroma, and that needs one line in Steam:

1. After you first played it from Stroma, Stroma offers this by itself: choose **Set Up in Steam...**. At any other time, close your games and click the plug on Skyrim's picture on Home
2. Press **Set Up in Steam**. Steam restarts, and the line is in Skyrim's **Launch Options**. What you had in there stays
3. Press **Play** in Steam. Stroma opens and launches your main profile

You can switch the plug off at any time and leave the line in: Skyrim then starts without mods. To take it out, right-click Skyrim on Home and choose **Take Out of Steam...**.

<details>
<summary>Rather do it by hand?</summary>

Press **Do It by Hand** instead. Stroma copies the line and opens Steam: paste it into **Launch Options**, under **General**. Did you have something in there already? Put it after the line.

</details>

{% hint style="warning" %}
**The line has to go when Stroma goes.** Steam can't start Skyrim with it once Stroma is gone. The uninstaller offers to take it out.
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
