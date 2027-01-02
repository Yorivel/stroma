# Architecture

A map of the code: which parts there are, what each is for, and where to look for something. How a part works is said in the comment on top of
its file. [RULES.md](RULES.md) has the rules it is written by, [VFS.md](VFS.md) how mods reach a game, [ADD-A-GAME.md](ADD-A-GAME.md) how a
game is added, and [ROADMAP.md](ROADMAP.md) why it is built this way.

A change that adds, moves or removes a part changes this page with it. One line is enough. `src/lib/architecture.test.ts` fails when a part of
the core is missing here, or when a file named here is gone.

## Two halves

```
┌──────────────────────────────┐   invoke("command", args)   ┌──────────────────────────────┐
│ Interface (src/)             │ ──────────────────────────▶ │ Core (src-tauri/src/)        │
│ Svelte 5 + TypeScript        │ ◀────────────────────────── │ Rust                         │
│ shows state, sends requests  │   answers, events           │ disk, games, network         │
└──────────────────────────────┘                             └──────────────────────────────┘
```

- **The core owns everything outside the window:** files, games, Windows, the network. The interface never touches the disk.
- **The interface owns what shows.** It keeps a copy of what it shows, asks the core through commands and takes the new state from the answer.
  What happens by itself (a game ends, a download goes on, a settings file is edited) comes as an event.
- **JSON crosses between them.** A Rust struct for the interface derives `serde::Serialize` with `#[serde(rename_all = "camelCase")]` and has
  its type in `src/lib/types.ts`.
- **One answer to "who wins".** Which mod's file wins a path is worked out in one place, the index of the crate `stroma-vfs`. A launch, the
  Conflicts view and the Explorer view all use it, so what Stroma shows is what the game gets.

## What happens at a launch

The way through most of the core, from the click to the end of the game:

1. **Questions first.** `commands/launch.rs` asks what has to be asked before anything is changed: a game that was updated (`games/version.rs`),
   mods that don't fit its version (`games/fits.rs`), files that Steam didn't install (`games/vanilla.rs`), an anti-cheat that may ban
   (`anticheat.rs`).
2. **The index.** `session.rs` reads the profile's mods in their order and compiles which file wins each path. The game's plugin makes what
   several mods have to share, such as merged scripts and tables. Both go into the game's `Generated\` folder in the library.
3. **The way in.** `folder_dll.rs` puts Stroma's one small DLL into the game's folder, which loads the file system whatever starts the game.
   Skyrim has none: Stroma starts its program with the file system already in it.
4. **In the game.** `StromaVFS.dll` (`src-tauri/vfs-hook/`) answers from the index whenever the game asks for a file. What the game writes goes
   to `Game Output\`.
5. **Afterwards.** `running.rs` notices that the game has ended. It tells the interface what was written and whether something went wrong, notes
   which mods the new saves were made with, and takes the DLL out again unless the player wants mods outside Stroma.

## What lies where

```
%LOCALAPPDATA%\Programs\Stroma\    the program
%APPDATA%\Stroma\                  this PC's own (user_data/); debug builds use "Stroma Dev", tests STROMA_USER_DATA
  User\                              settings, shortcuts, themes, what was open, the known libraries, where each game is
  Logs\  Tools\  Updates\  VFS\      logs, fetched tools, a ready update, the file system's DLLs for running games
X:\StromaLibrary\                  a library, one per drive (libraries.rs)
  Library.stromalibrary              says that it is one, with its id
  <Game>\                            a game's setup (library/); it holds nothing about the PC, so it works on another one
    Game.toml                          which game it is, its open profile, its settings
    Mods\<Mod>\                        the mod's files, and Mod.toml with what Stroma knows of it
    Profiles\<Profile>\                Load order.toml; the profile's own saves, settings and Game Output, if it has them
    Downloads\  Game Output\           archives; what the game and tools wrote
    Generated\                         made for launches, and can be made again at any time
