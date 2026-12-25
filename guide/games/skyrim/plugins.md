---
description: The order of .esp, .esm and .esl files
---

# Plugins

![The Plugins view](../../.gitbook/assets/plugins.png)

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

## Light Plugins

The game takes 254 full plugins. Light ones don't count towards those: they have places of their own. The view counts both for you.

{% content-ref url="tools.md" %}
[Skyrim's Tools](tools.md)
{% endcontent-ref %}

{% content-ref url="../../mods/mod-list.md" %}
[The Mod List](../../mods/mod-list.md)
{% endcontent-ref %}
