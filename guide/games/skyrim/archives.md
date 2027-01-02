---
description: Who wins inside .bsa files
---

# Skyrim's Archives

Many mods pack their textures, models and sounds into a `.bsa`. It belongs to the plugin with the same name, and that decides who wins:

1. A loose file wins over every archive
2. Between two archives, the one whose plugin loads later wins
3. Between two loose files, the lower mod in your list wins

The **Conflicts** view shows all of them. Right-click a file that should win, and **Load A.esp After B.esp** turns it round.

<details>
<summary>Example</summary>

**SkyUI** has its menus in `SkyUI_SE.bsa`. **Dear Diary Dark Mode** gives them another look and brings the same files loose.

- As it is → you see Dear Diary's, wherever the two are in your list
- Moving **SkyUI** lower changes nothing, because loose files win
- Turn **Dear Diary Dark Mode** off → SkyUI's own look is back

</details>

{% content-ref url="plugins.md" %}
[Plugins](plugins.md)
{% endcontent-ref %}

{% content-ref url="../../mods/conflicts.md" %}
[Conflicts](../../mods/conflicts.md)
{% endcontent-ref %}
