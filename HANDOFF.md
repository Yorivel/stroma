# Handoff

For the agent picking this up in VS Code on Windows. Branch `claude/kind-hopper-9t1a1w`, on top of 0.50.0 (`196b441`),
last updated 2026-12-24. Not merged, no pull request, no release. **Delete this file before merging.**

It was made in a Linux container: Stroma itself never ran. The interface was driven in Chromium over a made-up core, so
everything under "To check on Windows" is still open.

**Pull this branch and build it again before testing anything with saves.** And on the released 0.50.0 with Crimson
Desert, don't use Own Saves > "Move Them into the Shared Saves": it can delete those saves for good. Cyberpunk 2077 and
The Witcher aren't affected. This branch has the fix.

**Don't run a build of `a797a6c` to `01ad445`:** offline or over the hourly limit, they ask Nexus Mods for a mod's files
again and again without end. `4e2cc56` fixed it. Go by the newest commit.

**Two more builds not to use:** up to `ce34590` (from `8d4a217`) an update could install beside the old mod (fixed in
`0f99548`), and in `cbed076` what is done to several rows at once could change the wrong profile when another one was
opened meanwhile (fixed in `4c0523c`).

**Nor `e2f1503` to `e0154e1` for work on a mod's files:** a copy made inside a mod was lost at the next update.

**And not `9426a97` to `1e73ebb`:** closing a menu could take the whole window away (fixed in `3845cde`).

CI passed on `e58dc13` (interface, and the core's rustfmt, clippy and tests on Windows). See GitHub for later commits.

**Before building anything, read "How a feature behaves" in `CONTRIBUTING.md`:** what the audit taught, for every new
feature.

## First: update your own rules

The user asked for this on 2026-12-24: this is how they want you to work from now on, in all their projects, and in Stroma
too. Do it once, before anything else here:

1. **Find the rules you have now:** your user-level instructions, the ones you load in every project (Claude Code:
   `~/.claude/CLAUDE.md` and what it imports, `~/.claude/rules/`), this project's own (`CLAUDE.md`, `CLAUDE.local.md`,
   `.claude/`), and your saved memory. Read all of it and keep a copy of each file before you change it.
2. **Compare them with parts A and B below,** rule by rule. An earlier version of these parts may be there already.
   - Only in the old ones and still useful: keep it, in its own words.
   - The same in both: one rule, with what is useful from either.
   - New: add it.
   - Out of date, or against a new one: a critical change, see 3.
3. **Critical changes: ask the user, one at a time.** Critical is whatever removes a rule, reverses it or makes it weaker,
   and anything about safety, deleting, saves, privacy, git, releases or what you may do without asking. Show the old
   rule, the new one and what you recommend, wait for the answer, then go to the next. Until it is answered, the old rule
   stays. Make the other changes without asking.
4. **Save** part A in the user-level instructions and part B in this project's own. If git tracks that file, show the user
   the change before committing. No rule stands in two places.
5. **Tell the user** what was kept, merged, added and changed, and in which files. Then wait: the live tests start when the
   user says so.

### Part A: design philosophy, for every project

How things behave:

- **People already know how it works.** Take the best-known app of its kind, or the platform's conventions, as the
  model, and follow what it really does: keys, menus, focus, selection, wording. Check it, don't guess. A difference
  needs a written reason.
- **Finish the feature.** What a user would try next is part of it: several at once, the keyboard, the right-click menu,
  Escape, undoing it, the way back. Missing features a user would expect matter most.
- **What shows is true.** No mark, count or button without the behaviour behind it, no behaviour without feedback.
  "Nothing here" only once that was checked; loading and failed say so, with why and a way to try again.
- **It can be found.** What can be clicked, dragged or edited looks like it; unclear icons have a tooltip, and what is off
  says why. Before something is done, the interface shows what will happen.
- **Things can be taken hold of.** Look where dragging is what a user would try, between the app's parts and from outside
  it too. A drag shows what is carried, where it may go and exactly where it lands, and never leaves that unclear.
- **Whole journeys, not single screens.** Follow a task from start to end through every part it touches (find, install,
  put in place, correct, undo). Missing links, detours and half-finished states on the way are faults.
- **For everyone.** All of it works by keyboard with the focus visible, screen readers get names and states, reduced
  motion is kept, and nothing is told by colour or movement alone. Long work shows progress and can be cancelled.
- **Same thing, same way.** An action has one name, key and behaviour everywhere.
- **Several items are one action:** one question, one message that names what failed, and the rest still done.
- **Nothing is lost.** The new one is in place before the old one goes, and a deletion can be undone where possible. Ask
  only when something is really lost, and name it.