```

## The core: `src-tauri/src/`

**Start, window and Windows**

- `main.rs`, `lib.rs`: build the app from its parts. No logic of their own.
- `setup.rs`: before the window opens, whether WebView2 is there.
- `desktop.rs`: a desktop window instead of a web page: no browser shortcuts or menus, Windows' own dialogs.
- `maximize_button.rs`: Windows 11's window layouts at the Maximize button.
- `web_view.rs`: the page is loaded again when its process ends (work that can be cancelled is told to stop first), and Stroma starts again when the whole web view is gone.
- `at_work.rs`: what Windows is told of running work: the PC stays awake, the taskbar button shows progress, a shutdown waits for texts that aren't saved.
- `notice.rs`: the small notice on the screen for a game started outside Stroma.
- `shell.rs`: Nexus Mods' links and "Install with Stroma" in Windows.
- `update.rs`, `handoff.rs`: Stroma's own updates, and one window handing over to the next.
- `uninstall.rs`, `own_saves.rs`: what the uninstaller asks, and the saves that would be left behind.

**What every part uses**

- `error.rs`: the one error type. Every error names the file or thing it is about.
- `files.rs`: files written whole or not at all, readable TOML, and `FolderName` for names from outside.
- `question.rs`, `progress.rs`: a question asked in the window, and work shown in the status bar.
- `logging.rs`, `steps.rs`, `clock.rs`, `net.rs`, `recycle_bin.rs`: the log, how long steps take, times, downloads, Windows' Recycle Bin.
- `report.rs`: what Help > Report a Problem... packs, and what it takes out of the texts first (`Hidden`).
- `testing.rs`: helpers of the core's own tests.

**This PC, libraries and games**

- `user_data/`: this PC's settings, shortcuts, themes, and how Stroma was left.
- `libraries.rs`, `locations.rs`, `storage.rs`: the libraries, where every folder is, and the sizes on the Storage page.
- `games/`: the games Stroma manages. `steam.rs` finds them, `lock.rs` keeps two Stromas from changing one game.
  - Checks before a launch: `vanilla.rs`, `official.rs` (is the folder as Steam installed it), `version.rs`, `fits.rs`.
  - After a game update: `update.rs`, `packed_marks.rs` (which mods replace files it changed).
- `plugins.rs`: the list of the games Stroma supports, and the only place that knows it.
- `anticheat.rs`: games that may ban for mods, from the list in `src-tauri/data/`.
- `steam_options.rs`, `steam_start.rs`: a game's launch options in Steam, and a game Steam starts through Stroma.
- `tools.rs`: what Stroma fetches instead of shipping, such as 7-Zip.

**Mods and profiles**

- `library/`: a game's mods and profiles on disk.
  - A mod: `mod_info.rs` (its `Mod.toml`), `mod_files.rs`, `mod_texts.rs`, `mod_changes.rs`, `mod_additions.rs` (what the user changes in it).
  - Installing: `install.rs`, `layout.rs` (which files go where), `fomod.rs`, `check.rs` (does the game get anything from it), `downloads.rs`.
  - A profile: `load_order.rs`, `saved_order.rs`, `rules.rs` (which mod wins over which), `relations.rs`, `collections.rs`, `take_over.rs` (differences taken over from another profile), `undo.rs`.
  - Saves: `save_notes.rs`, `save_copies.rs`, `saves_back.rs`, `downloaded_saves.rs`.
  - Tools: `tools.rs` (the user's list), `made_with.rs` (is what a tool made still up to date).
  - Finding faults: `fault_search.rs`, `archive_check.rs`, `put_right.rs`, `found.rs`, `from_game.rs`.
- `conflicts.rs`, `rule_files.rs`: which files several mods have, and what a new rule would change.
- `virtual_folder.rs`: the Explorer view, the game's folder as the game sees it.
- `profile_folders.rs`: a profile's own saves and settings; `library/own_output.rs`: its own Game Output. `GameSetup` knows the profile it is worked on with, so `output_dir()` is always that profile's.
- `plugin_files.rs`, `plugin_saves.rs`, `loot/`: the game's own plugins (Skyrim's `.esp`), what saves remember of them, and LOOT's advice.
- `tool_order.rs`: an order that a tool wrote for the mods' archives.
- `reshade/`: ReShade as a mod for every game (#80). `site.rs` gets and checks it, `place.rs` says where it goes in a game, `presets.rs` keeps each
  profile's settings and presets, `shaders.rs` the effects, `ini.rs` its files.

**Launching**

- `session.rs`: gets a profile's mods ready.
- `folder_dll.rs`: puts Stroma's DLL into the game's folder and takes it out.
- `running.rs`: follows games and tools until they end.
- `mod_settings.rs`: lines that mods want in the game's settings.
- `clash_news.rs`, `game_log.rs`, `crash.rs`: what is told of a run: mods that contradict each other, its log, a crash.

**Backups and other managers**

- `backup.rs`, `backup/`: a game's setup as a `.zip`, whole or Lite (without what Nexus Mods still offers).
- `other_managers/`: setups of Mod Organizer 2 and Vortex, copied, moved or tried out.
- `mover.rs`: moves a folder to another drive without losing anything when it is cut short.

**Nexus Mods**

- `nexus/`: the account, its sign-in and requests (`client.rs` knows the limits), mod pages, files, downloads and collections.

**Commands**

- `commands/`: what the interface can call, a file for each area. A command is thin: it opens the game, calls the part that does the work, and turns an
  error into a message.

### What holds everywhere in the core

- **Errors:** functions return `crate::error::Result`. No `unwrap()` outside tests, `expect("why this cannot fail")` only where failing is a bug.
- **Names from outside** (the interface, an installer, a file edited by hand) become a `FolderName` before they are part of a path. It refuses slashes,
  `..`, device names and whatever else Windows refuses.
- **A file that can't be read is never lost.** Settings and records fall back to their defaults with a warning, and the file stays until it is
  written again. A load order that can't be read is an error.
- **Changes to one game take turns** (`alone` in `commands/mod_list.rs`); a launch, tools and closing wait for them.
- **`unsafe` is off** and allowed only in the parts that call Windows, each block with its `// SAFETY:`.

