# Crimson Desert: what DMM does with a mod, and Stroma

Every way a mod can ask something of Definitive Mod Manager (DMM), and where Stroma stands. A gap is work, also when no mod at
hand uses the form. Sources: DMM's public description and release notes (1.1.6 to 5.6.5), the mods themselves, and mods made
for a test and mounted in DMM, watched from outside (`tools/live/dmm.py`). DMM is never opened or decompiled.

**Same**: compared, or tried in both. **On purpose**: different, with the reason. **Open**: missing, or not looked at yet.
With a new DMM version, go through its release notes and add what is new.

## Changes to tables and texts (JSON, format 3)

| Form                                                                                | State                                                      |
| ----------------------------------------------------------------------------------- | ---------------------------------------------------------- |
| Changes, lists, records, `match`, `where`, `optional`, texts, the part table        | Same (#7, #50; the log has the few differences on purpose) |
| Dropped conditions, whole copies of tables, records given as bytes of an older game | Same (#98, #107)                                           |
| Targets `.paac`, `.paatt` and `.pamhc` (1.3.5)                                      | Open                                                       |
| Typed changes to `.app_xml`, `.sockets.xml` and character descriptions (1.4.3)      | Open: made for XML in general, not compared for these      |
| Fields only DMM has names for (`raw_12`, `lookup_22`, ...)                          | Open: some known (`tables/record.rs`)                      |
| Items added to a shop whose whole stock a later mod replaces stay (4.4.0)           | Open                                                       |
| Changes by position in a list another mod replaced are warned about (4.4.0)         | Open                                                       |
| Items added to shops with a list of trade goods go before it (5.6.5)                | Open                                                       |
| A one-of-a-kind item in two shops (5.1.0, 5.3.3)                                    | Open                                                       |
| A DLC item sold by a shop the DLC doesn't stock (4.7.3)                             | Open                                                       |
| A copy of a record without a name of its own gets one (5.3.0)                       | Open                                                       |

## Byte patches (JSON, format 2)

| Form                                                                      | State                                                         |
| ------------------------------------------------------------------------- | ------------------------------------------------------------- |
| `offset`, `original`, `patched`; `signature`                              | Same (DMM ignores `signature`)                                |
| `insert`, `entry` with `rel_offset`, patches that change a table's length | Open: DMM 5.6.5 refuses them; Stroma's message should say why |
| The flat form `{file, offset, original, patched}` (1.5.4.2)               | Open                                                          |
| `preset_group`: patches of which one is used (1.2.0)                      | Open                                                          |

## Partial files

| Form                                                                    | State                     |
| ----------------------------------------------------------------------- | ------------------------- |
| `.xml.merge`, `.xml.patch`, `.css.merge`, `.css.patch`                  | Same                      |
| `.html.patch`, `.html.merge`, and `.thtml` (1.4.2, 4.2.0)               | Open: Stroma refuses them |
| A look patch that misses part of its target is left out whole (4.5.0)   | Open                      |
| Lists merged from two mods declare their real number of entries (3.1.1) | Open                      |
| Palettes with more than 255 colours (4.5.0)                             | Same                      |
| Action package lists of two mods (5.2.3)                                | Open                      |

## What a mod says about itself

| Form                                                                                                          | State                                                                 |
| ------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| `requires_dlc` in the file with the changes                                                                   | Same                                                                  |
| `requires_dlc` in the mod's `modinfo.json` (4.3.0)                                                            | Open: read at the install and dropped                                 |
| Title, version and author inside a `modinfo` block, or in a file with comments (1.2.0, 2.5.1)                 | Open: Stroma's install reads them at the top level of plain JSON only |
| `dmm_always_on` (5.2.2)                                                                                       | Open                                                                  |
| `load_order`: `after` (two mods at hand), `before`, `priority`, `conflicts_with`, `conflict_override` (2.3.0) | Open                                                                  |
| JSON with comments, commas at the end                                                                         | Same                                                                  |
| JSON with missing commas (1.2.0)                                                                              | Open                                                                  |

## Textures, sound and looks

| Form                                                                                                        | State                                                                                              |
| ----------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| Textures of another size or format, new ones, the texture tables                                            | Same for the mods at hand; Open: DMM's special cases (3.6.0, 4.8.2, 4.8.3) not compared one by one |
| Voice mods: one language for all, folders of a language, without their own sound bank (1.4.4, 1.4.7, 2.7.0) | Open                                                                                               |
| Head patches put on another mod's body (1.5.4.4)                                                            | Open                                                                                               |
| Looks made before game 2.04: new part names, eyebrows and eyelashes (4.6.0)                                 | Open                                                                                               |
| Changed shader defines are stopped (2.4.0)                                                                  | Open                                                                                               |

## Packs, variants and plugins

| Form                                                                                | State                               |
| ----------------------------------------------------------------------------------- | ----------------------------------- |
| `dmm_pack.json`, modules, variants, options as files, prebuilt packs                | Same                                |
| A plugin's helper files and folders, an archive with a whole `bin64` (1.4.7, 5.4.0) | Open: made, not compared one by one |

## DMM's own tools

Mod Builder, Item Workshop, Custom Equipment, Transmog, NPC Looks, Pets & Mounts, Mod Tuner, the switch for each change in a mod,
the converter and the crash report make or edit mods. What they export are ordinary mods in the forms above. The tools
themselves are a decision for the user, not a gap in what Stroma can use.
