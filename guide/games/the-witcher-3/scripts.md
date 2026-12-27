---
description: What Stroma merges, and who wins where it can't
---

# Scripts & Load Order

## Scripts Are Merged for You

Much of this game is written in scripts, and many mods bring a changed copy of the same one. The game would take a single copy. So Stroma compares each copy with the game's own before the game starts, and puts all the changes into one.

You don't have to do anything for it, and your mods' files stay as they are.

## Two Mods Change the Same Lines

Then only one of them can have its way there: the mod **lower** in your list. Everything else of both still counts. The **Conflicts** view shows each such place under the script's name. To get the other one, move that mod below, or use **Always Win Over...**

{% content-ref url="../../mods/conflicts.md" %}
[Conflicts](../../mods/conflicts.md)
{% endcontent-ref %}

## After a Game Update

A mod's copy of a script was made for the game as it was then. Stroma knows what the last update changed and adds it to the copy, so most script mods keep working. It tells you at the launch where a mod and the update changed the same lines: look for a new version of that mod.

## The Order of Packed Files

Models, textures and most other things are packed in a mod's folder, and there the game goes by the folders' order. Stroma tells it yours: the lower mod wins, as everywhere. Your own `mods.settings` stays as it is and counts again when you play without Stroma.

## You Used Script Merger Before

Bring its result along: it is the folder `mod0000_MergedFiles`. As long as it is on in your list, the game gets its scripts, and Stroma merges only the rest.

- Did you add, update or remove a mod whose scripts are in it? Switch it off. Stroma then merges all of them anew
