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

**Apartment Cats - Corpo Plaza** brings a cat into the apartment, and **Apartment Cats - Custom Cats** gives it another coat. Both have the file that says how the cat looks.

- As it is → it has the new coat, because the game reads `#ApartmentCatsCustoms_Corpo_BlackAndWhite.archive` before `#CorpoCat.archive`
- **Always Win Over...** on **Corpo Plaza**, with **Custom Cats** as the other → it has its first coat again

</details>

Loose files, like scripts and settings, follow your list as everywhere else: the lower mod wins.

{% content-ref url="../../mods/conflicts.md" %}
[Conflicts](../../mods/conflicts.md)
{% endcontent-ref %}