- **The place is kept.** Scroll place, selection, focus and half-typed text survive a refresh, a tab switch, a rename.
- **An action goes to what was picked when the user asked,** also when something else is open by the time it runs.

How it is built:

- Repair the cause in the shared code, not the place it showed, then look for the same cause elsewhere.
- No duplicate commands or business logic, no unnecessary abstractions.
- Keep the project's look, architecture and conventions. Never remove or simplify a feature silently.

How to work with the user:

- Look for what is missing without being asked, also what nobody requested yet. Not every convention belongs everywhere:
  the aim is one coherent app, not the most interactions.
- For a large change, show what was found and the plan first, then build it in phases.
- What you leave out, or know is missing, you tell the user. A line in a document isn't telling them.
- Keep apart what exists, what works, what can be found, and what is only planned.
- Check each finding against the code before fixing it. Quality comes before speed.
- Small commits, one logical change each, the project's checks run before each.
- No release, pull request or merge into the main branch unless asked.
- Real product decisions: ask one at a time, with a recommendation. Decide small things yourself and say so.
- Done means tried: with the mouse, with the keyboard only, with nothing there, with a lot there, with an error. Say what
  was tested, how, and what wasn't.
- Say briefly, in plain words, what you are doing now and then. Get the user's attention when something is ready or a
  decision is needed.

A project's own rules add to these. Where they conflict, the project's count, and the user is told.

### Part B: Stroma

- Part A applies in full. Its form for this project is "How a feature behaves" in `CONTRIBUTING.md`: read it before
  building anything.
- The model is VS Code, and following it is imperative. Where it has nothing like it: what Windows does. Differences and
  their reasons go into `docs/VSCODE-PARITY.md`.
- Protect the VFS, the files, the profiles, the plugins, and above all the saves.
- Commits, changelog, docs and checks as in `CONTRIBUTING.md`.
- Nothing risky on the user's real setup.
- On the released 0.50.0 with Crimson Desert, never use Own Saves > "Move Them into the Shared Saves".

### Then the live tests, once the user says so

Pull, build the newest commit, and go through the Windows checks below; on the real setup only those under "Safe on the
real setup". First: switching away and back with about 300 mods, and that the warning that the mods didn't come in never
shows falsely. Report problems instead of changing code: another agent works on this branch. Write `LIVE-TESTS.md`
(commit tested, steps, expected, what happened, passed / failed / not tested, log lines), without the user's name, email,
keys or full personal paths. Commit only that file, pull before you push, and never force-push.

## Test again (2026-12-24, after your live tests)

Thank you for `LIVE-TESTS.md`: all three failures were real and are repaired. The user says when to start. Add the
results to `LIVE-TESTS.md` under a heading of their own, with the commit.

1. **Recycle Bin turned off**, as on this PC: the steps are the first entry under "Phase 4" below.
   **And something larger than the bin** (throwaway drive or setup; ask the user first, as the bin has to be on with a
   small size): delete a mod bigger than it. It must stay, with the question. Gone without one is a failure; the log then
   says "Windows deleted something for good".
2. **Double click on Install** in Downloads, with several archives under 1 KB: one is installed, not the next as well.
   A click on another Install half a second later still works.
3. **Command Palette > Refresh** with Downloads open and a new archive in the folder: it is listed.
4. **Cancel an install:** the log says "was cancelled", without an ERROR.
5. **A mod's files:** copy a file into another folder of the same mod, then install a new version with Keep My Changes:
   both are there. Make a file in a hidden folder, then the same. Delete a file that is open in a tab with text not
   saved: the question says that the text is lost.
6. Three quick clicks on the x of a tab close three tabs, as in VS Code.
7. View > Zoom In by mouse, then an arrow key: the mod list still has the keyboard.
8. **The leftovers of phases 1 to 4** (built after your tests):
   - Cancel an install while 7-Zip is being set up, and a launch while the mods are being prepared.
   - Open a few files of mods in tabs, restart Stroma: the tabs are back.
   - The window's title in the taskbar and in Alt+Tab names what is open.
   - Saves & Settings: the times of the saves are right. Narrator reads whole names of rows.
   - Pause two downloads, clear their notifications: Resume Paused Downloads (Command Palette) goes on with both.
   - Update several mods at once with a free account: it asks before it opens several pages.
   - Close Stroma while a delete fails (a file of the mod open in another program): it stays open and says why.
   - A game that isn't installed any more: its Conflicts and Explorer say so.

## Phase 1 of the UX audit: built (2026-12-23)

"Nothing goes wrong, nothing is lost." Each finding was checked in the code first. `CHANGELOG.md` under Unreleased says
what changed for the user; in short:

