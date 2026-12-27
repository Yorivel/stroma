---
description: Many mods change the same scripts, and Stroma merges them
---

# The Witcher 3

This is about **The Witcher 3: Wild Hunt** from Steam, in its DirectX 12 version.

## At a Glance

| What                               | In this game                                                       |
| ---------------------------------- | ------------------------------------------------------------------ |
| Launch from Stroma                 | Yes                                                                |
| Mods when you start from Steam     | Yes, if you turn it on                                             |
| **Own Saves** and **Own Settings** | Both                                                               |
| Needed beforehand                  | Nothing. Script Merger and The Witcher 3 Mod Manager aren't needed |

## Your First Mod

1. Install it from Nexus Mods, or drag its archive into the mod list
2. Does its page tell you to run Script Merger, or to copy lines into the menu's files? Skip that part: Stroma does it for you
3. Press **Launch**

## Where Files Go

| In the archive                   | It goes to                            |
| -------------------------------- | ------------------------------------- |
| A folder like `modBetterTorches` | `Mods`                                |
| A folder like `dlcNewArmor`      | `dlc`                                 |
| Only a `content` folder          | A folder of its own in `Mods`         |
| ASI plugins, DLLs and ReShade    | `bin\x64_dx12`, beside the game's exe |

{% hint style="info" %}
**Settings a mod asks you to paste** into `input.settings` or `user.settings`, like its default keys, are still yours to add. Many mods let you choose their keys in the game's menu instead.
{% endhint %}

{% content-ref url="scripts.md" %}
[Scripts & Load Order](scripts.md)
{% endcontent-ref %}

{% content-ref url="problems.md" %}
[The Witcher 3 Problems](problems.md)
{% endcontent-ref %}
