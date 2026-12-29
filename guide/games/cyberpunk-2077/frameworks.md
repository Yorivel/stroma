---
description: The mods that other mods build on
---

# Frameworks

Most bigger mods for Cyberpunk 2077 need one or more of these. Install them from Nexus Mods like any other mod:

| Framework                     | What for                                            |
| ----------------------------- | --------------------------------------------------- |
| **Cyber Engine Tweaks**       | Mods written as scripts, and their menu in the game |
| **RED4ext**                   | Lets other frameworks reach into the game           |
| **redscript**                 | Changes to how the game plays                       |
| **ArchiveXL** and **TweakXL** | New clothes, cars and items. Both need RED4ext      |

A mod's page lists what it needs under requirements, and Stroma shows which of them you already have.

{% hint style="warning" %}
**They belong to one version of the game.** After a patch, wait for their updates before you play with mods again. See [After a Game Update](../../play/game-update.md).
{% endhint %}

## REDmods

REDmods are a kind of their own: a folder inside `mods`, with an `info.json`. Install them like any other mod and press **Launch**. Stroma puts them together with the game's own REDmod tool first, which takes up to half a minute after you changed something about them.

| What you need                                              | For which REDmods                                                                                 |
| ---------------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| The free **REDmod** DLC, in the game's properties in Steam | All of them                                                                                       |
| **REDmod 2.5 Deploy Fix** from Nexus Mods                  | Those with scripts. The game's own scripts for them are broken since version 2.5, for everyone    |
| **RED4ext**                                                | Those with scripts, when you also use **redscript** mods. Otherwise the redscript mods don't play |

**Do you start the game from Steam?** Then REDmods need `-modded` in its Launch Options. Stroma offers this once, after you played the game with a REDmod. You can also right-click the game on Home and choose **Set Up in Steam...**: Steam restarts, and Stroma adds it. If you have it in there already, there's nothing to do.

The lowest one in the mod list wins. When the tool can't use a REDmod, Stroma leaves it out, plays the others and tells you which one it was and why.

{% content-ref url="problems.md" %}
[Cyberpunk 2077 Problems](problems.md)
{% endcontent-ref %}

{% content-ref url="../../mods/update.md" %}
[Update Mods](../../mods/update.md)
{% endcontent-ref %}