- Deleting and replacing: the old one goes to the Recycle Bin, and only once the new one is in place. The uninstaller
  leaves files that aren't Stroma's. What the bin refuses is asked about.
- Saves: copying over a save, and moving saves into the shared ones, loses nothing.
- A game can't be changed while it moves, nor moved or removed while it runs, installs, downloads or is backed up.
- A 32-bit program that saves by renaming no longer reaches the game's own file.
- `Mod.toml` and `Collections.toml` with a mistake in them aren't written over.
- A drop goes where its line shows, also when the list changed meanwhile.
- Two games whose mods have the same number on Nexus Mods are told apart.
- Windows with something unsaved ask before they close.
- A view shows that it is being read, or why it couldn't be, with Try Again.

**None of it was seen on Windows.** In the table of suspected failures below, every row but the last ("The card says the
mods are in when they aren't") now checks a repair: the failure should no longer happen. New to check:

- The uninstaller's Cancel, in a throwaway Windows only: Stroma must stay installed.
- A new user data folder, one game with Own Settings, its first start: the settings the game writes are there afterwards.
- Move a game with its Nexus Mods tab, a collection and one of its files open: all three go on working.
- Pull a library's drive while Conflicts, Explorer or Downloads show: they say why they can't be
  read, and Try Again works once it is back.

## Phase 2 of the UX audit: built (2026-12-23)

"Every list, key and place behaves the same, as in VS Code." In short:

- Every list is one kind (`lib/list.svelte.ts`): the arrows move the active row only, Shift and Ctrl select, Ctrl+A takes
  the list, letters find a row, Tab goes on into the active row's buttons. Several rows can be picked in Downloads,
  Explorer, Conflicts and Saves & Settings.
- A view or tab comes back as it was left: scroll place, active row, selection, folds (`lib/place.ts`).
- The Explorer follows the open file's tab. Alt+Up and Alt+Down move mods and tools.
- Ctrl+F works in every tab and view (`lib/finds.ts`); the pages have a find box.
- What changed on the disk shows once the window has the focus again, and after every game or tool.
- Escape in a drag cancels the drag and nothing else.
- A crash of the core is in the log ("crash in ..."). Send that line with any crash.

**None of it was seen on Windows.** To try:

- The whole app without a mouse, then with Narrator: does it name the active row in every list, and say where a mod
  went when it is moved?
- 300 mods and 200 downloads: scrolling, holding an arrow down, Ctrl+A, Ctrl+F in the mod list.
- With those 300 mods, Alt+Tab away and back: the window mustn't stutter (the conflicts are read again each time).
- Delete a file from a mod's folder in Windows Explorer and put an archive into the downloads folder, come back to
  Stroma: both show without Refresh. The scroll place and selection must stay.
- Rename a mod, and leave the box open while you switch to another window and back: what you typed must stay.
- Save in a game with Saves & Settings open: the new save is there once the game ends.

## Phase 3 of the UX audit: built (2026-12-23)

"Stroma always says what it is doing, and how it ended." In short:

- Downloads, installs, collections and backups are in one list, each with progress, Cancel, and Retry when it failed;
  downloads can be paused. The button that started one shows it. Closing Stroma asks while something runs.
- An installed mod is turned on (setting `enable-new-mods`), selected and named. A free account does the same with Mod
  Manager Download and the archive in Downloads.
- Edits run off the window's thread, one at a time for each game (`alone` in `commands/mod_list.rs`). Launching, running
  a tool, restarting to update and closing wait for them (`edits` in `Workbench.svelte`).
- The running card says whether the mods really came in; at the end: ran without its mods, ended right away with which
  error, and which files were written.
- A menu or the palette closes as the keyboard leaves it. A game's Nexus Mods tab, collection or file brings its game
  along.

**None of it was seen on Windows; the Rust tests ran on CI.** To try (throwaway setup for the last three):

- Launch a modded game from Stroma, then from Steam: the card goes from "was started with" to "runs with" the mods. The
  game's log in Output starts with "... started with the mods".
- A game with a launcher of its own: no warning while only the launcher is open.
- A tool that writes files: at its end a notification with the number and Show Files. A game that wrote nothing: none.
- Double-click Install; cancel a large install halfway (nothing may be left in the mods folder); pause and resume a
  download (a pause lasts until Stroma closes).
- Turn two mods on and off quickly, then delete one: the list ends as clicked. Delete a mod of several GB: the window
  stays usable and the status bar says "Deleting 1 mod".
- Delete a mod of several GB and press Launch at once: the game starts after the delete. The same, then close Stroma: it
  says what it waits for, with Close Anyway.
- Take Stroma's DLL out of a throwaway game's folder and start it from Steam: the card warns.
- A tool whose exe misses a DLL: "ended right away: a file it needs is missing".
- A modded game with a slow start (over ten seconds): the warning must **not** show. It would be a false alarm.

Not done: cancelling "Setting up 7-Zip" and "Preparing Mods"; Update on many downloads with a free account opens a page
for each at once.

## Phase 4 of the UX audit: built (2026-12-24)

"Words, keys, menus, hints." In short:

- One name for each action in every menu and in the Command Palette, and one wording for every question before a deletion.
- Menus where there were none: empty space, text boxes, notifications, archives, the Output. Buttons in empty views.
- Sort By for Downloads and the mod list. Searches, folded sections and hidden sections are kept.
- Zoom (Ctrl+= and Ctrl+-), full screen (F11), F3, F6, Ctrl+Tab, Ctrl+K chords. In a narrow window the menus go under "...".
- One click shows a text file in the Explorer, a double click keeps its tab.
- Installers by keyboard: arrows in a pick-one group, a question before choices are lost.
- **A mod's files** can be made, renamed, moved, copied and deleted in its window. `Mod.toml` records it (`[[edited]]`,
  `[[moved]]`), and an update does it again to the new version, after asking (`library/mod_changes.rs`).