## Games: `src-tauri/game-api/`, `src-tauri/plugins/`

The core knows no game. What only one game needs is its plugin's, behind `GamePlugin` in the crate `stroma-game-api`: where files go, what is merged, who
wins, how it is started. The plugins are part of the program for now; one day Stroma is to fetch them.

- **Described by a file:** where mods are plain files for the game's folder, a TOML file is all it takes. `game-api/src/described.rs` explains it.
  `plugins/witcher.toml` is The Witcher, `plugins/skyrimse.toml` Skyrim with SKSE, plugins and LOOT's list.
- **A file and code:** `plugins/cyberpunk2077/` (REDmods), `plugins/witcher2/` (merged scripts, unpacked from the mods' packages and packed again), `plugins/witcher3/` (load order, merged scripts, menus and tables),
  `plugins/hogwarts/` (packed files in the list's order, script mods, `Engine.ini`).
- **Shared by plugins:** `plugins/red-scripts/` puts several mods' copies of one `.ws` script together, for the Witcher games. It knows only texts.
- **All code:** `plugins/crimson-desert/` (DMM's format, merged tables, and a loader inside the game for its packed files). Its README is written for
  copying.

## The file system: `src-tauri/vfs/` and its programs

- `vfs/` (crate `stroma-vfs`): the index of winners, how it is stored, and how a program is started with the file system in it.
- `vfs-hook/`: `StromaVFS.dll`, which answers the game's file calls. One file for each kind of call.
- `vfs-proxy/`: the folder DLL. It passes a system DLL's functions on to Windows' own and loads `StromaVFS.dll`.
- `vfs-load/`: `StromaLoad.exe`, for a 32-bit program that starts a 64-bit one, and the other way round.
- `reshade-banner/`: an add-on beside ReShade's DLL that hides what it shows at the game's start.
- `embed/`: builds these into `Stroma.exe` (`src-tauri/build.rs`).

## The interface: `src/`

- `routes/+page.svelte` is the window, and shows `lib/components/Workbench.svelte`: it puts the parts together and holds the open game, the tabs and
  the commands.
- `lib/workbench/`: the areas, one class each with its state and actions (downloads, storage, tools...), given what they share by
  `lib/workbench/context.ts`. New work goes into an area, not into `Workbench.svelte`.
- `lib/components/`: a component for each part of the window. It gets data through props and reports through callbacks.
- `lib/*.ts`: the shared pieces below, and logic without a window, each with its test beside it.

**Use these, and extend them when something is missing:**

- **An action:** `commands.ts`. It is defined once, and menus, the Command Palette and shortcuts take it from there (`keybindings.ts`).
- **A menu:** `contextmenu.svelte.ts` for a right click, `menubutton.ts` for a button.
- **A list:** `list.svelte.ts` (selection and keys), `tree.ts` (rows that fold), `place.ts` (where it was left), `keys.ts` (arrow keys in bars and strips).
- **Dragging:** `drag.svelte.ts` for rows, cards and files, `viewdrag.svelte.ts` for tabs and views, `sash.ts` for edges. All follow the press with
  `pointer.ts`.
- **Reading something:** `loaded.ts` with `components/LoadState.svelte`: being read, failed with a way to try again, or there.
- **Asking:** `questions.svelte.ts` for a question, `picks.svelte.ts` for a list to pick from.
- **Work that takes a while:** `workbench/operations.svelte.ts`, with cancel, pause and retry.
- **Telling something:** `notifications.svelte.ts`.
- **The keyboard's place:** `focus.ts`. Whatever opens over the window takes the focus and gives it back.
- **Find:** `finds.ts` says what Ctrl+F does in a part, `find.ts` matches, `pagefind.ts` marks text in a page.
- **Tooltips and scrollbars:** `hover.ts` instead of `title`, `scrollbar.ts` on everything that scrolls.
- **Text from outside:** `bbcode.ts` and `markdown.ts` make a tree to draw, never HTML.
- **Colours and sizes:** the variables in `src/app.css`, named after VS Code's. Never a literal colour.
- **The log:** `log.ts` instead of `console`.
- **Text files:** `lib/editor/`, Monaco, loaded when the first editor opens.

An answer from the core never replaces a newer one, and a failed one keeps what shows (`showView` in `Workbench.svelte`).

## The log

Both halves write one log: the console while developing, `stroma.log` in `Logs\`, and the Output view with this run's last 10,000 lines. The file starts
anew at 5 MB, and five old ones are kept. Debug builds log at `Debug`, released ones at `Info` (`logging.rs`, `lib/log.ts`).

## The window in `tauri.conf.json`

- `decorations: false`: Stroma draws its own title bar.
- `backgroundColor: #3c3c3c`: the window has the frame's colour, not white, until the interface is there.
- `additionalBrowserArgs`: Tauri's own, and `--disable-smooth-scrolling`: VS Code's lists jump a step for each turn of the wheel, they don't glide.
