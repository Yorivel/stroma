# Crimson Desert's mod formats

What a mod for Crimson Desert can contain, what Stroma makes of it, and where it goes a way of its own. For people who make mods, and for work on
Stroma's plugin. Players find what they need in the [guide](../guide/games/crimson-desert/mods.md).

Most of the game's mods are made for DMM (Definitive Mod Manager, by AerowynX), and most of these formats are its own. **As in DMM** means compared: small mods made for each
form, in DMM 5.6.5 and in Stroma. Where Stroma does something else, that is on purpose. How the code does it stands on top
of each file in [the plugin](../src-tauri/plugins/crimson-desert/README.md).

## The files of a mod

| In the archive                                                        | What Stroma makes of it                                                                      |
| --------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| `files\`, `raw\` or a pack group like `0012\` around the game's paths | Goes away; what is inside goes to its path in the game                                       |
| A prebuilt pack (`.pamt`, `.paz`)                                     | Its files are taken out of it, so they merge and show in Conflicts like any other            |
| `.asi`, `.dll`, `.addon64`, ReShade presets and shaders               | Goes beside the game's exe (`bin64\`), with its settings, folders and other helpers          |
| `dmm_pack.json`, or several folders that are each a mod               | Each folder is a module, switched on and off by itself. "(required)" in its name keeps it on |
| Folders with the same files in them                                   | Variants, of which one is used                                                               |
| `.json` files side by side that change the same things                | Variants too, or one of each kind. `dmm_always_on` in one: used beside whichever is chosen   |

Of an archive with the whole game folder in it, Stroma leaves out the game's own programs and libraries, DMM every library.

## Changes to the game's tables and texts: JSON, format 3

```json
{
  "format": 3,
  "targets": [
    {
      "file": "iteminfo.pabgb",
      "intents": [{ "op": "set", "entry": "Some_Helm", "key": 14510, "field": "max_stack_count", "new": 5 }]
    }
  ]
}
```

**As in DMM:** values, lists, whole records, `match`, `where` and `optional`; texts; the part table; `.app_xml`, `.sockets.xml` and character
descriptions, by path (`SocketList.Socket[1].Translation`) and with `add`. Also conditions the game has dropped since, records given as bytes of an older
game, and changes to a record that another mod adds. An item that only a DLC has can be sold by any shop: the shop is put into the DLC's table too.

**Several mods in one shop:** goods that a mod adds come before the trade goods, as in all of the game's shops. When a lower mod replaces the whole stock, that
stock counts, and **Conflicts** says what is lost. A change by position is then made in the new list, or left out where that is shorter, and the
start says so.

**Otherwise, on purpose**

- A copy of a record that stands above its original, or a record taken out again after it was added, makes DMM drop the whole table. Stroma leaves out that one
  change.
- An item the game has only once, in two shops: DMM takes it out of the second one. Stroma sells it there as an ordinary item, as the game does with a few of
  its own.
- A mod copies an item without giving the copy a name, and changes the original too: DMM changes the copy, Stroma the one that is named.
- A look of which a part doesn't fit is left out whole. DMM makes the rest of it.

**Not yet:** `.paac`, `.paatt` and `.pamhc` (attacks and other actions). The names of their fields have to come from the game, a mod or another free source
first ([#111](https://github.com/Yorivel/stroma/issues/111)). Fields that only DMM has
a name for (`raw_12`, `lookup_22`) work where a mod or a test has shown which one is meant. In both cases Stroma says what it couldn't make.

## Bytes of a file: JSON, format 2

**As in DMM:** `offset` with `original` and `patched`, also as the short form `{file, offset, original, patched}` inside `patches`; of a `preset_group` the first one in the
file is used, and Stroma says how many aren't. `signature` isn't looked at.

**Otherwise, on purpose**

- When some patches don't fit, DMM makes none of the mod's changes to that file. Stroma makes those that fit and says how many don't.
- `insert`, `entry` with `rel_offset`, and patches that make a table longer or shorter aren't used by DMM 5.6.5 either. Stroma says that the mod needs an
  update. In a file that isn't a table, a patch of another length works.

## Parts of a file: `.merge` and `.patch`

**As in DMM:** `.xml.merge`, `.xml.patch`, `.css.merge`, `.css.patch`, and `.html.patch` and `.thtml.patch` with `set`, `insert`, `insert-before` and `insert-after` at an
element's id. A look patch that misses part of its target is left out whole; in other files, what fits is made.

**Otherwise, on purpose**

- A section named in a `.xml.merge` (`<SocketList>`) is the one the file has. DMM puts a second one beside it, and adds elements again that are there.
- In a page, elements that are commented out are left alone, and what goes after an `<input>` goes behind it.
- `replace`, `delete` and `unset` in a page's patch, and `.html.merge`, aren't used by either. DMM passes over them without a word, Stroma says so.
- A list that says how many entries it has says the right number afterwards.

## Whole copies of a file

Copies of the same table, texts or XML file from several mods are compared with the game's own and put together. Where they contradict each other, the lower mod wins. Of
two copies of a page (`.html`), the lower one is used. Lists of action packages come together too, also what two mods put beside the same package.

A copy from before a game update doesn't take out what the update added ([#153](https://github.com/Yorivel/stroma/issues/153)). Older ones are brought up to the game's version:

- **Characters' looks from before 2.04** get the new names of their parts, the brows and lashes of the head, and the game's settings. DMM leaves a look out when a part of it is gone;
  Stroma takes out that part.
- **Files that 2.04 renamed** are used under both names. A `.prefab` that names renamed files isn't used, and Stroma says so.
- **Render passes** that would end the game while it loads give their settings to the game's own copy. DMM uses the game's whole file instead.

## Textures and sounds

- **Textures** of another size or format, and new ones, are served as the mod has them. Wrong lengths in the header, which image tools leave there, are cleared.
- **Sounds and voices** need no sound bank of their own: Stroma fits the game's to them. DMM does that for the languages, Stroma also for the shared
  ones and for sounds inside a bank. One language's voices stay that language's.

## What a mod says about itself

It can stand in `modinfo.json`, `manifest.json` or `mod.json`, in the file with the changes, or there in a `modinfo` block. Comments, commas at the end and missing
commas are fine. It is read when the mod is installed: after a change to it, install the mod again.

| It says                             | What Stroma does                                                                                                 |
| ----------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| Title, version, author, description | Shows them. The mod's page on Nexus Mods comes first                                                             |
| `requires_dlc`                      | Leaves the mod out without the DLC, also a JSON mod with a separate `modinfo.json`, which DMM still uses         |
| `requires`: the title of a mod      | Leaves this one out while that one is off or missing, unless the user ignores it                                 |
| `load_order`: `after`, `before`     | Puts a new mod there, and marks one that stands elsewhere, with the move in its menu. DMM moves JSON mods unseen |
| `load_order`: `conflicts_with`      | Warns in the mod list. DMM writes a line into its log                                                            |
| `load_order`: `priority`            | Nothing: the user's list has the order                                                                           |
| `load_order`: `conflict_override`   | Nothing, as in DMM 5.6.5                                                                                         |

Changes in a file that is called `mod.json`, `manifest.json` or `modinfo.json` are used, unless another file of the mod has some. DMM doesn't list such a mod.

## Compare with DMM again

With a new version of DMM: go through its release notes, and try what is new with a small mod.

- `python tools/live/dmm.py <lists.json>` has DMM mount lists of mods on a copy of the game (`--setup` makes the copy) and shows what comes out. The plugin's example `make` does the same
  in Stroma.
- One form in each mod, few mods in each list, and one that surely works in all of them: when a mod can't be written, DMM builds anew to find it, and it says why
  only when something else in that table applies.
- DMM takes what lies outside the copied packs for missing.

**What is no source:** DMM is watched from outside only, never opened or decompiled. Its parser (the `dmm-parser` repository) isn't used, neither the code nor the documents:
its licence restricts that in other tools. On December 27, 2026 some of those documents were opened. What came from them, two names of fields for actions, was
taken out again, and is to be found in another way.