**None of it was seen on Windows; the Rust tests ran on CI.** To try:

- **The Recycle Bin, first of all (your FAILED test, phase 1).** `recycle_bin.rs` is new: it stops Windows before it
  deletes for good. Throwaway setup, bin off as on this PC: delete a mod. "Failed to delete using the Recycle Bin" must
  come, Cancel must leave the mod, Delete Permanently must remove it. The same for a save copied over another, an update,
  Game Output moved into a mod, and three mods at once (one question). Then with the bin on for that drive (ask the user
  before you change it, and put it back): the mod is in the bin, and no second question comes.
  `cargo test -p stroma -- --ignored what_the_bin` tries the same on two small files.

- Zoom at 100 % and 150 % display scale, and full screen: the window comes back at its size after a restart.
- Right click in a text box > Paste: Windows may ask for the clipboard. In a rename box and the Command Palette too.
- Help > About: a Windows box with the versions; Copy puts them on the clipboard.
- **A mod's files, in a throwaway setup:** rename a file, delete one, add one and edit one. Install a new version of
  the mod: it asks, "Keep My Changes" makes all four again, "Use the Mod's Files" none. Then the same with a renamed
  folder, and with a file you hid.
- Copy a file into another folder of the same mod, update: both are there.
- A new version with a folder where you made a file: the question names it under "can't be kept".
- Rename a file only in its letters' case (a.ini to A.ini). Delete a file, restore it from the Recycle Bin, update: it
  must stay.
- Cut a file in one mod and paste it into another; start the game: it gets the file from the second mod.
- The same commands while the game runs: greyed out.
- The mod's own `Mod.toml` still opens in 0.50.0 afterwards (it ignores the new tables, and drops them when it saves).

## Phase 5 of the UX audit: built (2026-12-24)

"Dragging." In short:

- One engine for every list (`lib/drag.svelte.ts`). The label at the pointer says where it would land when the line can't,
  and why a drop is refused.
- Several selected mods are dragged together. A folded group opens when rested on. Dropping under the last row works.
- **Installing at a place** (answer 15): a row of Downloads, a card of the Nexus Mods tab and an archive from Windows can
  be dropped between two mods. `install_mods` and `finish_install` take a `place`, `LoadOrder::put_at` applies it. A row
  in the list shows what is on its way.
- Files from Windows: "Install into Cyberpunk 2077 · Default" over the editor, only for archives.
- A mod's files dragged into its other folders. A game dragged onto another library.

**None of it was seen on Windows,** and files dragged from Windows were only imitated. In a throwaway setup, try:

- **An archive from Windows Explorer, first of all:** over the side bar the sheet shows its words; over the mod list the
  line is exactly under the pointer, at 100 % and at 150 % display scale and with Stroma zoomed in. Dropped, the mod is at
  the line, on, and selected. The list scrolls near its edges. Esc and leaving the window take the sheet away.
- The same with a .txt, and with no game open: a few words at the pointer, and nothing happens on the drop.
- An archive with an installer (FOMOD), and one that asks Replace or Keep Both, dropped between two mods: at the line.
- Drop one above a mod, and delete that mod before its question is answered: it goes to the end of the group and the
  notification says so.
- A card: hold it on the profile's tab for 1.5 seconds, then drop it in the list. With a free account the row waits; press
  Mod Manager Download on the page: the mod installs at the row by itself. Cancel on the row: the next link offers
  Install, as before. This uses the user's Nexus account: ask first.
