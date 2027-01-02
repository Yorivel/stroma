---
description: Programs that need to see your mods
---

# Tools

Save editors, body sliders, load order sorters: some programs only work when they see the game **with** your mods. Start them from the **Tools** view (`Ctrl+Shift+D`), and they do.

![The Tools view with SSEEdit, DynDOLOD and BodySlide, and BodySlide's menu](../.gitbook/assets/tools.webp)

## Add One

| The program is                            | Do this                                                                                     |
| ----------------------------------------- | ------------------------------------------------------------------------------------------- |
| Somewhere on your PC                      | Press **Add Tool...** and pick its `.exe`                                                   |
| Part of a mod you installed               | Right-click the mod, then **Files**, **Use as a Tool** and **Run from Its Own Folder**      |
| One that has to sit beside the game's exe | The same, with **Run from the Game's Folder**. The game sees its files then, like any mod's |

Then press its play button, or right-click it and choose **Run**.

## What You Can Change

Right-click a tool:

- **Sees the Mods** can be turned off for a program that doesn't need them. It can then run beside the game
- **Edit Arguments...** and **Change Start Folder...** are for tools whose page asks for them
- **Choose Output Mod...** says where its files go

{% hint style="info" %}
**Where do its files go?** Into **Game Output**, unless you choose a mod. For a tool that builds files the game needs, pick **New Mod** there: then you can turn its work on and off.
{% endhint %}

<details>
<summary>Something isn't right</summary>

| What you see             | What to do                                                                          |
| ------------------------ | ----------------------------------------------------------------------------------- |
| The tool can't start     | The game, or another tool that sees the mods, is running. Close that first          |
| It ends right away       | The notification says so. **Show Output** has its log                               |
| It doesn't find the game | See its page for the arguments it needs, and put them in with **Edit Arguments...** |

</details>

{% content-ref url="../start/how-it-works.md" %}
[How Stroma Works](../start/how-it-works.md)
{% endcontent-ref %}

{% content-ref url="../games/README.md" %}
[Choose Your Game](../games/README.md)
{% endcontent-ref %}
