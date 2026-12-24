# Live tests

Tested on Windows 11 (build 26300) on 2026-12-24, by the agent on the user's PC. Commit `9cba169`. No code was changed.

**How:** a debug build (`tauri build --debug`), started on an invisible Windows desktop with its own `STROMA_USER_DATA` and a
throwaway library. The page was driven through its DevTools port (real key and pointer events of the browser), Windows' question
boxes through UI Automation. "Core call" means the command was called directly, without the menu that leads to it. Test games:
"Small Game" and "Saves Game", and "Throwaway Game" with 300 mods and 200 downloads.

Marks: **passed**, **FAILED**, **not tested** (with why).

## Automated tests on this PC

- Interface: 298 of 298 passed (`npm run test:ui`).
- Core: 340 passed, 0 failed, 11 ignored (`cargo test --workspace`), the 32-bit ones included.

## Asked for first

| Test                                                                                                                        | What happened                                                                                                                 | Result         |
| --------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- | -------------- |
| 300 mods, away and back ten times (`WM_KILLFOCUS` / `WM_SETFOCUS` to the window; the page got `blur` and `focus` each time) | Worst gap between two frames 6 ms, no long task. Scroll place, selection of four mods, active row and keyboard focus the same | passed         |
| The same, while something changed outside: a new archive in Downloads, a new mod folder                                     | The mod list grew by the new mod without Refresh, place and selection stayed. (The archive's row was not looked at)           | passed         |
| The same with a rename box open                                                                                             | "Half typed" was still there and still had the keyboard                                                                       | passed         |
| The warning that the mods didn't come in never shows falsely                                                                | Needs a game started with mods                                                                                                | not tested yet |

## Phase 1: nothing goes wrong, nothing is lost

### FAILED: with Windows' Recycle Bin turned off, everything "moved to the Recycle Bin" is gone for good, and Stroma says it can be restored

This PC has "Don't move files to the Recycle Bin. Remove files immediately when deleted" on for every drive
(`HKCU\...\Explorer\BitBucket\Volume\{...}\NukeOnDelete = 1`), an ordinary setting in the bin's properties.

- Steps: Small Game, select "Delta", Del. The question: "Are you sure you want to delete 'Delta'? It leaves every profile. **You can
  restore it from the Recycle Bin.**" with the button **Move to Recycle Bin**. Pressed it.
- Expected: it is in the bin, or, as it can't be, the question whether to delete it permanently.
- Happened: no second question. The folder is gone, the Recycle Bin is empty (`$Recycle.Bin` of all three drives looked at). Log:
  `mod deleted: Delta`, no warning.
- The same cause reaches everything that relies on `files::recycle`. Seen here: a save copied over another
  (`save_action`, `copy-to`, between two throwaway profiles with Own Saves) destroyed the one that was there; so did an update
  ("its files go to the Recycle Bin"), and Game Output moved into a mod.
- Why, as far as the code shows (INFERRED): `trash` 5.4.0 deletes with
  `FOF_NO_UI | FOF_ALLOWUNDO | FOF_WANTNUKEWARNING`; without a window Windows doesn't warn and deletes, and `trash` reports success.
  So `BinRefused` never comes and "Failed to delete using the Recycle Bin" is never asked. The doc comment of
  `delete_profile` (`library/mod.rs`) knows of this case; the texts and the saves don't.
- VS Code in the same place: tried live on this PC with a sandbox copy: it keeps the file and asks "Failed to delete using the Recycle Bin. Do
  you want to permanently delete instead?" (Delete Permanently, Cancel).

### The rest

| Test                                                                                                       | What happened                                                                                                                                                                                                           | Result             |
| ---------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------ |
| Update a mod while a program holds one of its files open                                                   | "Couldn't install Filetest 4.0.zip: couldn't move ...\Mods\Filetest: Access is denied." The old version is whole, still in the list, on, in its place. An empty `.installing` folder stays in the game's library folder | passed             |
| Copy a save over one, and a folder save over one of the same name (rule 6; core call)                      | The save is replaced and the folder save too, not merged. The old ones: see the failure above. The real saves were compared before and after: unchanged                                                                 | FAILED (bin off)   |
| Game Output into a mod that has the file (core call)                                                       | `output_replaces` names it, the new file is in, Game Output is empty. The old one: see above                                                                                                                            | FAILED (bin off)   |
| Change a game while it moves to another drive (2.4 GB, C: to F:; core calls)                               | Turning a mod on and deleting one are both refused: "it is being moved or removed". The move ended well, nothing stayed behind                                                                                          | passed             |
| `Mod.toml` with a mistake in it                                                                            | "has a mistake (key with no value, expected `=`), so Stroma leaves it as it is: fix it, then try again". Untouched                                                                                                      | passed             |
| Library that can't be read (read permission taken from `Downloads` and `Mods`, instead of pulling a drive) | Downloads: "Couldn't read the downloads: ... Access is denied. Try Again". The mod list stayed as it was, with a notification, and `Load order.toml` was not changed                                                    | passed             |
| Ten mods of 3000 files each, deleted at once                                                               | Gone after 3.7 s, worst frame gap 6 ms, one question that names all ten                                                                                                                                                 | passed             |
| Uninstaller, Cancel                                                                                        | Needs a throwaway Windows                                                                                                                                                                                               | not tested         |
| New user data folder, a game with Own Settings, first start                                                | Needs a game start                                                                                                                                                                                                      | not tested yet     |
| Move a game with its Nexus Mods tab, a collection and a file open                                          | The move itself was tried, not with those tabs                                                                                                                                                                          | not tested         |
| Pull the library's drive                                                                                   | No spare drive; Windows doesn't let the open library's folder be renamed. The unreadable folder above stands in for it                                                                                                  | not tested         |
| Remove a game while a file in `Mods` is held; a mod bigger than the bin                                    | The bin takes nothing on this PC, so the second can't come up                                                                                                                                                           | not tested         |
| A 32-bit program that saves by renaming                                                                    | Only by the core's own test (`deletes_and_renames...`, which runs the 32-bit probe)                                                                                                                                     | passed (automated) |
| Two games with the same mod number, dropping while the list changes, windows with unsaved text             |                                                                                                                                                                                                                         | not tested yet     |

Small things seen:

- Conflicts and Explorer of a game that isn't installed say `Couldn't read the conflicts: installed Steam game "Small Game" doesn't
exist. Try Again`. The wording reads oddly, and Try Again can't help there. The same line is a warning in the log at every
  refresh.
- A library in a folder of the user's own gives two notifications at each start of a fresh setup (own folder, temporary folder);
  right for this test's place.

## Phase 2: every list, key and place behaves the same

Throwaway Game, 301 mods and about 200 downloads, debug build.

| Test                                                                                        | What happened                                                                                                                                                                                            | Result         |
| ------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------- |
| Mod list by keyboard: Home, End, Up, Down, Page Up, Shift+Down, Ctrl+A, Escape, Left, Right | The arrows move the active row only, Shift selects, Ctrl+A takes the list, Escape clears the selection and keeps the row, Left goes to the group and Right to its first mod                              | passed         |
| The same keys in Downloads, Explorer and Conflicts                                          | The same (Home, Down, Shift+Down, Ctrl+A, Escape)                                                                                                                                                        | passed         |
| 150 Down presses as fast as they can be sent                                                | On row 147 after 0.2 s (the start was the first group), worst frame gaps 13 and 6 ms                                                                                                                     | passed         |
| Ctrl+F "Mod 27", F3, Escape                                                                 | "1 of 10", then the next one; the found mod is selected and the list has the keyboard again                                                                                                              | passed         |
| Alt+Down, Alt+Up on a mod                                                                   | Swaps with its neighbour and back, the row stays active. The status region says "Mod 105 moved to 107"                                                                                                   | passed         |
| Drag, then Escape                                                                           | The drag ends, the order and the selection stay                                                                                                                                                          | passed         |
| Drag three rows down                                                                        | Lands three places lower                                                                                                                                                                                 | passed         |
| Ctrl+Tab to another tab and back                                                            | Scroll place 2400 and the selected mod the same                                                                                                                                                          | passed         |
| An archive added and one deleted outside, then back to the window                           | Both show without Refresh                                                                                                                                                                                | passed         |
| A file of a mod deleted in Windows Explorer                                                 | Tried with a whole mod folder (phase 1's table), not with one file                                                                                                                                       | not tested     |
| Tab through the whole window                                                                | 20 stops, from the title bar to the status bar, each with a name, no trap. No button without a name                                                                                                      | passed         |
| Narrator                                                                                    | Not listened to. What Windows gives a screen reader (UI Automation): the tree "Mod list", its active row with the focus. See the remarks below                                                           | partly         |
| High contrast, dark and light                                                               | Both looked at: borders, active row, dimmed mods and conflict arrows can be told apart                                                                                                                   | passed         |
| Whether Storage's title is cut off                                                          | No; a long path ends in "...". But everything right of the list touches the window's right edge: no margin at the drive's bar, the table and "Own folder" (window 1184 x 791). Not compared with VS Code | see left       |
| A new save showing once the game ends                                                       | Needs a game                                                                                                                                                                                             | not tested yet |

Remarks:

- A row's name for a screen reader is put together from everything in it: `Disable Mod 000 renamed Mod 000 renamed Conflicts 1.0 1`,
  so the mod's name comes twice, and a group starts with the fold icon's own character (U+EAB4). An `aria-label` on the row would
  give one clean name.
- After a restart the profile tabs are back, but not a file that was open in a tab of its own.