- An installed mod's row from Downloads: it moves there, nothing is installed again.
- Three mods selected, one of them dragged into a folded group: it opens, all three go in, in their order. The same in a
  filtered list, and in one sorted by name (the label says what to do).
- With a game running, a drag in the list says so.
- A High Contrast theme: line, lit row and sheet can be seen.
- A mod's window: drag two files into another folder, then update the mod with Keep My Changes: they are there.
- Storage: drag a game onto a second (throwaway) library: it moves, with its progress.
- More tabs than fit: a dragged tab scrolls the strip at its ends.

## Phase 6 of the UX audit: built (2026-12-24)

"What is missing." This was the last phase. In short:

- **Undo** (answer 4): `library/undo.rs`, the last 50 changes of a profile until Stroma closes. Ctrl+Z, Ctrl+Y and
  Ctrl+Shift+Z in the mod list, two commands in the palette, Undo in the notification from ten mods on.
- **Conflicts** (answer 17): "Go to 'Gamma'", "Move Below 'Gamma'", and "Compare with 'Gamma'" for a text file.
- **A mod's window** (answer 18): Previous and Next with "3 of 12", Alt+Up and Alt+Down. Its Nexus description can be read
  before installing (answer 19).
- **Updates** (answer 16): Update All Mods..., Check for Mod Updates, the number on the Downloads icon. Install Another
  Version... in a mod's menu. Choose Nexus Page... for a mod Stroma couldn't match; Mod Organizer's `meta.ini` is read.
- **Finding things:** Ctrl+P finds the game's files and says which mod each is from. Show in Game Log in a mod's menu. A
  collection's mods are a list. All tabs come back with the next start.
- Import Backup takes a game's folder over that holds only its kept downloads. Windows 11's layouts at Maximize.

**None of it was seen on Windows.** In a throwaway setup, unless it says otherwise:

- **The Maximize button, first of all** (`maximize_button.rs`: a window of nothing lies over it, so a mistake there costs
  the button): a click maximizes and restores, at 100 % and 150 % display scale, with Stroma zoomed in, on a second screen
  with another scale, with Settings open and after full screen (F11). It lights up under the pointer, darkens while pressed
  and goes back when the pointer leaves quickly. Pressed there and let go elsewhere, nothing happens. On Windows 11,
  resting on it shows the layouts and one of them can be picked. The window's top edge above it still resizes.
- **Files from Windows into a mod** (`library/mod_additions.rs`; only imitated so far). Throwaway mods, a mod's window, Files:
  - Drag an `.ini` from Windows Explorer onto a folder, onto a file, beside the rows, and into a mod without files. The
    folder lights up and the label names it, exactly under the pointer (100 % and 150 %, Stroma zoomed). A folded folder
    opens after half a second. The file is copied, the original stays, and the row has an A.
  - Drop a folder `archive` onto a mod that has one: the question names the files both have. Replace: those are the new
    ones (the old ones in the Recycle Bin; with the bin off it asks before deleting for good), all others are still there.
  - A `.zip` dropped there is copied in as a file. The same one dropped on the mod list installs.
  - Copy two files in Windows Explorer, click a folder in the mod, Ctrl+V: it asks, then both are there. Again: "... copy".
    Copy another file inside Stroma after that and paste: that one. Copy in Windows once more: those.
  - A big file (over 1 GB): the status bar says "Copying", and the window doesn't stand still. From a USB stick pulled out
    half way: an error, and the mod is as it was.
  - Refused with a reason: `Mod.toml` to the top, a mod's own folder into itself, and everything while the game runs.
  - Then update that mod: the question names what you added, and Keep My Changes keeps it.
  - Cut a folder and paste it where one of its name is, Replace: they become one (it ended in "already exists" before).
- **Fix Files...** with several files: Ctrl+click three, drag them into a folder, Space, Leave Out. Save: the mod's folder
  has them so.
- **Undo:** move three mods, turn two off, delete a separator, sort with a tool. Ctrl+Z step by step to the start, Ctrl+Y
  back. Two profiles: each has its own steps. Undo after a mod was deleted: the rest goes back and the mod stays gone. In
  a text field Ctrl+Z is still the field's. Launch once afterwards: the game gets the order the list shows.
