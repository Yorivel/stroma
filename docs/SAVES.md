# What mods leave in saves

What happens to a save when a mod is added, turned off or put back, found out with real games (#128). Each step is one load and one save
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
