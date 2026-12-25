---
description: SKSE, plugins and the usual tools
---

# Skyrim Special Edition

## SKSE

Install SKSE from Nexus Mods like any other mod. As long as it's on, **Launch** starts the game through it. You don't copy anything into the game's folder.

## Plugins

![The Plugins view](../.gitbook/assets/plugins.png)

Skyrim has a second order besides your mod list: that of the plugins (`.esp`, `.esm`, `.esl`). It has a view of its own, **Plugins**, and each profile has its own.

| You want to        | Do this                              |
| ------------------ | ------------------------------------ |
| Change the order   | Drag, or `Alt+Up` and `Alt+Down`     |
| Turn one off       | Untick it. The rest of the mod stays |
| Take a change back | `Ctrl+Z`                             |

A plugin with a mark is missing something it needs, or loads before it. Right-click it, and the menu offers to put that right.

{% hint style="info" %}
**Two orders, two jobs.** The mod list decides who wins loose files. The Plugins view decides who wins what's inside plugins, and which `.bsa` archive counts. A loose file always wins over an archive.
{% endhint %}

## LOOT, SSEEdit and Others

Install the tool as a mod, or press **Add Tool...** in the **Tools** view, which offers the ones already on your PC. LOOT, SSEEdit, DynDOLOD, BodySlide, Nemesis, Pandora and others get the right name and arguments by themselves.

When LOOT changes the order, your profile takes it over. The notification says what changed and has **Undo**.

<details>
<summary>Something isn't right</summary>

| What you see                               | What to do                                                                               |
| ------------------------------------------ | ---------------------------------------------------------------------------------------- |
| SKSE isn't found                           | Look for its tick in the mod list, and use the version made for your version of the game |
| The game can't start with too many plugins | The top of the Plugins view counts them. Turn some off, or use light versions of them    |
| A plugin can't be dragged higher           | Master files load before the others. The label at the pointer says so                    |

</details>

{% content-ref url="../play/tools.md" %}
[Tools](../play/tools.md)
{% endcontent-ref %}

{% content-ref url="../mods/conflicts.md" %}
[Conflicts](../mods/conflicts.md)
{% endcontent-ref %}
