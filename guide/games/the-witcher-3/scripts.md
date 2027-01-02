---
description: What Stroma merges, and who wins where it can't
---

# Scripts & Load Order

## Scripts Are Merged for You

Much of this game is written in scripts, and many mods bring a changed copy of the same one. The game would take a single copy. So Stroma compares each copy with the game's own before the game starts, and puts all the changes into one.

You don't have to do anything for it, and your mods' files stay as they are. **How Script Mods Work Together** in the Help menu shows it in three short steps.

## Two Mods Change the Same Lines

Then only one of them can have its way there: the mod **lower** in your list. Everything else of both still counts. The **Conflicts** view shows each such place under the script's name, also where two mods add a function of the same name. Stroma tells you once when a new one turns up at the start. To get the other one, move that mod below, or use **Always Win Over...**

{% content-ref url="../../mods/conflicts.md" %}
[Conflicts](../../mods/conflicts.md)
{% endcontent-ref %}

## Mods for an Earlier Version

A mod's copy of a script was made for the game as it was then. Stroma knows the scripts of the classic game (1.32), of 4.04, of the first Remaster, and of every version you play with it. It finds the one a copy was made from and adds what has changed since. So many old script mods work without an update of their own.

- Where a mod and the game's updates changed the same lines, the mod's are used, and Stroma tells you at the launch. Look for a new version of that mod
- Some old mods use things the game no longer has. Then the game can't use their scripts, whatever Stroma does

{% hint style="info" %}
A mod's page often has files for several versions. Take the one for yours, if there is one.
{% endhint %}

## The Order of Packed Files

Models, textures and most other things are packed in a mod's folder, and there the game goes by the folders' order. Stroma tells it yours: the lower mod wins, as everywhere. Your own `mods.settings` stays as it is and counts again when you play without Stroma.

The game's tables are an exception: the packed `.xml` and `.csv` files with its items, effects or weather. Stroma merges them as it does scripts, so several mods can change the same one. The **Conflicts** view shows the lines that two mods change differently.

## You Used Script Merger Before

Bring its result along: it is the folder `mod0000_MergedFiles`. Many mod lists have one too. As long as it is on in your list, the game gets its scripts, and Stroma merges the rest.

- **You add a mod that isn't in it:** you don't have to do anything. Stroma merges it into the finished scripts and tells you once. Where the two change the same lines, the finished scripts win, and **Conflicts** shows the place
- **You update or remove a mod that is in it:** switch `mod0000_MergedFiles` off. Stroma then merges all your mods anew. It can't tell such a change from something the merge's author left out on purpose
