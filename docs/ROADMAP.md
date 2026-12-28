# Roadmap

What Stroma does next, in order, and the decisions behind it. Tasks are GitHub issues, labelled with their milestone;
this file holds the plan and the decisions, and changes when they do.

## Decisions

None of these is final. Before revisiting a part or starting the next one, go over the decisions that touch it and
check they still hold with what we know now; change them here when they don't.

- **Name: Stroma** (Greek for a layer or bed, from the same root as _stratum_), "Stroma Mod Manager" in full. The
  working name was Strata, changed on 2026-11-14 because of Stratum, a mod manager for Bethesda games in
  development: almost the same word in the same niche. Checked: no game, mod or modding tool uses Stroma; the
  existing uses are in unrelated fields (a 2023 US application for workplace-safety software, a UK building-compliance
  company, a plant-care app). Check the EU register (TMview) once more before release.
- **One app per PC, libraries for the mods (decided 2026-12-13, #36; built).** It replaces the 0.1.36 workspace: with several setups, drives and
  copies, users ended up with several Stromas. Now, as Steam does with its library folders:

  ```
  %LOCALAPPDATA%\Programs\Stroma\   the app, per user (VS Code's User Setup); updates replace it
  %APPDATA%\Stroma\                 this PC's own: settings, keybindings, UI state, window, logs, tools, the
                                     known libraries, where each game is installed
  X:\StromaLibrary\                 a library: one per drive (Steam's X:\SteamLibrary), or a folder of the user's own
    Library.stromalibrary            the marker: the library's id and format version (TOML inside); a double-click
                                     adds the library to Stroma
    Crimson Desert\
      Game.toml                      which game (store + app id) and its settings; a folder with one is a game
      Mods\  Profiles\  Downloads\  Game Output\  Generated\
  ```

  - **A library holds per-game data only** (mods, profiles, load orders, part choices, downloads), nothing about the PC
    or the user: no full paths, no Nexus tokens (downloads from other tools may carry `.meta` files with tokens: a
    transfer leaves them out). Copied to another PC and added there, it works at once: the game is found by its store
    id, and nothing is deployed anywhere (see "The game folder is never written").
  - **Finding libraries:** each is known by its id plus its volume's id (Windows' volume GUID, which survives a drive
    letter change) and its path inside the volume; the letter is only shown. Missing: its id is looked for at the
    likely spots (drive roots, next to Steam libraries), then "drive not found"; plus Add Library..., the double-click
    on the marker, and an on-demand Find Libraries... a few levels deep (never Windows or Program Files).
  - **One library per drive, at its root, named `StromaLibrary` (user, 2026-12-14, #37):** `D:\StromaLibrary`; a
    game on Windows' drive gets `C:\StromaLibrary` (a folder at C:'s root needs no admin rights; to confirm), made
    only when a game there needs one, with a notice (a reset takes it along). A game's library follows from its drive,
    by default. Adding a game asks once: the default, or a folder of the user's own (Stroma VFS mounts mods from any
    folder on any drive; a missing drive stops the launch and names it). A folder of one's own gets a one-time notice
    that another PC has to add it by hand; Find Libraries only checks each drive's `StromaLibrary`.
  - **Downloads** live in the game's folder in its library by default; a transfer asks whether to take them along. A
    custom download folder is this PC's own, with a one-time warning that it won't travel. Missing archives can be
    downloaded again from Nexus (Mod.toml keeps the file id).
  - **Moving and backing up:** a Storage page (Steam's storage manager: each drive's library, its games and sizes;
    move a game to another library, back up or export one game, several or all) and a "Move your mods to another PC
    or drive" walkthrough (its place open since Home took over from the Welcome page), as VS Code's walkthroughs. A plain hand copy also works.
    **Storage page, first part (2026-12-14, #39):** it opens in the modal, where VS Code opens its Profiles editor now
    (checked live), in that editor's layout: libraries left under "Add Game..." (its arrow: Add Library..., Find
    Libraries, Import Backup...), the selected one's drive (usage bar) and games (sizes counted after it shows). Remove,
    Back Up (plain `.zip`, mods always, profiles and downloads asked), Import and Move to Library are built.
    **Explorer view (2026-12-15, #48):** where every library, game and folder was, with the same actions, and the
    breadcrumbs' pickers for the open game. The Storage page stays for the drives and for comparing sizes (decided in #48).
    Since 0.39.0 (#78) the Explorer shows the game's folder as the game sees it; the places moved to the breadcrumbs'
    pickers and an Open Folder submenu on the game's menus.
  - **One Stroma, one manager per game:** a second launch, a double-clicked library or a game already open goes to
    the running Stroma and its tab (VS Code focuses the window that has the folder). Between Stromas (another Windows
    user, another PC on a shared drive) a lock file in the game's folder names the holder; the other one can look,
    not change; Take Over only when the holder is provably gone (same PC: its process ended; another PC: the user
    decides), never on a timer.
  - **Edge cases settled:** the same game twice on a PC (Game.toml has the store too; ask which install); a game Steam
    moved to another drive; a library from a newer Stroma ("update Stroma first"), older ones upgraded on open; saves
    that belong to a profile travel, the game's own save folder doesn't; long paths checked early.
  - **No migration:** the earlier workspaces were test setups (the user's included); Installs.toml and the setup
    page's Update It / Open It go.

- **Install and uninstall exactly as VS Code (decided 2026-12-13, #27, #36):** a `StromaSetup.exe` built with Inno
  Setup (VS Code's): licence, destination, Start Menu folder, tasks (desktop icon, the `.stromalibrary` file type,
  Stroma's own tasks on a first install: Nexus Mods links and "Install with Stroma" on archives, built 2026-12-15),
  launch. Updates stay Stroma's own exe swap (built 2026-12-13: a silent
  setup can't replace the running exe, and the swap keeps Restart to Update's window until the new one has drawn; the
  Apps list's version is written after it). First start (built 2026-12-13): VS Code's current
  onboarding instead of the walkthrough first planned (VS Code itself moved to it: sign in, then the colour theme),
  over Home; existing libraries are found by themselves (and by Find Libraries). Uninstall (built 2026-12-14, `uninstall.rs`): Stroma
  itself always goes; "Also remove my Stroma settings and sign-in" (off by default, VS Code keeps them) and "Also
  delete libraries" (off; per library, downloads separately, confirmed), run through `Stroma.exe --uninstall` first.
- **The game folder is never written (the user's rule, 2026-12-13: "never, ever").** Not during a session, not
  for a loader, not by links: mods reach the game through Stroma's own file system (#14, docs/VFS.md), with nothing put down,
  moved or linked in the game's folder. **Except known setups with a proven method of their own (the user, the same
  day):** Crimson Desert keeps its plan below (our loader and the ASI mods in `bin64` for a session, recorded and
  removed after exit, replayed after a crash), as DMM also handles mods there, until the VFS is proven on it:
  Crimson Desert is the VFS's first test, `bin64` and its ASI loader (decided 2026-12-13, docs/VFS.md). **And the
  folder DLL (the user, #44):** a game whose plugin allows it gets Stroma's one small DLL and its note in its folder,
  so its mods reach it however it is started; Crimson Desert's launch uses it in place of the session method (built
  2026-12-15, docs/VFS.md "The folder DLL"), Play Vanilla runs it without mods.
- **Clean Up with a choice (2026-12-25, the user's request):** the check's card says why the folder should be clean and
  offers, for the files ticked: Found Files; Game Output, so the game gets them through Stroma, with a copy in Found
  Files; or deleting them for good, asked first. A file that can't move is named
  and the rest go on. Steam's repair isn't started while a changed file was left on purpose: it would overwrite it. What
  was left is played as it is, without asking again.
- **Found Files, and the backups made (2026-12-25, the user's request):** what Clean Up took out shows in a pane at the
  bottom of the Explorer, to put back, make a mod of or delete. The Storage page lists the backups made with Back Up...
  on this PC, to import again. One word each: a backup is that `.zip` only; a clean-up's files are Found Files (their
  folder on disk stays `Found in Game Folder`, as earlier versions made it).
- **Setups of Mod Organizer 2 and Vortex (2026-12-25, the user's request):** Import from Another Mod Manager... copies
  the mods and makes the profiles; it reads their files with Stroma's own code and never writes to them. Not brought:
  Vortex's per-file choices, plugin orders, Mod Organizer 2's saves per profile.
- **Vanilla check, asking once (changed 2026-12-25, the user: more lenient on modded setups):** a folder that isn't as
  Steam installed it no longer refuses the launch. The first one asks (Play Anyway, Clean Up); from then on a launch
  isn't stopped, and only what is new there is told, until the folder is clean again. The mods are prepared from the
  folder as it is, so they go on top of what is in it. The one file that can't stay is another program's in the folder
  DLL's place: Play Anyway says so and moves it into `Found in Game Folder`. Without Steam's record the game starts
  unchecked. What the check compares and Clean Up does is as follows.
- **Vanilla check, refusing (changed 2026-12-14, #41; the refusing until 2026-12-25):** the expected files come from Steam's own manifest of the
  installed build (`depotcache`, a SHA-1 per file, no account). A modified, missing or extra file stops the launch;
  the cleanup moves extra and modified files into the game's library folder (original paths mirrored) to put back or
  make into a mod, and Steam's repair (`steam://validate/<appid>`) restores the rest. Files a game writes itself (crash
  logs and the like) go to Game Output. Steam first; other stores before release.
  **Built (2026-12-14):** Check Game Files (quick: only files changed since the last check are read; Read Every
  File on demand) and Clean Up (asked, files moved to `Found in Game Folder\<date>\`, then Steam's repair). Refusing
  the launch comes with the launch (M3).
- **Plugins, as in VS Code:** game definitions as plain files (paths, exe, store ids, where mods go); code plugins in
  WebAssembly (sandboxed, any language, only what Stroma grants them); interface contributions declared in the
  plugin's manifest (commands, menu items, status bar items, views). Crimson Desert support is built on the same
  boundary, so the plugin interface is proven by a demanding game from the start.
- **Own code only:** nothing from other mod managers. Crimson Desert's table layouts (DMM format 3) are re-derived
  from the game ourselves, not taken from CDUMM. Our MO2 for Crimson Desert work (loader, merge rules, patches) is
  ours and is the starting point.
- **Nexus Mods: Nexus's sign-in; a personal API key only until then.** Stroma connects to Nexus Mods through Nexus's
  own sign-in in the browser (OAuth, with the client id Nexus issues when it registers the app), as Nexus asks of
  public apps. Until Nexus registers Stroma, "Sign in with Nexus Mods" takes a personal API key instead (user's
  decision, 2026-12-12), as VS Code's GitHub sign-in falls back to a personal access token: a modal, Nexus's API Access
  page in the browser, an input box. The key is checked with Nexus, kept in Windows' credential store with the tokens,
  never shown or logged. Nexus's API Acceptable Use Policy tolerates personal keys only for apps in testing or for
  personal use, and Stroma's 0.x versions are test versions, public as they are. They say so where the key is asked for, in the README and in the
  guide (#134). The key path goes before the official release; with a client id, sign-in uses OAuth.
  Nexus registers apps after reviewing their code with the base framework in place (support ticket, 2026-11-18), so
  the framework is built ahead (`src-tauri/src/nexus/`); a build without the client id Nexus issues can't sign in and
  says so (#32). Stroma becomes the handler for nxm links only when the user turns it on (setup task, Settings,
  after connecting an account; built 2026-12-15, `shell.rs`), so it never takes them from another manager unasked:
  it names that program, asks, and gives the links back when turned off or uninstalled. Links of games Stroma doesn't
  manage go on to that program before Stroma opens (decided 2026-12-15).
- **License: MPL-2.0**, (2026-12-19): Stroma's own files stay open, plugins may use any license.

- **The Crimson Desert loader is rewritten in Rust (user, 2026-12-14)** on `stroma-vfs`, sharing the hook groundwork
  with `StromaVFS.dll`; MO2CDLoader stays the reference for which game functions to hook. A scripting API for game
  support (in Stroma and/or inside the game: scripts set hooks up, the hot path stays native; Lua or WebAssembly) is an
  idea for later, to be weighed with M7's plugin interface.
- **The core knows no game (user, 2026-12-14).** Everything game-specific (Crimson Desert's DMM layouts, ASI and
  game-root rules, merges, patches, the loader) lives in a game-support plugin folder, separate from the core, behind
  the interface the core calls. Crimson Desert's plugin is written as the example mod authors copy to add a game:
  readable, commented, nothing in it the core could do instead. M3 starts by moving the existing Crimson Desert code
  (`library/dmm.rs`, the ASI rules in `install.rs`) out of the core.
- **Stroma ships no game plugin (user, 2026-12-14).** A fresh install is the core only; when Stroma finds a game, it
  fetches that game's plugin, if one exists, as VS Code offers the extension for a file type it recognises. Crimson
  Desert's plugin is published the same way. Open: where plugins are listed and hosted, how they are trusted (they
  bring in-game code). Installing asks (user, 2026-12-14), as VS Code's recommended-extension notification does:
  "Install the plugin for <game>?" with Install / Not Now. Without its plugin a game's mod list can still be set up,
  and Stroma says plainly that the game can't run properly modded until the plugin is installed.
- **Stroma VFS is the general mechanism; plugins are mostly knowledge.** Laying mod files over a game folder is the
  same for every game, so it is the core's. A game's plugin adds what only that game needs: which store app and exe it
  is, where an archive's files go (the game root or `Data\`), load-order files (`plugins.txt`-style), merges, script
  extenders or launchers, and only where the game packs its data out of reach of plain files (Crimson Desert's
  archives) an in-game loader.

## How Stroma runs Crimson Desert

MO2 needed its virtual file system only to show the loader the mod files. Stroma knows which file wins for every
path, so it doesn't:

1. **Build** (on launch, skipped when nothing changed): the winning file for every path; merges (`.xml` / `.css`
   `.merge`, xml-patch), JSON byte patches (format 2) and table edits (format 3) combined into `Generated\`; a
   **serve list** (game path to the real file).
2. **Deploy:** the ASI loader, our loader (rewritten in Rust, reading the serve list; MO2CDLoader as the reference) and the user's ASI mods into
   `bin64`, recorded (Crimson Desert is an allowed exception to "the game folder is never written").
3. **Launch** from the tab strip's ▷. The loader serves files straight from the mod folders.
4. **After exit:** remove what was deployed, move what the game or ASIs wrote into `Game Output\`, read the loader's
   log for a STOP (the game was patched and a lookup changed) and say so.

**Built (2026-12-14, `session.rs`):** the generic part of 1-4. The index is compiled from the enabled mods (parts as
layers of their own, Game Output on top) and written to `Generated\Index.bin`; the plugin says per path whether it is
deployed (Crimson Desert: `bin64\`) or served by its loader; a path with neither stops the launch. The
deploy is recorded before anything is written (`Session.toml`), a game file in the way is set aside, and the folder's
file list is taken; after exit (the exe's process, and any process of the same exe that Steam started anew) deployed
files the game changed and every new file go to Game Output. The vanilla check gates each launch.

**Built (2026-12-15, `plugins/crimson-desert/loader/`, `make.rs`): the loader**, in Rust, for game 2.06 and later (the
class names MO2CDLoader searched for are gone; it starts from a text only the package reader uses, checks every
function's code, and hooks none when one differs). Replaced and new files are served; texts get the packs' form, and a
replaced texture's row leaves the texture tables. The loader reads the VFS's index itself, so there is no serve list.
After a game update run, with `STROMA_GAME_EXE` naming the exe: `cargo test -p stroma-crimson-desert -- --ignored`, and
`cargo test -p stroma-crimson-desert-loader -- --ignored` (each test by itself).

**Built (2026-12-15, `make.rs`, `packs.rs`, `merge.rs`, `partial.rs`): merges and patches.** The game's own files are read
out of its packs; `.merge` and `.patch` files, JSON byte patches and several mods' copies of one XML file are made into
one, and DMM's path rules find a file's place (the 2.04 `cd_` rename, short paths, a file at the mod's top,
`name__tag.xml`). Checked against our MO2 plugin's results on twelve real mods (57 files, the same).

**Built (2026-12-15, `exe/`, `tables/`): table edits** (DMM's format 3, #7), with no layout written down anywhere: the
machine code of the game's own record readers is played on a record, which tells what each byte is and the field's name
(the readers name it in their error messages). What the game settled (2.07):

- A table is its base part (`<table>.staticinfoheader`, `.staticinfobody`) with the DLC's (`<table>.dlc_01...`) laid over
  it by key. A changed record is changed in every part that has it, a new one goes into each. A record's number is its
  place in the base part; in the DLC's, numbers run on through both without a gap.
- A mod's whole copy of a table is compared with the game's and what differs is made field by field, a list being one field
  (`tables/copies.rs`, #107): as DMM does, but where two mods add different records under one key only the second's record is
  left out, not the whole mod.
- DMM's names are the game's without `_` and case, but for a few (`tables/record.rs`, `NAMES`).
- A shop numbers its rows and counts them; that is done again after a change (`tables/info.rs`, `numbered`).

The ignored test of `tables/` (run after a game update, as above) reads every record of every table: 209 of 212 are
known; `gameplaytrigger.dlc_01`, `aieventtableinfo` and `aimemoryinfo` aren't, and no mod changes those. The `unpack` and
`record` examples show a record of the game with its fields. What the other forms do
(`match` / `where`, `list_set`, `list_remove`, `list_merge`, `delete_record`, `requires_dlc`) was seen with mods made for it,
in DMM 5.6.5; DMM itself refuses byte patches with `insert` or counted from a record (`entry` with `rel_offset`).

## Milestones

|       | What                                                                                                                                                                                                                                                                                                          | Done when                                                               |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| M1    | Workspace and mod list in the core: workspace folders and warnings, games found through Steam, mods, separators, profiles, load order, enable / disable, drag to reorder, all saved                                                                                                                           | The mod list shows real mods and keeps changes                          |
| B     | Baseline: live-verified VS Code parity (values, behaviour, pointers, motion) with a repeatable parity tool, CI, UI state that survives restarts, a settings editor, user keybindings, error rules, an Output view, accessibility, a performance budget, distribution with VS Code-style updates while running | Every interface part has a live-checked parity record, and CI guards it |
| M2    | Installing: zip / 7z / rar, DMM layouts (`files/0012/...`, manifest), variant choice, version and Nexus id                                                                                                                                                                                                    | The 26 DMM mods from the MO2 setup install cleanly                      |
| M3    | Running Crimson Desert: build, serve list, loader, deploy / cleanup, launch; vanilla check                                                                                                                                                                                                                    | The game runs modded and its folder stays vanilla                       |
| M4    | Conflicts: which mod wins each file; merged files are not conflicts                                                                                                                                                                                                                                           | The Conflicts view answers "why is this file this mod's?"               |
| M5    | Nexus: sign-in, nxm links, downloads panel, update checks                                                                                                                                                                                                                                                     | Download and update from Nexus without a browser step                   |
| M6    | Saves per profile, game update check (changed files vs enabled mods), menus                                                                                                                                                                                                                                   | Daily use without MO2                                                   |
| M7    | Plugin interface opened to others: manifest, WebAssembly host, game definitions                                                                                                                                                                                                                               | A second game added as a plugin                                         |
| Later | Other games that need a virtual file system                                                                                                                                                                                                                                                                   | Its own design round                                                    |

M1 to M6 and the baseline are built. Of M7 there are games described by a file ([ADD-A-GAME.md](ADD-A-GAME.md)); plugins from outside
Stroma aren't started. What comes next is in the [issues](https://github.com/Yorivel/stroma/issues).

## Throughout

- Rust unit tests for every format (merges, patches, tables), on fixtures we write ourselves, never game files.
- Long tasks (install, build, hashing) run as background jobs with progress in the status bar and the log.
- Every user-visible change adds a line to the changelog; this file changes when a decision does.
