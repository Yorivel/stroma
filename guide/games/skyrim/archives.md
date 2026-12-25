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

Two mods change the same sword. **Old Steel** has it as a loose file, **Bright Blades** in its `.bsa`.

- As it is → the game uses **Old Steel**'s, wherever the two are in your list
- Moving **Bright Blades** lower changes nothing, because loose files win
- Turn **Old Steel** off → the game uses **Bright Blades**'s

</details>

{% content-ref url="plugins.md" %}
[Plugins](plugins.md)
{% endcontent-ref %}

{% content-ref url="../../mods/conflicts.md" %}
[Conflicts](../../mods/conflicts.md)
{% endcontent-ref %}
