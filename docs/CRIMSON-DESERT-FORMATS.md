# Crimson Desert: what DMM does with a mod, and Stroma

Every way a mod can ask something of Definitive Mod Manager (DMM), and where Stroma stands. A gap is work, also when no mod at
hand uses the form. Sources: DMM's public description and release notes (1.1.6 to 5.6.5), the mods themselves, and mods made
for a test and mounted in DMM, watched from outside (`tools/live/dmm.py`). DMM is never opened or decompiled, and none of its
code is used. What counts is that the mods work: how is Stroma's own choice. Where the knowledge of the game itself comes from:
"Where it comes from" in `src-tauri/plugins/crimson-desert/README.md`.

**Not a source: DMM's parser** (the `dmm-parser` repository), neither its code nor its documents. Some of its documents were opened
on 2026-12-27. The work since then was gone through: one thing came from them, two field names for attack and action files (`5dd5528`,
in no release), and it is taken out until the game, a mod or another free source gives them.

**Same**: compared, or tried in both. **On purpose**: different, with the reason. **Open**: missing, or not looked at yet.
With a new DMM version, go through its release notes and add what is new.

## Changes to tables and texts (JSON, format 3)

| Form                                                                                | State                                                                                                                                                                                                                                                               |
| ----------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Changes, lists, records, `match`, `where`, `optional`, texts, the part table        | Same (#7, #50; the log has the few differences on purpose)                                                                                                                                                                                                          |
| Dropped conditions, whole copies of tables, records given as bytes of an older game | Same (#98, #107)                                                                                                                                                                                                                                                    |
| Changes to records another mod adds, and copies of them (2.7.0)                     | Same: they work below that mod, and are left out above it. A copy above its original, or an added record taken out again, makes DMM drop the whole table; Stroma leaves out that one change, or takes the record out. Within one mod the files go by name in Stroma |
| Targets `.paac`, `.paatt` and `.pamhc` (1.3.5)                                      | Open: needs the field names from the game, a mod or another free source. Stroma says that it can't make such a change                                                                                                                                               |
| Typed changes to `.app_xml`, `.sockets.xml` and character descriptions (1.4.3)      | Same: by path (`SocketList.Socket[1].Translation`) and `add`; neither finds an element by its name. On purpose: a look of which a part doesn't fit is left out whole, as for look patches (DMM makes the rest), and the entry may be missing where the path says it |
| Fields only DMM has names for (`raw_12`, `lookup_22`, ...)                          | The known ones, each shown by a mod or a probe (`tables/record.rs`). Another one is refused, and Stroma names it                                                                                                                                                    |
| Items added to a shop whose whole stock a later mod replaces stay (4.4.0)           | Same as DMM 5.6.5: the later mod's stock is what the shop has, and the Conflicts view says what is lost. An add below it is kept by both                                                                                                                            |
| Changes by position in a list another mod replaced are warned about (4.4.0)         | Same result: they are made in the new list, or left out where it is shorter, which the start says. The Conflicts view names both mods                                                                                                                               |
| Items added to shops with a list of trade goods go before it (5.6.5)                | Same. In every shop that changed, what it sells comes first, as in all 441 of the game                                                                                                                                                                              |
| A one-of-a-kind item in two shops (5.1.0, 5.3.3)                                    | Different on purpose: DMM takes the item out of the second shop. Stroma sells it there as an ordinary item, as the game does with a few of its own; the game's shop, else the first one, keeps it one of a kind                                                     |
| A DLC item sold by a shop the DLC doesn't stock (4.7.3)                             | Same: the shop is put into the DLC's table too                                                                                                                                                                                                                      |
| A copy of a record without a name of its own gets one (5.3.0)                       | Same names. On purpose: where a mod copies an item without a name and changes the original too, DMM changes the copy instead; Stroma changes the one that is named                                                                                                  |

## Byte patches (JSON, format 2)

| Form                                                                      | State                                                                                                                                                                                                  |
| ------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `offset`, `original`, `patched`; `signature`                              | Same (DMM ignores `signature`)                                                                                                                                                                         |
| `insert`, `entry` with `rel_offset`, patches that change a table's length | On purpose: DMM 5.6.5 uses none of them. Stroma says that the mod needs an update, and makes a patch of another length in a file that isn't a table                                                    |
| The flat form `{file, offset, original, patched}` (1.5.4.2)               | Same: for a change in `patches`. At the top of the file, or as a list alone, neither uses it                                                                                                           |
| `preset_group`: patches of which one is used (1.2.0)                      | Same: the first of a group in the whole file is used (DMM ignores the groups of the flat form). Stroma says how many aren't                                                                            |
| Patches of which some don't fit                                           | On purpose: DMM then makes none of the mod's changes to that file, and mounts nothing at all while a path is missing or two patches of a mod meet. Stroma makes those that fit and says how many don't |

## Partial files

| Form                                                                                                                    | State                                                                                                                                                                                                                                        |
| ----------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `.xml.merge`, `.xml.patch`, `.css.merge`, `.css.patch`                                                                  | Same. On purpose, where DMM 5.6.5 goes wrong: a section named in a `.xml.merge` (`<SocketList>`) is the one the file has (DMM puts a second one beside it), and an element in it by the same name is changed, not added again                |
| `.html.patch` and `.thtml.patch`: `set`, `insert`, `insert-before` and `insert-after` at an element's id (1.4.2, 4.2.0) | Same. TESTED on every id of the game's 204 pages with ids. On purpose, where DMM goes wrong: elements that are commented out are left alone, `insert-after` an `<input>` goes behind it, and an attribute without a space before it is found |
| `replace`, `delete` and `unset` in a page's patch, and `.html.merge`                                                    | On purpose: DMM passes over them without a word, Stroma says that they aren't used                                                                                                                                                           |
| Two whole copies of a page                                                                                              | Same: the later one                                                                                                                                                                                                                          |
| A look patch that misses part of its target is left out whole (4.5.0)                                                   | Same: left out whole, the start says why. In other files both make what fits                                                                                                                                                                 |
| Lists merged from two mods declare their real number of entries (3.1.1)                                                 | Same for whole copies. Stroma does more: the number is right after a `.merge`, a `.patch` and a field JSON too, where DMM leaves the old one                                                                                                 |
| Palettes with more than 255 colours (4.5.0)                                                                             | Same                                                                                                                                                                                                                                         |
| Action package lists of two mods (5.2.3)                                                                                | Same, and more: DMM takes each package from the later mod as a whole, Stroma also brings together what two mods put beside the same one (a file of actions for a weapon). The packages stay in the order of their names, as in the game      |

## What a mod says about itself

| Form                                                                                          | State                                                                                                                                                                                                                            |
| --------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `requires_dlc` in the file with the changes                                                   | Same                                                                                                                                                                                                                             |
| `requires_dlc` in a mod's or module's `modinfo.json` or `manifest.json` (4.3.0)               | Same for mods with files. On purpose: DMM still uses a JSON mod whose separate `modinfo.json` says so, Stroma leaves it out. Known at the install: a mod installed before has to be installed again                              |
| Title, version and author inside a `modinfo` block, or in a file with comments (1.2.0, 2.5.1) | Same                                                                                                                                                                                                                             |
| Version, author and description only in the file with the changes                             | Same; the mod's page on Nexus Mods comes first                                                                                                                                                                                   |
| Changes in a file called `mod.json`, `manifest.json` or `modinfo.json`                        | On purpose: DMM doesn't list such a mod at all. Stroma uses the changes, unless another file of the mod has some                                                                                                                 |
| `requires`: the mod it is an add-on of, by its title (3.3.0, 4.3.0; two mods at hand)         | Same: left out while that mod is off or missing. On purpose: the user can ignore it; of several files in one mod, what only some of them need isn't asked for; known at the install, as `requires_dlc`                           |
| `dmm_always_on` (5.2.2)                                                                       | Same: used beside whichever of the mod's alternatives is chosen                                                                                                                                                                  |
| `load_order`: `after`, `before` (2.3.0; two mods at hand)                                     | On purpose: DMM moves JSON mods without showing it (and leaves folder mods where they are). In Stroma the list is what the game gets: a new mod is put where its author wants it, any other is marked, with the move in its menu |
| `load_order`: `priority`                                                                      | On purpose not used: DMM puts mods with a higher number first, so they lose, among those that have one. The user's list has the order. At hand only in folder mods, where DMM doesn't use it either                              |
| `load_order`: `conflicts_with`                                                                | Stroma says more: a warning in the mod list, where DMM writes a line into its log                                                                                                                                                |
| `load_order`: `conflict_override`                                                             | Nothing to do: it changed nothing in DMM 5.6.5, as `true`, a list or a text                                                                                                                                                      |
| JSON with comments, commas at the end                                                         | Same                                                                                                                                                                                                                             |
| JSON with missing commas (1.2.0), or tabs and line breaks in its texts                        | Same, and commas missing within a line too                                                                                                                                                                                       |

## Textures, sound and looks

| Form                                                                                  | State                                                                                                                                                                                                                                                            |
| ------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Textures of another size or format, new ones, the texture tables                      | Same: served as the mod has them, also in another format (3.6.0 and 4.6.2 changed them, which DMM took back). Lengths in the header that aren't the file's, from GIMP or an extractor (4.7.0), are cleared: `textures.rs`. Compared in nine forms of one texture |
| Voice mods: folders of a language, without their own sound bank (1.4.4, 1.4.7, 2.7.0) | Same, and more: `sounds.rs`. DMM fits the banks of the languages; Stroma also the shared ones, sounds with their beginning in a bank and those inside one                                                                                                        |
| One language's voices for all (1.4.7)                                                 | Same: DMM 5.6.5 doesn't copy them to the other languages any more, and neither does Stroma                                                                                                                                                                       |
| Head patches put on another mod's body (1.5.4.4)                                      | No source for the form: DMM's notes only name it, and no mod with one was found. What it is for works: a head mod and a body mod for one character come together, in either order                                                                                |
| Looks made before game 2.04: new part names, eyebrows and eyelashes (4.6.0)           | Same, and more: `older.rs`. The brows and lashes are those the game gives that head (DMM adds none to another head), a part the game no longer has is taken out (DMM leaves the whole look out), and so are settings files it gave up                            |
| Files renamed by game 2.04 (4.5.0): models, prefabs, animals' folders, shared sounds  | Same: under the new name and the old one; textures a `.pac_xml` names are followed. A `.prefab` that names renamed files isn't used, and Stroma says so                                                                                                          |
| Changed shader defines are stopped (2.4.0)                                            | On purpose: DMM uses the game's whole file instead, for changed or added defines and missing passes. Stroma keeps the mod's settings, and does so for all that ends the running game: defines gone, switches added or changed too                                |

## Packs, variants and plugins

| Form                                                                                | State                                                                                                                                                   |
| ----------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `dmm_pack.json`, modules, variants, options as files, prebuilt packs                | Same                                                                                                                                                    |
| A plugin's helper files and folders, an archive with a whole `bin64` (1.4.7, 5.4.0) | Same: helpers go with their plugin. Of an archive with the whole game folder Stroma leaves the game's own programs and libraries out, DMM every library |

## DMM's own tools

Mod Builder, Item Workshop, Custom Equipment, Transmog, NPC Looks, Pets & Mounts, Mod Tuner, the switch for each change in a mod,
the converter and the crash report make or edit mods. What they export are ordinary mods in the forms above. The tools
themselves are a decision for the user, not a gap in what Stroma can use.

## Handoff

Updated 2026-12-27 18:15, branch `main`, last commit before it `5dd5528`.

**Start here:** `Read docs/CRIMSON-DESERT-FORMATS.md in the Stroma repo and continue from "Remaining work", step 1.`

**Goal:** no open point left above: each one same as DMM, or different on purpose with the reason (#111). The user, 2026-12-27: that no
mod uses a form is no reason to stop.

### Done

- Changes to tables compared and built (#50): `1e8cda1`, `923b0a1`. The list above from DMM's release notes: `4aab511`, `4433bf3`.
- `tools/live/dmm.py --setup` (new) made DMM's copy of the game in `testing/games/dmm`. TESTED: two mods of #50 mount on it.
- What mods say about other mods (`library/relations.rs`; probes `lo.py`, `lores.py`).
- Page patches (`pages.rs`; probes `h1.py` to `h5.py`, `hcmp.py` compares), changes in files named like those about a mod, missing commas.
- Changes to records another mod adds (probes `k1.py`, `k2.py`, `kres.py`): the same already.
- Byte patches: groups, the flat form, outdated ones (probes `g1.py`, `g2.py`, `gres.py`), `dmm_always_on`.
- Shops (`tables/shops.rs`: what the game keeps to in all of its shops, kept in changed ones; probes `s0.py`, `s1.py`, `s2.py`, `sres.py`).
- XML by parts, counts of lists (`Doc::recount`), look patches, typed changes (probes `x1.py`, `xres.py`; `counts.py` finds what counts entries). DMM's copy of the game got the archives
  with most looks and sockets for it: what lies elsewhere DMM takes for missing.
- Action package lists (`packages.rs`; probes `pkg.py`, `p2.py`): the layout is from the game's own file beside its XML version.
- Sound banks (`sounds.rs`; `testing/data/voice`: `banks.py` reads them, `v1.py` makes the probes, `vres.py` shows what changed). `dmm.py --setup` copies the sound archives too.
- `requires_dlc` for whole mods and modules, the `modinfo` block, comments: built and tested with DMM (its Steam manifest without the DLC).

- Looks, models and render passes for an older game (`older.rs`). `testing/data/looks`: old and new versions of the same mods, probes `l1.py` to `l3.py`, `folders.py` (what 2.04 renamed, from
  the October build's indexes). `testing/data/defines`: `g1.py`, `g2.py` make changed render files, `g1.sh` starts the real game with each.

### Remaining work

1. The rest of the list. Format 3 for `.paac`, `.paatt`, `.pamhc` once there is a source for
   its field names; not from the probes `a1.py` and `a2.py`, which began with DMM's parser's documents.
2. Then: changelog, guide, log, the states above, #111's boxes; delete this section when all is done.

### Where the names in `tables/record.rs` come from (checked 2026-12-27)

Every one is shown, by mods' rows beside the game's of the same shop, drop set or character, or by a test mod of its own in DMM 5.6.5
(probes `src1.py` to `src4.py`, `q1.py` and `q2.py`, `qres.py` compares): 53 small mods, each name with its own value. DMM and Stroma changed
the same field to the same bytes in all of them, and left out the same ones (conditions the game doesn't have). None had to be changed.

### Decided

- DMM is watched from outside only, never opened or decompiled. DMM's own tools (Mod Builder and the like) are the user's decision, not part of this.
- Only released versions go over the user's own Stroma. Tests on a hidden desktop run also while the user plays.

### How to verify

- `python tools/live/dmm.py <lists.json>`: what DMM makes, in `testing/runs/dmm`. The same mods through Stroma: the `make` example of
  `stroma-crimson-desert`. The scripts and test mods of #50 are in `testing/data/dmm-probes` (`both.py` compares the two), DMM's release notes in
  `testing/data/dmm-docs` (`filtered.txt`: those about mods).
- The checks in `CONTRIBUTING.md`, with at most 4 threads; commit before long runs.

### Learned

- One probe per mod folder, in small lists: DMM rebuilds to find the offender when one mod can't be written. It gives reasons only when something in
  the table applies, so every list needs a mod that works.
- `testing/data/dmm-probes/p1.py` empties DMM's `mods` folder before it writes its own.
- Search all mods at hand for a key before saying that none uses it.
