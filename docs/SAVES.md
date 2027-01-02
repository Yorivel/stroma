# What mods leave in saves

**In short:** the games load a save whose mods are missing and say nothing. What a mod added (an item, a quest, what its script remembers) is
lost with the first save made without it, and turning the mod on again doesn't bring it back: only an older save has it. That goes for The
Witcher 3, Skyrim and Cyberpunk 2077; Hogwarts Legacy keeps it. So Stroma remembers each save's mods, says when they differ, and copies the
newest saves before a start with other ones.

What happens to a save when a mod is added, turned off or put back was found out with real games (#128). Each step is one load and one save
on a hidden desktop, from a copy of the same save; the game's own cloud saves are off. To run it again, after a game's update for example:

```
python tools/live/savelab.py "The Witcher 3" --from <folder with a save> --step base: --start base --step noise1: --step "with:+Some Mod" --start with --step without:
python tools/live/savelab_read.py "The Witcher 3" base noise1 with without
```

The first command loads and saves, the second names what differs. Two steps without a change come first: what differs between those is noise.

Marks: **TESTED** seen in a run, **INFERRED** follows from it but wasn't seen itself.

## The Witcher 3 (5.0, build 1145604)

Noise: none in the stored values and names, one stored place more or less. So a single run counts here.

| What the mod is                                                 | With it                  | After one save without it                                                                                        | With it again on that save                | Runs   |
| --------------------------------------------------------------- | ------------------------ | ---------------------------------------------------------------------------------------------------------------- | ----------------------------------------- | ------ |
| New items (Immersive Gear - Upgrade Kits), one in the inventory | the item stays           | **the item is gone**, without a word                                                                             | **still gone**: only an older save has it | 1      |
| Scripts only (Friendly HUD, Keenwitch, Additional Alchemy)      | nothing of theirs stored | nothing changes                                                                                                  | not run                                   | 1 each |
| A long list (over 100 mods), all turned off                     |                          | loads and plays. Gone: the values their scripts stored (chosen outfits, for example) and 108 things in the world | not run                                   | 1      |

- The save always loaded.
- The names a mod brought stay in the save for good, also when nothing uses them any more. They do nothing. So a name in a save doesn't say that the mod's things are still in it.
- The game writes each save's mods into the `.json` beside it, and `wasEverModded`.
- INFERRED: whatever a mod added is lost with the first save made without it, and the saves from before keep it. So what helps is a copy of those saves, not a repair.
- NOT tried: items that are worn or in the stash, a quest or a place of a mod, another version of a mod, another order.

## Skyrim Special Edition (1.7.104)

Noise: every save has some 10 to 35 changed forms of the game more or less, and a few running scripts. A mod's own are told apart by its plugin's and its scripts' names.

| What the mod is                                                                                     | With it                         | After one save without it                                                                                    | With it again on that save                                            | Runs |
| --------------------------------------------------------------------------------------------------- | ------------------------------- | ------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------- | ---- |
| An item and a script that remembers a number (made up for this), three of the item in the inventory | both stay from save to save     | **the items are gone**, and what the script remembered; the script itself stays in the save, without its mod | **no items, and the script starts anew**: only an older save has them | 1    |
| A menu mod with a plugin (SkyUI)                                                                    | its plugin, 7 forms and scripts | all of it is gone                                                                                            | all of it is back, as it keeps nothing the player made                | 1    |
| 22 plugins of a list turned off                                                                     |                                 | loads and plays. All their changed forms are gone                                                            | not run                                                               | 1    |

- The save always loaded. The game asked nothing on the hidden desktop: whether it warns of missing plugins on the screen wasn't looked at.
- The save Stroma had copied before the start without the mod, put back, is byte for byte the one with the items.
- INFERRED: as in The Witcher 3, what helps is a copy of the saves from before.
- **Items in a chest** go the same way: four of the made-up item in one were gone after one save without the mod, and still gone with it again. 1 run.
- **Another order of the plugins** does nothing to them: with the mod's plugin before another one instead of behind it, and back again, the items the player had, those in the chest and the number the script remembers were all there. 1 run each way, light plugins. So Stroma only mentions another order beside a save, and copies nothing for it.
- **Something worn and a quest** go the same way: a made-up ring on the player's hand was gone after one save without the mod, and a made-up quest that had come to its stage 30 stood at 0 with the mod on again. 1 run.
- **A save made in a place of the mod** loads without it: the player stands in the Sleeping Giant Inn in Riverwood instead of the mod's room. 1 run; whether it is always that inn isn't known.
- NOT tried: a mod's quest with a journal entry, another version of a mod, another order of full plugins or of mods with the same files.

## Cyberpunk 2077 (2.51)

Read from the game itself: a helper says how many of the item the player has and what the script remembers. The saves were searched for the item's and the script's names.

| What the mod is                                                                                              | With it                     | After one save without it                                  | With it again on that save                                            | Runs |
| ------------------------------------------------------------------------------------------------------------ | --------------------------- | ---------------------------------------------------------- | --------------------------------------------------------------------- | ---- |
| An item (TweakXL) and a script that remembers a number (redscript), made up for this, three in the inventory | both stay from save to save | **the items are gone**, and all the script had in the save | **no items, and the script starts anew**: only an older save has them | 1    |

**An update of that mod** (two later versions of it, made up too; each step from the save with three of the item and a remembered number):

| What the update does                         | On the save from before                            | The old version again, on a save made with the new one | Runs |
| -------------------------------------------- | -------------------------------------------------- | ------------------------------------------------------ | ---- |
| nothing (the same version, to compare)       | the items are there, the number goes on            |                                                        | 1    |
| adds an item and a number, leaves the others | the items are there, the number goes on            | not run                                                | 1    |
| gives the item and the number another name   | **the items are gone, and the script starts anew** | **still gone**: only an older save has them            | 1    |

- So an update is harmless or like taking the mod out, by what its author did inside. Nothing outside tells which, so copying the saves before the first start with another version, as Stroma does, is right.
- The save always loaded, and the game said nothing. The frameworks (Cyber Engine Tweaks, RED4ext, redscript, TweakXL) were on in every step.
- One mention of the item's number stays in the save. It does nothing.
- The save Stroma had copied before the start without the mod, put back, is byte for byte the one with the items, with all files of its folder.
- INFERRED: as in the other two, what helps is a copy of the saves from before.
- NOT tried: items that are worn or in the stash, clothes and cars of mods, a quest, a save made without the frameworks, a long list.

## Hogwarts Legacy (1.0.2206568)

This game keeps the player's things in a database inside each save. So no mod was made for this: names no file of the game knows were put into a
copy of a finished game's save, as a mod that is gone leaves them, and the game loaded it and saved (`tools/live/savelab_hogwarts.py`, `tour_hogwarts.py --what save`).

| What was put in                                                         | After one save without it                                                    | Runs |
| ----------------------------------------------------------------------- | ---------------------------------------------------------------------------- | ---- |
| Three of an item, in the bag and among the ingredients, and a robe worn | **all of it is still in the save**, the robe as the one worn, without a word | 1    |

- So here a mod's things aren't lost with the first save without it, other than in the three games above.
- The game did save its own changes in the same tables: quests, places, and mounts it took out of the inventory by itself.
- INFERRED: with the mod on again they are usable as before, as only their names are stored.
- NOT tried: a real mod's item, turning the mod on again, opening the bag or changing clothes without the mod, a mod's quest or place.

## Crimson Desert

A list of 28 mods, played by the tour (`tools/live/tour_crimson.py --keep`), which saves; then that save loaded with all of them off (`--saves-from`, `--empty`). 1 run.

- The save loads and plays without the mods, and the game saves again. The player's bag, gear and values look the same in both.
- INFERRED: mods of this game change what its files say, and the save keeps what the player has of the game's own things.
- NOT tried: a mod with an item of its own (none is in that list as far as is known), a save the mods were used in for long. The saves can't be read from outside, so only what the game shows was compared.
