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

## Phase 3: Stroma says what it is doing, and how it ended

### FAILED: a double click on Install in Downloads installs the next download too

- Steps: Downloads with several small archives (under 1 KB) that aren't installed. Double click Install of "Item 10".
- Expected: Item 10 is installed, once.
- Happened: Item 10 **and Item 11** are installed and on, without a question. The same with "Item 13" (and 14) and "Item 16" (and 17):
  real double clicks (`detail` 2) 80, 150 and 300 ms apart; Windows' own limit here is 500 ms.
- Why (INFERRED): the first click's install is over before the second click, its row goes to Installed, the next row moves up, and
  its Install gets the second click. An archive that takes longer than the double click isn't affected.

### FAILED (small): the command "Refresh" doesn't read an open Downloads view again

- Steps: Downloads open, put an archive into the folder, Command Palette > Refresh. Not listed after 6 s.
- The button "Refresh" in the view's own title lists it, and so does coming back to the window. One name, two behaviours.

### The rest

| Test                                                                                                                                                                                 | What happened                                                                                                                                                                                                               | Result         |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------- |
| Install from Windows' archive menu (`--install`, a second start)                                                                                                                     | Goes to the running Stroma: "Completed installing 'Filetest'.", the mod is selected and on in the open profile, and not on in the other                                                                                     | passed         |
| Cancel a 2 GB install halfway                                                                                                                                                        | The row's button says Installing; Cancel stops it. Nothing in `Mods`, nothing in `.installing`, the row has Install again. The log has it as an ERROR, "isn't readable: i/o error: cancelled", though the user asked for it | passed         |
| A broken archive                                                                                                                                                                     | "Couldn't install Broken 1.zip: ... isn't readable: invalid Zip archive", with Retry. Nothing left behind                                                                                                                   | passed         |
| Close while it installs                                                                                                                                                              | "Do you want to close Stroma while it is still working?", naming the install. Cancel: it goes on and ends well                                                                                                              | passed         |
| Close with unsaved text in a mod's window                                                                                                                                            | "Do you want to save the changes you made to Gamma.txt?" Cancel keeps window and text                                                                                                                                       | passed         |
| Two mods on and off six times without waiting, then one deleted (core calls)                                                                                                         | The list ends as asked, in both orders tried                                                                                                                                                                                | passed         |
| Delete a mod of 40,000 files                                                                                                                                                         | The status bar says "Deleting 1 mod", the window goes on at 6 ms a frame                                                                                                                                                    | passed         |
| The same, then close                                                                                                                                                                 | "Stroma closes once this is done: Deleting 1 mod.", then it closes by itself; the mod is gone. (Close Anyway not pressed)                                                                                                   | passed         |
| The same, then Launch; everything about running games and tools: the card, the warning, a slow start, a launcher, Stroma's DLL gone, a tool that writes files, one that misses a DLL | Needs a game or its folder: the user is asked first                                                                                                                                                                         | not tested yet |
| Pause and resume a download, Mod Manager Download, Update on several                                                                                                                 | Would download with the user's account                                                                                                                                                                                      | not tested     |

## Phase 4: words, keys, menus, hints

