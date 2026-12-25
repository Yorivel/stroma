---
description: What to do when a mod or the game misbehaves
---

# Crimson Desert Problems

| What you see                                           | What to do                                                                                 |
| ------------------------------------------------------ | ------------------------------------------------------------------------------------------ |
| A mod is marked: it changes a file Stroma can't change | Only XML and CSS can be changed in parts. Ask the author for a version with the whole file |
| A mod does nothing after a game update                 | JSON changes are made for one version of the game. Look for an update of the mod           |
| A mod has only `.paz` and `.pamt` files                | These prebuilt packs don't work yet. Look for another version of the mod                   |
| Every start takes very long                            | A mod with thousands of data changes takes its time. Turn off the biggest one and compare  |

## Known Issues

- Script mods that look for their files in a numbered folder, like `0014`, don't find them. There is no way around it yet. [Follow it on GitHub](https://github.com/Yorivel/stroma/issues/79)

{% hint style="warning" %}
**Still on Stroma 0.50.0?** Don't choose **Move Them into the Shared Saves** for this game: that version can delete those saves for good. Update Stroma first, or use **Keep Them Aside**.
{% endhint %}

{% content-ref url="../../play/game-update.md" %}
[After a Game Update](../../play/game-update.md)
{% endcontent-ref %}

{% content-ref url="../../help/problems.md" %}
[Problems & Answers](../../help/problems.md)
{% endcontent-ref %}
