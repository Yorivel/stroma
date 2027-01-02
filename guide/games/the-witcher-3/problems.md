---
description: What to do when a mod or the game misbehaves
---

# The Witcher 3 Problems

| What you see                                                                      | What to do                                                                                                                                                                                       |
| --------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| The game says **Some of your mods failed to load**                                | It couldn't use their scripts and switched them off. One mod often takes others along, so switch the oldest one off first, or look for its update. Stroma names them all once the game has ended |
| A mod is marked as not fitting the game's version                                 | It changes something the game no longer has. Look for an update, or switch it off. Does it say that a program is missing? Install that one, the Script Extender for example                      |
| A mod's keys do nothing                                                           | Its page may ask you to add lines to `input.settings`. Or choose the keys in the game: **Settings**, **Key Bindings**                                                                            |
| A mod for scripts has no effect                                                   | An old Script Merger result may have another version of it. Switch `mod0000_MergedFiles` off, and Stroma merges anew                                                                             |
| The game stops with a script error, and Stroma names a function that two mods add | One of them is an old Script Merger result. Switch `mod0000_MergedFiles` off, and Stroma merges anew                                                                                             |
| Two mods change the same thing                                                    | The lower one wins. The **Conflicts** view shows where                                                                                                                                           |

{% content-ref url="../../help/problems.md" %}
[Problems & Answers](../../help/problems.md)
{% endcontent-ref %}
