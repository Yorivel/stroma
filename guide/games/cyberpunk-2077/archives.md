---
description: Here the game decides, unless you do
---

# Who Wins in Archives

Most mods for Cyberpunk 2077 pack their files into an `.archive`. When two archives have the same file, the order of your list doesn't count: the game goes by the archives' names.

To choose for yourself, open the **Conflicts** view and right-click the mod you prefer:

- **Always Win Over...** — its files win over the other mod's from now on
- **Conflict Rules** — pick the rule there and choose **Remove Rule** to take that back

The game goes by whole archives, so only a rule for **All files** counts here, not one for a folder or a single file.

<details>
<summary>Example</summary>

You have two mods that change the same jacket: `a_red_jacket.archive` and `b_blue_jacket.archive`.

- As it is → the jacket is red, because the game reads **a** before **b**
- **Always Win Over...** on the blue one, with the red one as the other → it is blue

</details>

Loose files, like scripts and settings, follow your list as everywhere else: the lower mod wins.

{% content-ref url="../../mods/conflicts.md" %}
[Conflicts](../../mods/conflicts.md)
{% endcontent-ref %}
