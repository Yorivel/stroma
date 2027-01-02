# Live tests

Tests with a real window, a real update or a real game. They run on a hidden desktop: nothing shows on the screen, the mouse
and keyboard stay the user's, and a game is muted. Programs a run started are ended with it, also when it is cut short.

| Tool                                                  | What it does                                                                                                                                                     |
| ----------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `update.py`                                           | Before each release: a published Stroma updates itself to the new files in `dist/`, and nothing is lost                                                          |
| `follow.py`                                           | After a release: the installed Stroma updates itself to it with its own button, and shows what it did before                                                     |
| `game.py`                                             | Starts a real game through Stroma in a profile of its own, watches it, and puts everything back                                                                  |
| `stress.py`                                           | Many starts of every game, with its mods, with none and ended hard, and a table of how they went                                                                 |
| `faulty.py`                                           | The search for the faulty mod with the real Skyrim and a mod made up to end it at its start                                                                      |
| `rough.py`                                            | What goes wrong at a bad moment: Play pressed twice, two games, Stroma ended hard, a mod switched while starting                                                 |
| `full_drive.py`                                       | What Stroma does with a full drive: each change is refused with the reason, nothing is lost, and it goes on once there is room                                   |
| `moved_game.py`                                       | A game Steam moved to another library, its old folder left behind: Stroma and its DLL in the game's folder go along                                              |
| `gameupdate.py`                                       | An update of Crimson Desert, rehearsed with an older version of it: the question, the mods, what is made anew                                                    |
| `saves.py`                                            | What Stroma remembers of each save (Skyrim): the note a run leaves, and the Saves & Settings view                                                                |
| `tour.py`                                             | Plays Skyrim by itself (runs, fights, travels, uses the mods), through Stroma and through Mod Organizer 2 in turns                                               |
| `frames.py`                                           | When each picture of a game came (`frame_times.rs`, a plugin): how smooth a stretch was. `tour.py ... stream` uses it: a fast flight across the map              |
| `launch_steps.py`                                     | How long each step before a large list's game starts takes, from Stroma's log (#150)                                                                             |
| `tour_cyberpunk.py`                                   | Plays Cyberpunk 2077 by itself with a list `listimport.py` brought in: moves, travels, meets somebody, saves                                                     |
| `tour_list.py`                                        | The tour through Skyrim with a whole Wabbajack list, in Stroma and in the list's own Mod Organizer 2                                                             |
| `tour_witcher.py`                                     | Plays The Witcher 3 by itself: moves, calls the horse, fights, sees night and rain, saves, travels; with one mod or a whole list                                 |
| `tour_crimson.py`                                     | Plays Crimson Desert by itself, by keys: moves, fights, opens map and bag, saves, loads that save; with a profile's mods                                         |
| `tour_hogwarts.py`                                    | Flies through Hogwarts Legacy by itself, fast over the valley and back, and counts every pause between two pictures                                              |
| `no_controller.rs`                                    | An ASI plugin `tour_crimson.py` builds and gives the hidden game: it sees no controller, so one used elsewhere doesn't reach it                                  |
| `toolchain.py`                                        | Skyrim's tools one after another, then again after the mods they work with changed: what is marked, what they make anew                                          |
| `listimport.py`                                       | A Wabbajack list, installed by Wabbajack, imported into a new library: the same files, order and winners as in its Mod Organizer 2                               |
| `savelab.py`                                          | What a mod leaves in a save (The Witcher 3, Skyrim, Cyberpunk 2077): the same save loaded and saved with other mods. [What came out](../../docs/SAVES.md)        |
| `savelab_skyrim.py`, `savelab_cyberpunk.py`           | What `savelab.py` needs in these two games: a helper that reads the inventory, and made-up mods                                                                  |
| `savelab_hogwarts.py`                                 | The same question for Hogwarts Legacy: names no file of the game knows, put into a copy of a save                                                                |
| `saves_witcher.py`                                    | The Witcher 3's saves in the Saves & Settings view: three files that belong together, and the mods the game names itself                                         |
| `conflict.py`, `download.py`, `files.py`, `output.py` | What opens where, and how (#130): a conflict and its two mods, a download's page and collections, files from the Explorer and from Saves & Settings, Game Output |
| `savelab_read.py`                                     | Compares what the steps of `savelab.py` saved                                                                                                                    |
| `dmm.py`                                              | What Definitive Mod Manager makes of lists of mods, on a copy of the game, to compare Stroma with                                                                |
| `cards.py`                                            | Lists on cards (clean up, update, a link that arrives), New Mod and a rename typed in place; also with 300 mods                                                  |
| `merges.py`                                           | Script merges of The Witcher 3 compared with those of KDiff3, which Script Merger uses, for each pair of a folder of mods                                        |
| `menus.py`                                            | A mod's menu and its submenus by mouse and keyboard, the same ones elsewhere, old names in the palette                                                           |
| `gestures.py`                                         | A click, double click, Enter, right click and more on each kind of row; writes a table of what each does                                                         |
| `looks.py`                                            | Pictures of the same scenes at three widths, for before and after                                                                                                |
| `page.py`                                             | A mod's page beside the list: opened, followed, large and back, its notes, narrow windows                                                                        |
| `scripts_together.py`                                 | Script mods that go together: the one notification, the walkthrough by mouse and keyboard, the Help menu                                                         |
| `nowindow.py`                                         | Windows refuses Stroma its window: it comes later, or Stroma says so and ends                                                                                    |
| `relations.py`                                        | What mods say about other mods, in Stroma's window: marks, menu, undo, the place of a new mod                                                                    |
| `gamefolder.py`                                       | Mods in a made-up game's own folder: shown, moved to Stroma by menu and by drag, and back                                                                        |
| `nexustab.py`                                         | The Nexus Mods tab: how many requests it makes, the download history, stopped and gone on with                                                                   |
| `questions.py`                                        | Stroma's questions: their look measured, the keys, the core's, several at once, closing, Windows' dialog instead                                                 |
| `live.py`                                             | What they share, for a new test: the hidden desktop, starting and asking Stroma, comparing whole folders                                                         |

```
python tools/live/update.py 0.59.1 0.60.0
python tools/live/game.py "Crimson Desert" CrimsonDesert.exe 60 --copy-of DefaultTest --saves "<its saves folder>"
```

Mods to test with come from Nexus Mods with the signed-in account: `STROMA_GET` names a file with one `game/mod/file` per
line, `STROMA_GET_TO` the folder for them, then `cargo test -p stroma get_files -- --ignored`.

They need Python with `psutil`, `pillow`, `websocket-client` and `pycaw`; `savelab_read.py` also `lz4`.

They talk to Stroma's window through port 9377. Windows sometimes keeps that one for itself, another one after each start of the PC; then the
tests take the next free one by themselves (`_port` in `live.py`).

`STROMA_TOUR_HELPER` names a folder with another helper mod for `tour_witcher.py`, one that only loads saves for example.

## Where things go

Everything they need or write is in `testing/` in this repo, which is not committed. Nothing goes on a drive's root or anywhere
else on the PC.

| Folder     | What is in it                                                                                    |
| ---------- | ------------------------------------------------------------------------------------------------ |
| `data/`    | What tests start from. `data/update`: user data and a library, copied for each run               |
| `runs/`    | What runs leave: logs, copies. Can be deleted at any time                                        |
| `backups/` | The user's settings, profiles, Game Output and saves from before the last run on the real setup  |
| `games/`   | Copies of games and other mod managers to compare Stroma with; deleted once a comparison is done |

## On the real setup

- A key goes only to a page that was seen in a picture of an earlier run: the next page can be an account or a purchase, and those
  are the user's to answer. Such a page ends the test there. A game's licence agreement the user accepted before comes back
  when the game starts without its settings; a test may accept it again.
- Two runs at once: the second waits for the first (`live.py`), as each ends what was left running.
- The game opens on the hidden desktop only when Stroma starts it itself (newer than 0.60.0); one Steam starts would be on the user's, and is ended at once.
- `game.py --at 38=e --at 95=picture --at 97=level` presses keys in the game, pictures its window (`runs/pictures`), says what is written in its message windows (`--at 32=text`) and measures how loud it is.
- `game.py --files <folder>` lays a folder of the game's files, by their paths in its packs, over the mods for that run.
- `game.py` refuses to start while Stroma or the same game runs (another game may be played meanwhile), never touches the user's profiles, and says so if one changed.
- `game.py --data <folder>` uses Stroma's user data there instead of the real setup, for a library in `testing/`.
- What the game and its mods wrote (Game Output) is in `runs/output` after a run, mods' logs among it.
- `Stroma.exe --launch` only while the test's own Stroma is open: with none open it has Windows' Explorer start one, which shows on the user's desktop with the user's own data. `--play <the game's id>` is the same start without that.
- `Live(..., STROMA_STEAM=<folder>)` has Stroma see only the made-up games in that folder (`gamefolder.py` makes one).
- Test data names only libraries in `testing/`: a test on test data must never find a real library. User data without any library looks for them on every drive and finds the real ones: name the test's own in `User/Libraries.toml` first. The search is a first start's: `Live` refuses user data whose `User/State.toml` has no `last-version`.
