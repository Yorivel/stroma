---
description: Mods made for DMM work as they are
---

# Crimson Desert

Stroma reads mods made for DMM (Definitive Mod Manager). Install them like any other mod, and don't use DMM for the game at the same time.

## What Works

| Kind of mod                                  |                                         |
| -------------------------------------------- | --------------------------------------- |
| Replaced files, like textures and models     | Yes                                     |
| JSON data changes                            | Yes                                     |
| `.merge` and `.patch` files, for XML and CSS | Yes                                     |
| ASI plugins (`bin64`)                        | Yes. You don't need an ASI loader       |
| Prebuilt packs (`.paz`, `.pamt`)             | No. Look for another version of the mod |

## Several Mods, One File

Two mods that change different parts of the same file can both work: Stroma puts JSON changes and `.merge` and `.patch` files together. Only when they change the same thing does the lower mod win.

## Modules and Variants

One archive often has several parts. **Modules** can be on together; of **variants** you pick one. Press the gear beside the mod's name to change them later.

## Saves

**Own Saves** and **Own Settings** both work here.

<details>
<summary>Something isn't right</summary>

| What you see                                           | What to do                                                                                 |
| ------------------------------------------------------ | ------------------------------------------------------------------------------------------ |
| A mod is marked: it changes a file Stroma can't change | Only XML and CSS can be changed in parts. Ask the author for a version with the whole file |
| A mod does nothing after a game update                 | JSON changes are made for one version of the game. Look for an update of the mod           |

</details>

{% content-ref url="../mods/install.md" %}
[Install Mods](../mods/install.md)
{% endcontent-ref %}

{% content-ref url="../play/game-update.md" %}
[After a Game Update](../play/game-update.md)
{% endcontent-ref %}
