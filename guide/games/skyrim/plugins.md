---
description: The order of .esp, .esm and .esl files
---

# Plugins

![A plugin that needs one which is off, and the menu that turns it on](../../.gitbook/assets/plugins.webp)

Many mods bring plugins: `.esp`, `.esm` and `.esl` files. The game loads them one after the other, and a later one wins. They have a view of their own, **Plugins**.

| You want to        | Do this                              |
| ------------------ | ------------------------------------ |
| Change the order   | Drag, or `Alt+Up` and `Alt+Down`     |
| Turn one off       | Untick it. The rest of the mod stays |
| Take a change back | `Ctrl+Z`                             |
| Keep your changes  | `Ctrl+S`, as for the mod list        |

A new plugin goes before the ones that need it. For a long list, let [LOOT](tools.md) sort it.

## Marked Plugins

A mark means that something the plugin needs isn't right. Right-click it, and the menu offers to fix that:

| It says                      | The menu offers                                |
| ---------------------------- | ---------------------------------------------- |
| It needs one that is off     | To turn that one on                            |
| It loads before one it needs | To move it below                               |
| It needs one that is missing | To turn on the mod that has it, if you have it |

You don't have the missing one? The mod's page on Nexus Mods says where to get it.

## LOOT's Messages

LOOT's team keeps a list of what is known about thousands of plugins: a patch that is missing, mods that don't go together, a plugin that needs cleaning. Stroma reads it for the plugins you have on, also without LOOT itself.

- What needs a look gets a yellow mark. Rest the pointer on it to read why
- The blue line at the top of the view opens all messages in a tab, with links to the pages they name
- Right-click a marked plugin and choose **Show LOOT's Messages** to go straight to its own

{% hint style="info" %}
These are tips, not faults: the game may run fine with them. Stroma looks for a newer list once a day while you use the view.
{% endhint %}

## Light Plugins

The game takes 254 full plugins. Light ones don't count towards those: they have places of their own. The view counts both for you.

{% content-ref url="tools.md" %}
[Skyrim's Tools](tools.md)
{% endcontent-ref %}

{% content-ref url="../../mods/mod-list.md" %}
[The Mod List](../../mods/mod-list.md)
{% endcontent-ref %}
