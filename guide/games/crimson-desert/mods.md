---
description: What works, and several mods in one file
---

# Mods for Crimson Desert

## What Works

| Kind of mod                                                         |                                                  |
| ------------------------------------------------------------------- | ------------------------------------------------ |
| Replaced files, like textures and models                            | Yes                                              |
| JSON data changes                                                   | Yes                                              |
| `.merge` and `.patch` files, for XML, CSS and the interface's pages | Yes                                              |
| ASI plugins (`bin64`)                                               | Yes                                              |
| Prebuilt packs (`.paz`, `.pamt`)                                    | Yes. Stroma takes their files out at the install |

Some mods need the game's DLC. Without it, Stroma leaves them out: the mod list marks them, and Stroma tells you when the game starts.

An add-on needs the mod it is for. While that one is off or missing, Stroma leaves the add-on out and marks it. Some mods also say which mods they go above or below: Stroma puts a new one there, and marks one that stands elsewhere. Right-click it for the fix.

## Several Mods, One File

Two mods that change different parts of the same file can both work: Stroma puts JSON changes, `.merge` and `.patch` files, and whole copies of the game's tables and texts together. Only when they change the same thing does the lower mod win, and the **Conflicts** view shows you where.

<details>
<summary>Example</summary>

Your list, from top to bottom: **Fat Stacks**, **No More Cooldowns and Infinite Durability For Items**

Both change the game's table of items with JSON.

- One changes how many of an item fit in a stack, the other how soon you can use it again → you get both
- You add another mod for bigger stacks below them. For each item that both of them change, the lower one wins

</details>

## A Mod From Before a Game Update

Some mods bring a whole XML file of the game, like its key bindings. If the game has added something to that file since, the mod's copy doesn't have it. Stroma puts it back in, and tells you once which entries it kept.

Did the mod leave an entry out on purpose, and you want it gone? Write it into the mod's file as a comment, like `<!-- <Key Name="Example"/> -->`, and Stroma leaves it out.

## Modules and Variants

One archive often has several parts:

- **Modules** can be on together. Tick the ones you want
- Of **variants** you pick one, like a colour or a strength

Press the gear beside the mod's name to change them later. You don't have to install it again.

{% hint style="info" %}
**Several `.json` files side by side, like `cost_25pct` and `cost_50pct`?** When they change the same things, Stroma asks which one to use. Is there one choice for the cost and another for the speed? Then you get a tick for each, and one of every kind can be on. Mods you installed with an older version of Stroma don't ask: install them again, or choose **Hide from the Game** on the files you don't want.
{% endhint %}

{% content-ref url="../../mods/install.md" %}
[Install Mods](../../mods/install.md)
{% endcontent-ref %}

{% content-ref url="../../mods/conflicts.md" %}
[Conflicts](../../mods/conflicts.md)
{% endcontent-ref %}