| Test                                                                                                             | What happened                                                                                                                                                                                                                      | Result         |
| ---------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------- |
| **A mod's files:** rename, delete, add, edit, rename a folder, hide one (core calls), then install a new version | The question lists all five changes, and that the author changed `a.ini` too. **Keep My Changes** made all of them again on the new version, the hidden file too. **Use the Mod's Files** made none (the hidden file stays hidden) | passed         |
| Rename `a.ini` to `A.INI`                                                                                        | Done                                                                                                                                                                                                                               | passed         |
| Cut a file into another mod, copy one onto a name that is taken                                                  | Moved; the copy became "both copy.txt". A path out of the mod's folder is refused                                                                                                                                                  | passed         |
| Delete a file, restore it from the Recycle Bin, update                                                           | The bin is off on this PC                                                                                                                                                                                                          | not tested     |
| The mod's `Mod.toml` in the released 0.50.0                                                                      | Opens; the new tables go when 0.50.0 saves the file, as written in the handoff                                                                                                                                                     | passed         |
| Start the game with the pasted file; the commands greyed out while it runs                                       | Needs a game                                                                                                                                                                                                                       | not tested yet |
| Zoom: Ctrl+=, Ctrl+-                                                                                             | 1.0, 1.44 after two, 1.2 after one back. Kept over a restart                                                                                                                                                                       | passed         |
| Full screen (F11)                                                                                                | 2560 x 1440 without window buttons, back to the same place and size. Closed in full screen: the next start has the size from before it                                                                                             | passed         |
| Display scale 150 %                                                                                              | Would change the user's desktop                                                                                                                                                                                                    | not tested     |
| Narrow window (960 px at zoom 2.07)                                                                              | The menus are under "..."                                                                                                                                                                                                          | passed         |
| Menus: a mod, a download, a text box, the rename box; by mouse and Shift+F10                                     | All open; Escape gives the keyboard back to the list; the rename box stays open under its menu. Paste itself was not pressed                                                                                                       | passed         |
| Help > About                                                                                                     | Windows' box with version, date, WebView2 and Windows; Copy not pressed                                                                                                                                                            | passed         |
| Explorer: one click, another, a double click, another                                                            | One preview tab, replaced by the next; the double click keeps it; the next one gets a preview tab of its own                                                                                                                       | passed         |
| F6                                                                                                               | Editor, status bar, activity bar, side bar, editor                                                                                                                                                                                 | passed         |

## Also asked for: Ignore Conflict (#84)

Ignored one file between Mod 000 and Mod 280: gone from the view on both sides, the count went from 2 to 1. It survives a restart, and
follows the rename of Mod 000 in `Load order.toml`. Show Ignored Conflicts shows it again, dimmed. passed. (A file in an archive, and
that the game still gets the same winner: not tested.)

## On the real setup, looking only

An optimised build of the same commit on the user's own library. Nothing was started, installed, deleted or switched.

| Test                                                                                                                              | What happened                                                                       | Result |
| --------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- | ------ |
| Start                                                                                                                             | Up in 1.1 s                                                                         | passed |
| Two games (78 and 66 rows shown), away and back eight times                                                                       | Worst gap between two frames 6 ms, the place kept                                   | passed |
| Arrow key held in Downloads (47 and 356 of them)                                                                                  | Worst gap 12 and 6 ms                                                               | passed |
| 954 entries compared before and after: load orders, `Mod.toml`, Generated, notes and DLLs in the game folders, Stroma's own files | Only `State.toml` (the interface's state) had changed; the earlier one was put back | passed |

## Parity checks against VS Code (`tools/parity/checks`, the `*_bg.py` ones)

Run on the invisible desktop with a throwaway library, 27 in all. **A finished run is not a pass:** most only print values from both apps, and
those were not all compared.

- **Finished (17):** activity_centre, contextmenus, frame, hovers, keybindings, menus, modal, onboarding, palette, panel,
  scrollbar_reveal, settings, sidebar, statusbar, tabs, theme_dump, tokens. tokens gives a verdict of its own: 145 match, 0 differ.
- **Stopped, the test setup doesn't have what they need (5):** checkboxes, drag, find and modlist want the dev library with its
  "Parity" profile, accounts the dev server. Not tested.
- **Stopped, cause not looked into (5):** layout, scrollbars, sidebar_keys (script error in the page), motion (an element to click
  wasn't there), notifications (no toast came). Either the test setup or a real difference; not tested.
- The checks that take over the screen were not run.

## Not tested

- **Needs a game or a tool started, so the user's word first:** the warning that the mods didn't come in, the running card, a slow
  start, a launcher, Stroma's DLL gone, tools, saves after a game, Launch right after a delete, commands greyed out while it runs,
  Own Settings' first start.
- **Needs another machine or setup:** Cancel in the uninstaller, a drive pulled out, restoring from the Recycle Bin and the bin's size
  limits (it is off here), display scale 150 %.
- **Would use the user's account:** pause and resume a download, Mod Manager Download, Update on several.
- **Not done:** Narrator by ear, files dragged in from Explorer, snap layouts, Move Game with its tabs open, conflicts inside archives,
  two games with the same mod number, dropping while the list changes.
