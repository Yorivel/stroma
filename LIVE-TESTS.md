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

| Test                                                                                                                        | What happened                                                                                                                 | Result |
| --------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- | ------ |
| 300 mods, away and back ten times (`WM_KILLFOCUS` / `WM_SETFOCUS` to the window; the page got `blur` and `focus` each time) | Worst gap between two frames 6 ms, no long task. Scroll place, selection of four mods, active row and keyboard focus the same | passed |
| The same, while something changed outside: a new archive in Downloads, a new mod folder                                     | The mod list grew by the new mod without Refresh, place and selection stayed. (The archive's row was not looked at)           | passed |
| The same with a rename box open                                                                                             | "Half typed" was still there and still had the keyboard                                                                       | passed |
| The warning that the mods didn't come in never shows falsely                                                                | The Witcher 1, 24 s: no warning                                                                                               | passed |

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
- **The Recycle Bin on:** something larger than it asks once now (7 above).
- **Not done:** Narrator by ear, files dragged in from Explorer, snap layouts, Move Game with its tabs open, conflicts inside archives,
  two games with the same mod number, dropping while the list changes.

## Tested again (2026-12-24, evening)

Commit `8e8788b` (its code is `a1b130f`'s), Windows 11 build 26300. No code was changed. Done as before: a debug build on an invisible
desktop, each group of tests with user data and a throwaway library of its own, the page driven through its DevTools port. "Core call"
means the command was called directly.

**In short:** the three failures of the first round are repaired. Two new small failures. What needs a game started, a real drag from
Windows, the Recycle Bin on or a Nexus Mods account is still open (at the end).

Automated: interface 327 of 327, core 362 passed, 0 failed, 12 ignored.

### FAILED (small): Ctrl+P first shows the files of the game that was open before

Repaired in `c2fb1ed`; see "The seven small failures, repaired".

- Steps: on the real setup, looking only. Cyberpunk 2077 open, Ctrl+P, type `.ini`, Escape. Open Crimson Desert, Ctrl+P, type `.ini`.
- Expected: Crimson Desert's files, or none until they are found.
- Happened: Cyberpunk's (`global.ini` of Cyber Engine Tweaks and so on) for 0.2 s, then Crimson Desert's. The other way round for 0.9 s.
  Three of three switches. Enter in that time was not tried.
- Why (INFERRED): `#found` in `gamefolder.svelte.ts` doesn't know its game, and stays while the words are the same.

### FAILED (small): New File... in a mod's window opens another file when no text file was open there yet

Repaired in `b210e15`; see "The seven small failures, repaired".

- Steps: open a mod's window, Files, right click on a folder, New File..., type `first.txt`, Enter.
- Expected: the new file is open in Text Files, as VS Code does.
- Happened: it is made in the right place, but the editor shows the mod's first text file (`a.ini`). Four of four times in a window just
  opened; right once a text file had been open. What is typed next goes into the wrong file.
- Why (INFERRED): in `TextFiles.svelte` the list of files doesn't have the new one yet, so `file` is set to null and then to the first.

### The list "Test again"

| Test                                                                                         | What happened                                                                                                                                          | Result     |
| -------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------- |
| 1. Bin off: delete a mod                                                                     | "Failed to delete using the Recycle Bin. Do you want to permanently delete instead?" Cancel: the mod stays, also in the list. Delete Permanently: gone | passed     |
| 1. Bin off: three mods at once                                                               | One question, all three gone                                                                                                                           | passed     |
| 1. Bin off: update a mod                                                                     | The new version is in, then the same question names the old one, in `Replaced\`. Cancel leaves it there                                                | passed     |
| 1. Bin off: a save and a folder save copied over others (core call)                          | The old ones stay beside the new ones as `.old`. The question that follows in the interface was not seen                                               | passed     |
| 1. Bin off: Game Output into a mod that has the file (core call)                             | Refused with the reason; the mod's file and Game Output are as they were                                                                               | passed     |
| 1. Bin on; something larger than the bin                                                     | Needs the user's Recycle Bin settings changed                                                                                                          | not tested |
| 2. Double click on Install, 80, 150, 300 and 450 ms apart                                    | One installed each time. Two different Installs 0.55 s apart: both installed                                                                           | passed     |
| 3. Command Palette > Refresh, a new archive in the folder                                    | Listed at once                                                                                                                                         | passed     |
| 4. Cancel a 1.5 GB install                                                                   | The log says "was cancelled", no ERROR. Nothing in `Mods`; an empty `.installing` stays                                                                | passed     |
| 5. A copy in another folder of the mod, and a file made in a hidden folder, then two updates | Keep My Changes: both are there each time                                                                                                              | passed     |
| 5. Delete a file with text not saved                                                         | "What you typed there and didn't save is lost."                                                                                                        | passed     |
| 6. Three quick clicks on a tab's x                                                           | Three tabs closed                                                                                                                                      | passed     |
| 7. View > Appearance > Zoom In by mouse, then Down                                           | The mod list has the keyboard                                                                                                                          | passed     |
| 8. Cancel while 7-Zip is set up (a `.rar`)                                                   | Stops at once, twice; nothing installed, Install is back                                                                                               | passed     |
| 8. Files of mods in tabs, restart                                                            | All tabs are back in their order, the same one active, with its text                                                                                   | passed     |
| 8. The window's title                                                                        | "same.ini - Saves Game - Stroma", "Default - Small Game - Stroma"                                                                                      | passed     |
| 8. Saves & Settings: times                                                                   | Right for a save of now and one of yesterday                                                                                                           | passed     |
| 8. Names of rows for a screen reader                                                         | The rows of Saves & Settings and Explorer have whole names. Narrator itself was not listened to                                                        | partly     |
| 8. Close while a delete fails (its last file held open)                                      | Stroma stays open and says why. The mod's other files are gone by then (it was Delete Permanently)                                                     | passed     |
| 8. A game that isn't installed                                                               | Conflicts and Explorer: "Small Game isn't installed on this PC."                                                                                       | passed     |
| 8. Cancel a launch; pause two downloads; update several with a free account                  | A game or the user's account                                                                                                                           | not tested |

### Phases 5 and 6

| Test                                                                                                         | What happened                                                                                                                            | Result |
| ------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------- | ------ |
| Three selected mods dragged below another                                                                    | All three there, in their order                                                                                                          | passed |
| A row of Downloads dropped between two mods among 300                                                        | The label says "below Mod 102"; installed there, and selected. Esc in the drag: nothing installed                                        | passed |
| Two files of a mod dragged into another folder, then an update                                               | Asks before it moves them; Keep My Changes puts the new version's files there too                                                        | passed |
| Undo: drag of three, two turned off, one moved, a mod deleted; then Redo                                     | Back to the first order and forward again; the deleted mod stays gone, and too many Ctrl+Z do nothing. Two profiles have their own steps | passed |
| Conflicts: Go to, Move Below, Compare with                                                                   | Each does what it says. In Compare the right side was changed and saved: only that mod's file changed                                    | passed |
| Previous and Next in a mod's window (Alt+Up, Alt+Down)                                                       | "2 of 2" to "1 of 2"; stops at the ends                                                                                                  | passed |
| Fix Files: three files dragged into a folder, Space, Leave Out, Save                                         | The mod's folder has them so                                                                                                             | passed |
| Import Backup over a folder with only kept downloads (core call); with another file beside them              | Mods, order and the kept archive are there. With the other file: refused, nothing changed                                                | passed |
| Maximize, by the messages Windows sends to the window over it                                                | Maximizes and restores; left while pressed does nothing; lies over the button at three zooms, after full screen and with Settings open   | passed |
| Maximize with a real pointer: the light under it, the layouts, the window's top edge, 150 %, a second screen | Not possible on the invisible desktop                                                                                                    | open   |
| 300 mods, away and back ten times                                                                            | Worst gap between two frames 18 ms (debug build), no long task, place and selection kept                                                 | passed |

### Programs that see the mods

Own small programs, run from Stroma as tools of The Witcher (never launched itself; its folder was the same before and after). The card and
the warning that the mods didn't come in are the same for a tool and a game. A game itself: next part.

| Test                                                                       | What happened                                                                                                                                      | Result |
| -------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- | ------ |
| A 64-bit and a 32-bit tool, 13 s each (the warning comes after about 10 s) | The card goes from "was started with" to "sees Saves Game's files with the mods" within 0.3 s. No warning                                          | passed |
| A tool that writes two files                                               | They are in Game Output, not in the game's folder: "'Slow64' ended. 2 files it wrote are in Game Output." One that writes nothing: no notification | passed |
| A tool that misses a DLL                                                   | "'Missing' ended right away: a file it needs is missing, 0xC0000135."                                                                              | passed |
| A file made in a mod while it runs (core call)                             | Refused: "it is running: close it first"                                                                                                           | passed |
| A tool run while a mod of 120,000 files is deleted                         | Waits 6.4 s for the delete ("Deleting 1 mod"), then starts by itself                                                                               | passed |

### A game started: The Witcher 1, three times

From the test library, on the visible desktop, "Mods Outside Stroma" off in the installed Stroma for that time (the user's OK) and on again
afterwards. Saves, registry settings, the game's folder and the installed Stroma's files were compared before and after: the same, but for
the dates of Stroma's two files in `System`.

| Test                                       | What happened                                                                                               | Result     |
| ------------------------------------------ | ----------------------------------------------------------------------------------------------------------- | ---------- |
| First launch                               | "Checking Game Files" for about a minute (2,993 files) with its percentage, then the game starts by itself  | passed     |
| Second and third launch                    | The game's process is there after 0.5 s                                                                     | passed     |
| The running card                           | "Saves Game Is Running. It runs with the mods of its A profile"; no false warning in the longest run (24 s) | passed     |
| Unlock                                     | The card goes. Launch is greyed; Enable, Rename and Move To stay, for the next start                        | passed     |
| Delete in the mod list while the game runs | See below                                                                                                   | **FAILED** |
| The game closed by its window              | The card goes at once, no notification, Stroma's DLL and `StromaVFS.toml` are out of the game's folder      | passed     |
| The game ended by force after 7 s          | "Saves Game ended right away: exit code 1." The DLL and its file are out too                                | passed     |

Not looked at: whether the game reads a mod's file (the test mods hold none it knows), a save made in the game, Cancel while mods are
prepared.

#### FAILED (small): the mod list deletes a mod while its game runs, the mod's window doesn't

Repaired in `8b750a2`; see "The seven small failures, repaired".

After Unlock, right click on a mod: Delete is not greyed, and Del asks "Are you sure you want to delete 'One'?". In a mod's own window
the same Delete is off, with "... is running" (`windowActions` in `Workbench.svelte`; read in the code, not clicked). The list's command
(`commands.delete` in `modlist.svelte.ts`) has no such check, and the core doesn't refuse either: a core call got as far as the Recycle
Bin, which refused only because it is off here. The running card itself says that a game can fail when a mod it uses is removed.

### On the real setup, looking only

An optimised build. Up in 0.7 s. Two games away and back eight times, and the arrow held in 356 downloads: no gap over 6 ms. Ctrl+P with
386 mods: the first files after 0.9 s, later 0.3 to 0.4 s, one gap of 48 ms while typing. 954 entries compared before and after: nothing
changed.

### Small things seen

- After Cancel in "Failed to delete using the Recycle Bin", an error notification says that the mod couldn't be moved to the bin. The user
  has just answered that; in VS Code's source nothing follows a Cancel there (`fileActions.ts`).
- The same refusal is an ERROR in the log each time, also when the user then deletes for good.

### On the user's screen: files from Windows, Maximize (2026-12-25)

Same build (`a1b130f`'s code), debug, the throwaway library beside a real Explorer window, driven with real mouse input.

| Test                                                                                   | What happened                                                                                                               | Result     |
| -------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------- | ---------- |
| An archive over the mod list, Escape                                                   | "below Fixme" at the pointer; Escape: the drag is gone, nothing installed                                                   | passed     |
| An archive dropped between two mods; two at once; below the last one                   | Installed where the label said, and selected. Of two, the one held by the pointer comes first, as Windows hands them over   | passed     |
| An archive and a text file together                                                    | The archive is installed at its place; a notification says why the text file isn't                                          | passed     |
| An archive with an installer dropped between two mods                                  | Its installer opens; after Install it is where it was dropped                                                               | passed     |
| Only a text file, or only a folder, over the mod list                                  | Refused, but the label says "From another game"                                                                             | **FAILED** |
| An archive over an editor with a file open (Game.toml)                                 | The sheet "Install into Small Game · Default"; Escape leaves nothing; dropped: asks Replace / Keep Both as the mod is there | passed     |
| A text file, a folder over the same editor                                             | "Stroma installs .zip, .7z and .rar archives"                                                                               | passed     |
| A file onto a folder of a mod's window; a file and a folder onto its top               | "Copy into 'data'", "Copy into 'Dragmod'"; they are there                                                                   | passed     |
| The same file again                                                                    | Asks before it replaces                                                                                                     | passed     |
| Copied in Explorer, Ctrl+V on a folder in the mod's window                             | Asks "Are you sure you want to paste 'extra.txt'?", then it is there                                                        | passed     |
| Maximize: the light under a real pointer, pressed, clicked, let go beside it           | Lights up, darker while pressed, maximizes and restores to the same place; let go elsewhere: nothing                        | passed     |
| Resting on Maximize                                                                    | Windows 11's layouts show, the button stays lit                                                                             | passed     |
| The window's top edge above Maximize                                                   | The resize pointer; pulling it resizes the window                                                                           | passed     |
| Double click on the title bar, pulled down from maximized, dragged to the screen's top | Maximizes; comes off at its old size; maximizes                                                                             | passed     |

Not tried: 150 %, a second screen (this PC has one).

#### FAILED (small): a file that is no archive "is from another game"

Repaired in `1a0f828`; see "The seven small failures, repaired".

Over the mod list, files without an archive have an empty `game`, and `over` in `ModList.svelte` answers "From another game" before
anything else can say why. The editor's own place says it rightly ("Stroma installs .zip, .7z and .rar archives", `noDrop` in
`Workbench.svelte`); the list lies over it.

### Also, on the invisible desktop (2026-12-25)

| Test                                                                                         | What happened                                                                                                              | Result |
| -------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- | ------ |
| Storage: a game dragged onto another library (its own, Esc, dropped)                         | Says nothing on its own library, "to ..." on the other; Esc: nothing; dropped: moved without a question, and says so       | passed |
| 2.1 GB (3 files) dropped into a mod's folder                                                 | "Copying 3 files into Alpha" in the status bar, done in 0.4 s (same drive), worst gap between two frames 10 ms             | passed |
| Dark and Light High Contrast: drop line, drag label, mod window, Storage, Conflicts, palette | Borders, the line and the label can be seen (looked at pictures, not measured)                                             | passed |
| Parity checks (`*_bg.py`), run again                                                         | As before: 17 finished, 10 stopped. The ones that stopped want the dev server or the "Parity" profile, so they say nothing | open   |

### With a Nexus Mods account (2026-12-25)

A Premium account, on the invisible desktop, in a test library with Skyrim Special Edition: the interface and core of `a1b130f`, plus an
experimental game file that isn't in this repository. Nothing was endorsed, tracked or changed in the account.

| Test                                                                       | What happened                                                                                               | Result    |
| -------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- | --------- |
| Choose Nexus Page: a pasted link, a number, another game's link            | The page; the page; nothing found. Then its files, "I Don't Know" last; Mod.toml has page, file and version | passed    |
| Choose Nexus Page: a name, the catalogue read before                       | The mod and its likes, best first                                                                           | passed    |
| Choose Nexus Page: a name, the catalogue never read before                 | "No matching mods" for 25 s                                                                                 | FAILED    |
| Check for Mod Updates, Update All Mods with one update (12 to 13)          | Said, listed and ticked, installed; the old version's deletion asked about (no Recycle Bin here)            | passed    |
| Reinstall; Install Another Version, down to 12 and up again                | The downloaded ones first, "installed" at the right one, downloaded and installed in place                  | passed    |
| The Nexus Mods tab of a game with about 148,000 mods                       | The first cards at once, usable while the rest is read; goes on at the next start                           | passed    |
| A mod's page: description, Read More, Show Less                            | 200 px, all of it with its pictures                                                                         | passed    |
| Download 176 MB: Pause, Resume                                             | Stops at 4.7 MB with Resume and Cancel, the page's button says Resume; goes on from 4.7 MB                  | passed    |
| Stroma ended by force at 156 MB, started again                             | Install on the page goes on from 156 MB. Resume Paused Downloads isn't offered                              | see below |
| Closing while it downloads                                                 | "Do you want to close Stroma while it is still working?", names it; Cancel: it goes on                      | passed    |
| Cancel                                                                     | No file left                                                                                                | passed    |
| Nexus Mods answers a download with 500                                     | "Couldn't download ...", Retry, Show Output; Retry not pressed, a new Install worked                        | passed    |
| Mod Manager Download (the link given to a second start), another game open | Downloads into the right game, offers Install, the open game stays                                          | passed    |
| The same for a game that isn't in Stroma                                   | Passed on to the program that had the links before, as meant                                                | passed    |
| Collections view, a collection's page                                      | Listed; revision, size, mods and description show. None was installed                                       | passed    |

Not tried: Retry after a failed download, a free account, Update All with several mods, Auto Update, installing a collection, a click on the website itself.

#### FAILED (small): Choose Nexus Page finds nothing while the catalogue is read for the first time

Repaired in `53dee91`; see "The seven small failures, repaired".

`choosePage` searches `host.cards() ?? []`, so a catalogue that was never read looks like one without the mod: "No matching mods. Paste the
link of its page". For a big game that lasts minutes. It should say that the mods are being read, and search what is there already, as the
Nexus Mods tab does.

#### FAILED (small): a long path runs out of a notification

Repaired in `09b448f`; see "The seven small failures, repaired".

A path without spaces is wider than the notification (462 px in 386 px) and is cut off at its edge. `.message` in `Notifications.svelte` has no
`overflow-wrap`.

#### To think about: a download cut off by a crash

The part is kept and used, but nothing shows it: no paused download, and the button says Install.

### With the Recycle Bin on (2026-12-25)

Turned on for one drive with the user's OK, off again after. On the invisible desktop, in the test libraries.

| Test                                                | What happened                                                                                          | Result |
| --------------------------------------------------- | ------------------------------------------------------------------------------------------------------ | ------ |
| A mod deleted                                       | One question, "Move to Recycle Bin", says it can be restored; it is in the bin; the next row is active | passed |
| Restored from the bin in Windows, then Refresh      | Every file back, letters like ü and ł too. The mod is at the bottom of the list and off                | passed |
| Three mods at once                                  | One question that names them; three entries in the bin                                                 | passed |
| One file in a mod's window                          | One question; the file is in the bin                                                                   | passed |
| Reinstall a mod                                     | No question; the old version is in the bin                                                             | passed |
| A mod larger than the bin (a sparse file of 120 GB) | Two questions, one after the other. Nothing is deleted before Stroma's own is answered with yes        | FAILED |

Not tried: Delete Permanently in that last case, a restore while the mod's name is taken again.

#### FAILED (small): two questions for something larger than the Recycle Bin

Repaired in `9f7aa8b`; see "The seven small failures, repaired".

Windows shows its own first ("This folder is too big to recycle. Do you want to permanently delete it?", Yes or No). Whatever the answer,
Stroma then asks "Failed to delete using the Recycle Bin. Do you want to permanently delete instead?". After No, its reason reads "Windows'
error 0x80270000"; after Yes, the log says "Windows deleted something for good", though everything was still there. In `recycle_bin.rs`,
`FOF_WANTNUKEWARNING` brings up Windows' question in spite of `FOF_NO_UI`; the comment there expects none without a window.

#### To think about: where a restored mod goes

It comes back at the bottom of the load order and off. Its old place is gone from every profile, as the question says ("It leaves every
profile").

### The seven small failures, repaired (2026-12-25)

Commits `1a0f828` to `9f7aa8b`, tried on the invisible desktop in the test libraries. A build with the old interface, run first with the
same steps, still showed 3, 4, 5 and 6. Automated: interface 331 of 331, core all passed; `lint:ui` and `lint:core` clean.

| Failure                                    | What happens now                                                                                                                                                                                              | Result     |
| ------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- |
| 1. Deleting a mod while its game runs      | A tool with the mods running, after Unlock: Delete is greyed; Del says "Saves Game is running: its mods can be deleted once it is closed."; Clean Up Unused Mods is off; the core refuses. Back after the end | passed     |
| 2. Ctrl+P after another game               | Skyrim's `.ini` files, then The Witcher's: none of Skyrim's showed, the right ones after 0.12 s                                                                                                               | passed     |
| 3. New File... in a mod's window           | The new file is open; what was typed and saved is in it, the mod's first text file is unchanged                                                                                                               | passed     |
| 4. A text file or a folder over the list   | "Stroma installs .zip, .7z and .rar archives"; an archive still shows its place. The window's drag events were sent by the test, not by a real drag                                                           | passed     |
| 5. Choose Nexus Page, catalogue never read | "No matching mods yet: still reading the list (640 of 148416)", the line under the box moves; the mod shows when its page is in (22 s)                                                                        | passed     |
| 6. A long path in a notification           | Goes on in the next line: 386 px in 386 px (462 before)                                                                                                                                                       | passed     |
| 7. Something larger than the Recycle Bin   | With the bin off: one question from Stroma, nothing gone after Cancel                                                                                                                                         | passed     |
| 7. The same with the bin on                | Needs the user's Recycle Bin turned on again. The comparison of sizes has a test of its own; reading the bin's limit from Windows hasn't run with the bin on                                                  | not tested |

### Still open

- **With a game started:** a start slower than ten seconds, a launcher of its own (none of the games Stroma can start with mods opens one on
  this PC), Cancel while mods are prepared, a save made in the
  game, the file commands of a mod's window greyed out, Show in Game Log, Own Settings' first start.
- **The user's account:** what is named under "Not tried" above.
- **Not done:** Narrator by ear, 150 % display scale, a drive pulled out, the parity checks
  that need the dev server.
