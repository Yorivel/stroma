---
description: When a mod's files aren't where the game looks for them
---

# Fix a Mod's Files

Most mods go in by themselves. Now and then an author packs one in a way nobody could guess, and Stroma asks you to point the way.

The window opens by itself then. You can also open it any time: right-click a mod, then **Files** and **Choose Where Its Files Go...**. A download has it right in its menu.

## Point to the Right Folder

Find the folder whose contents belong in the game's folder, and press **Use as Game Folder** on it. The line at the bottom tells you at once whether the game can use the files.

<details>
<summary>Example</summary>

You install a Cyberpunk 2077 mod, and the archive looks like this:

```
Cool Mod v2
├── Read me first.txt
└── Main files
    └── archive
        └── pc
            └── mod
                └── cool.archive
```

Cyberpunk 2077 looks for a folder called `archive`. So the folder that holds it is the right one: press **Use as Game Folder** on **Main files**.

</details>

## Leave Files Out, or Move Them

- **Untick** what you don't want, such as pictures or a second version of the mod
- **Drag** files into another folder. Pick several with `Ctrl` or `Shift` first
- **New Folder...**, in a folder's right-click menu, makes one that's missing
- **Unpack** opens an archive inside the archive

{% hint style="info" %}
**Not sure?** Look at the mod's page. Authors usually write which folder goes where.
{% endhint %}

**Install Anyway** keeps the mod in your list even if the game can't use it yet. The game starts without it until you fix it.

{% content-ref url="install.md" %}
[Install Mods](install.md)
{% endcontent-ref %}