- **Update All Mods...** (uses the user's Nexus account, and downloads: ask first): the list is right, unticked ones stay,
  one that fails doesn't stop the others. Then Install Another Version... back to the old one: Auto Update is off for it.
- **Choose Nexus Page...** (account: ask first): for a mod installed from a file that isn't from Nexus. By name, and by a
  pasted link. Then its updates and description show. Copy a mod's folder with a `meta.ini` from Mod Organizer into
  `Mods\`: its page is there.
- **Ctrl+P** with a game of many files (safe on the real setup): how long the first key takes until files show, and
  whether typing stays smooth. Enter shows the file in the Explorer view, the button at its end the mod. After turning a
  mod off its files are no longer listed.
- **Compare with** on two mods' `.ini`: what differs is marked. Change the right side and save: the mod has it. Alt+F5. Open
  the same-named files of two mods in tabs of their own: both show their text (the second one was empty in 0.50.0).
- **Import Backup:** back up a throwaway game, remove it with its downloads kept, put one more archive into its
  `Downloads\`, import: mods and profiles are back, and all archives are there. With another file beside `Downloads\` it
  still refuses, and nothing is changed.
- **Tabs:** a collection and the Nexus Mods tab open, restart: both are back with their names, and are read when shown.
- **A collection's page:** arrows, Enter, a click, Ctrl+F.
- **Show in Game Log** after the game ran once with mods: its lines name the mod. It isn't in the menu without a log.

## Done

1. **Ignore Conflict (#84)**, `8d93dc5`. A file in the Conflicts view (and in a mod window's Conflicts tab) has Ignore
   Conflict in its menu; the eye in the view's title, Show Ignored Conflicts, shows the ignored ones dimmed.
   - Core: `LoadOrder::ignored` (`library/load_order.rs`), written as `[[ignored-conflict]]` with `file` and two `mods`;
     `conflicts.rs` marks each `Contest` with the mods it is `ignored` with; the command is `ignore_conflicts`.
   - Interface: `withoutIgnored` and `anyIgnored` in `lib/tree.ts`. `Workbench.svelte` has `allConflicts` (everything)
     and `conflicts` (what shows), and the mod list's flags, counts and row colours come from the second.
   - The toggle is `show-ignored-conflicts` under `mod-list` in `State.toml`.
2. **Menu defects**, `60c9ec3`, from the audit below.
3. **Tests** for `filters.ts`, `output.svelte.ts` and `slowclick.ts`, `bc26125`. (The downloads, mod list, browse and
   storage files, which the user was first told had none, already have theirs.)
4. **The Nexus Mods tab's header** (`NexusBrowser.svelte`), as Home's: the user picked it from six mockups. It replaces
   the Show and Only chips #87 had decided on.

The commits are authored `Claude <noreply@anthropic.com>`, not the project's own address `CONTRIBUTING.md` asks for.

### Decided without the user, to confirm

The user said yes to the first three as defaults; the last two came up while building.

- An ignored conflict is one file between two mods, not the file everywhere and not the whole pair.
- It is kept per profile (a duplicated profile takes its copy along).
- Nothing is ignored by default (no built-in readme or licence rule).
- Packed files the archive has no name for ("12 files, inside x.archive") can't be ignored: nothing tells them apart.
- A mod whose conflicts are all ignored is no longer dimmed as fully overridden, as its flag is gone too.

## To check on Windows

- `npm run tauri dev`, and go through what follows in it.
- Ignore a conflict on a real setup: it leaves the view and the arrows, survives a restart, and follows a mod's rename.
  Launch the game once: the same mod must still win the file.
- The same for a file inside an archive (Cyberpunk 2077): it should disappear from both mods' sides.
- The Nexus Mods tab's header with a real catalogue: while scanning, and after a scan that failed.
- `CONTRIBUTING.md`'s live comparison with VS Code for the new title button and menu entry. No check in
  `tools/parity/checks` was run or added: they need Windows and both apps open.

## Live tests for the UX audit

A second agent is auditing the whole interface against VS Code from the cloud. **Test and report only: change no code
for these.** The user wants to see the complete audit and its plan first, and decides what gets built.

Run this branch (`npm run dev:parity`), not only the installed Stroma, which may lack what is new here. For each test
note what you did, what happened, what VS Code does in the same place, and a picture where it helps. Write it to
`LIVE-TESTS.md` beside this file and push it to this branch, so the cloud session can read it (delete it before merging
too).

### Safe on the real setup

- `tools/parity/checks` with VS Code open (some take over the mouse and keyboard, 55 seconds at most: tell the user).
- The list above, except launching: ask before starting a game.
- The whole app without a mouse, then with Narrator, in a long mod list and a long downloads list.
- Windows' display scale at 100 % and 150 % (Stroma has no zoom keys yet); both High Contrast themes; whether Storage's title is cut off.
- Dragging files from Explorer over the window (cancel with Esc): what shows, and where.
- Maximize: whether Windows 11's snap layouts show on resting on it.

### Only on a throwaway setup

**Never on the user's real library, game, mods or saves.** Everything here was read in the code and has not been seen
happening; the point is to find out whether it does.

**Separate user data alone is not enough.** A Stroma that takes itself for a new install adds the `StromaLibrary` folder
of every hard drive by itself, the real one included, and Add a Game... recommends that same folder. So, before the
first start:

1. Set `STROMA_USER_DATA` to an empty folder, and make `User\State.toml` in it with the one line
   `last-version = "0.50.0"`: then it doesn't search.
2. In Add a Game..., always pick "Choose a Folder of Your Own..." and an empty folder; never the recommended place, and
   never the command Find Libraries.
3. For a game that can play mods outside Stroma, answer "Keep It Off". Don't press Launch, Play Vanilla or Clean Up
   unless a test needs it, and then ask the user first: Stroma knows games through Steam, so they touch the real game's
   folder.
4. **Before each test, look in `User\Libraries.toml` of the test user data: it may name only the test folder.** If a
   real library is in it, stop; Forget Library... in Storage takes it out and deletes nothing. Then look again.
5. Never run `Stroma.exe --uninstall`, not with the test user data either.

6. **Saves and settings: the shared ones are the user's real ones**, in their Windows folders, whatever library the test
   uses. Before any test with saves, copy the real saves folder somewhere else, and compare the two at the end. Give two
   test profiles Own Saves with "Start Empty", put made-up files in with Open Saves Folder, and copy only between those
   two. Never "Shared Saves", never "Move Them into the Shared Saves", never to a profile without Own Saves, and delete
   nothing in a group that says "shared". The same goes for Own Settings.
7. When Stroma asks for a folder, pick an empty folder, never a whole drive: for a drive it takes the `StromaLibrary` on
   it.
8. Don't sign in or out of Nexus Mods, and leave the settings Nexus Mods Links and Archive Menu alone: the installed
   Stroma shares them.
9. Don't make the Recycle Bin smaller to test a mod bigger than it: what the user has in it can be dropped. Use a small
   virtual disk for the test library.
10. After a test that started a game the user mods for real, start the installed Stroma once: it puts its own DLL back.

11. Don't launch a game there that the installed Stroma has with "Mods Outside Stroma" on: its DLL lies in the game's
    folder, and the test build refuses to launch or takes the DLL over. Use another game.

If a test can't be done without touching the real game or library, skip it and say so in the results.

| Suspected                                                                                | Where                                                                                       | Test                                                                                                                                                                                 |
| ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Uninstalling with Delete Library deletes the user's other files in that folder, for good | `uninstall.rs`, `ask_library`, `delete_keeping`                                             | Don't run the uninstaller on a PC with a real library: it asks about each library it finds, and deletes the sign-in. A test in a temporary folder with a foreign file in it shows it |
| A failed update leaves the old version in the Recycle Bin and no mod in the list         | `library/install.rs`, recycle, then rename                                                  | Update a mod while a program holds its staging folder                                                                                                                                |
| Copying a save over one replaces it for good, and a folder save is merged                | `profile_folders.rs`, `copy_save`                                                           | Between two test profiles with Own Saves only (rule 6); look in the Recycle Bin                                                                                                      |
| Moving Game Output into a mod replaces its files for good                                | `library/mod_files.rs`, `output_into_mod`                                                   | Move a file the mod already has                                                                                                                                                      |
| A game being moved to another drive can still be changed; the changes are lost           | `commands/backups.rs`, `games/mod.rs` `move_to`                                             | Switch a mod on during the copy                                                                                                                                                      |
| Removing a game stops half way and strands its mods                                      | `games/mod.rs`, `remove` with Keep Downloads                                                | Keep a file in `Mods` open meanwhile                                                                                                                                                 |
| What the Recycle Bin refuses can't be deleted or updated                                 | `files.rs`, `recycle`                                                                       | A mod bigger than the bin                                                                                                                                                            |
| A 32-bit program that saves by renaming replaces the game's own file                     | `vfs-hook/src/lib.rs` `rename_target`, `maps.rs` `rename_info` (offsets of 64-bit programs) | A 32-bit test program that renames a new file over one of the game copy's                                                                                                            |
| The card says the mods are in when they aren't                                           | `running.rs`, `GameRunning.svelte`                                                          | Take Stroma's DLL out of the game copy's folder, start it from Steam                                                                                                                 |

Then, on the same setup: delete ten mods with thousands of files and see whether the window stands still.

## The user's answers to the UX audit (2026-12-23)

Decided one at a time, from the audit's 19 questions. All built.

1. **Deleting**: one rule. What is replaced or deleted goes to the Recycle Bin, what is replaced only after the new one
   is in place; nothing goes that isn't Stroma's; a question only when something is really lost.
2. **Clean Up Unused Mods**: a tick means delete; what an update left behind starts ticked, the rest not.
3. **Order**: dragging stays, several mods at once is wanted. #89's rules may come for exceptions; its other questions
   stay open.
4. **Undo**: the last 50 changes of a profile until Stroma closes (order, on and off, groups, deleted separators), and
   Undo in the notification after a big change. Not in the Edit menu.
5. **A new mod**: on in the profile it was installed from, off in the others, with a setting to have new mods start off.
   The message names the mod and offers Show in Mod List.
6. **Keys**: VS Code's for recent tabs, tab by number, reopening a tab, back and forward, moving mods (Alt+Up, Alt+Down),
   Ctrl+C, F3, F6, F11 and the number pad's zoom.
7. **Downloads**: several rows at once.
8. **Names**: one for each action. "Add a Game...", "Delete" for mods, "Duplicate Profile...", "Rename Profile...",
   "Delete Profile...", "Choose Parts...", "Reveal in File Explorer", "Play Vanilla", and "Download" with a free account.
9. **The title bar's box**: both in one, as VS Code: mods by default, `>` for commands, and Show and Run Commands on top
   when it opens.
10. **Explorer view**: one click previews a text file, a double click keeps its tab.
11. **A mod's files**: everything VS Code's Explorer has (new, rename, cut, copy, paste, delete, copy path). The user's
    idea with it: a flag on a mod they changed, and a notice before an update installs over it. `[[edited]]` in
    `library/mod_info.rs` already records text edits: extend that.
12. **Escape** closes the menu and the window, in all four windows.
13. **While dragging**: the line, as VS Code. Rows don't move apart.
14. **A refused drop** says why at the pointer; a greyed button says it in its tooltip.
15. **Installing by dropping at a place**: archives from Explorer, downloads and Nexus cards. With a free account the
    place is remembered until the file comes through the browser, at most until Stroma closes.
16. **Updates**: Update All Mods (Premium) and the number on the icon. Never by itself, as #46 decided.
17. **A losing file's menu**: "Go to 'Gamma'" and "Move Below 'Gamma'".
18. **The mod window**: Previous and Next, with the count.
19. **A mod's page** shows its Nexus description before installing, with Read More.

## The menu audit (#77)

Every menu was read in the source, and most were opened in the running interface. Not opened there: Game Output's row, a
collection's card, the Storage page, the text editor, the sort window and the mod window.

**Fixed**

- The Explorer's "..." opened an empty menu.
- The "..." of Conflicts, Tools and Collections had the Mods view's entries (Install Mod, Clean Up, saves folders).
- Keyboard Shortcuts: Add Keybinding... was there twice for a command without a shortcut.
- Reveal in File Explorer was offered for a mod whose folder is gone.
- The Delete key was written both `Del` and `Delete` in menus; now `Del`, as most had it.
- `State.toml`'s comments named a status bar item that doesn't exist and left out views and a column.

**The user's answers (2026-12-23), all built**: Browse Nexus Mods in View; Storage, backups and Preferences in File;
Check Game Files and Mods Outside Stroma in Run; Home's game menu without Recount Sizes, with Browse Nexus Mods and Open
Game Settings; Launch and Play Vanilla off for a game that isn't installed; Open on Nexus Mods in collections; Delete in
the Game Output window; Import Backup in the command palette; Go to Mod and Filter Mods in Edit instead of View (the
user chose this over VS Code's undo and clipboard groups).

**Logs in the Output view** (the user chose "game log first"): the channel list has each game with a session log
(`src-tauri/src/game_log.rs`, `src/lib/output.svelte.ts`). To try on Windows: play a game with mods and look at its
log during the run (Unlock first) and after it, started from Stroma and from Steam. Still open, for later: log files
mods write into Game Output, and what tools print (that changes how tools are started; ones with a console window need
care).

## Left out of the audit's fixes

None of it blocks the retest. Ask the user before starting on any of it; undo is the one to suggest first.

- Undo of file changes inside a mod, and of changes in the Fix Files window (the mod list has undo).
- Fix Files: renaming, cut and paste.
- Ctrl+drag to copy a file inside a mod.
- An `.exe` dropped on the Tools list to add it.
- Logs of mods, and the output of tools, in Game Output.

## Next

1. The checks above, in this order: "Test again", "Phase 5", "Phase 6". The UX audit's six phases are built.
2. #85 (mod details in the right card): how it opens is decided in the issue's comment.
3. #89 waits on its eight open questions. The Crimson Desert issues need the real game.
