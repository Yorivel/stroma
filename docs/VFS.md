# Stroma's virtual file system

How Stroma puts mods over a game without changing the game's own files. **It is built and runs every supported game** (`src-tauri/vfs/`,
`src-tauri/vfs-hook/`); still open is what "Open questions" and "Milestones" name. The first
discussion is in issue #14 (closed); the decision behind it is in ROADMAP.md ("The game folder is never written"). Decisions here are
never final: review them before each step.

**Name (user, 2026-12-14): Stroma VFS.** The hook DLL is `StromaVFS.dll` (with MinHook compiled in, no separate file),
loaded from Stroma's own folder, never copied beside the game; a standalone launcher, if one is made, `StromaVFS.exe`;
the crate stays `stroma-vfs`. Being loaded first, it can load ASI mods itself, so no `dinput8.dll`-style ASI loader is
needed under it. Written in Rust (user, 2026-12-14), reading the index through `stroma-vfs` itself; the hooks
never let a panic cross into the game, and guard against re-entering themselves.
Injected through the import table (user, 2026-12-14): the game is started paused and `StromaVFS.dll` is added as
the first import in memory, so it loads before every other DLL. Games with a folder DLL (below) load it through that instead.
Stroma uses it first (user, 2026-12-14): Stroma is the core and sets everything up; other managers (the MO2
Crimson Desert plugin) can adopt it afterwards as ordinary users of the finished component.
A mod file with the name of a folder (or the other way round) is not decided by the VFS (user, 2026-12-14): Stroma
names both sides and the user fixes it (usually a badly packed mod: an empty folder stored as a 0-byte file); the
launch waits until then. **Reproduce it with the user once a build runs games** (a test archive with such a file).

Written 2026-12-13 from a brainstorm with the user and a reading of USVFS (MO2's virtual file system, GPL-3, commit
`57f1ea5`, plus its issue tracker). USVFS was read for what it handles and how it is arranged; **no code was copied**,
and everything here is in our own words. The user chose to build our own: the long-term gains outweigh USVFS's head
start.

## The rule

- **Stroma puts no mod into a game's folder**: not during a session, not through links. The game's own files stay as they are.
- **The game's own writes don't reach it either** while it runs modded: they go to `Game Output\`.
- **Exception:** the folder DLL and its note (below), two files of Stroma's own, so that mods load however the game is started. They
  are recorded, and come out again after the run unless the player wants mods outside Stroma.
- **Left from before the VFS:** the session method (`session::deploy`) copies files in for a session and takes them out after. A launch
  uses it only for a game that has no folder DLL and isn't started by its exe. None of the supported games is one.

## How it works

1. **Before launch:** the core compiles one **read-only index** from the profile: every path the game can see and the
   file that wins it (decided by mod priority), plus every folder's merged listing, sorted as NTFS sorts, with 8.3
   short names resolved. Compiled again at every launch from Stroma; a start outside it takes the one written before
   ("Performance" says why).
2. **Launch:** a game with a folder DLL loads the hook DLL through it. Any other, and every tool, Stroma starts paused, with the hook
   DLL added to its imports, and resumes it. The hook DLL maps the index. Steam can
   launch through Stroma with its launch options (`"...\Stroma.exe" --launch %command%`; built as `steam_start.rs`, for games without a folder DLL); games that restart
   themselves through Steam get the `SteamAppId` environment variable, never a file in the game folder.
3. **In the game:** the DLL intercepts file calls at the lowest level (ntdll). Every path lookup goes, in order:
   1. **the session's deleted list:** on it → "not found";
   2. **`Game Output\`:** written or created this session → that copy;
   3. **the index:** a mod provides it → the mod's file;
   4. **the real game folder:** vanilla.
4. **Writes are copy-on-write:** the first real write to an existing file (a mod's or a vanilla one) copies it to
   `Game Output\` and writes the copy. On the first actual write, not on open: many games ask for write access they
   never use, and copying a 4 GB archive on open would be ruinous. New files go straight to `Game Output\`.
5. **Deletes and renames are virtual:** the path goes on the deleted list (in memory, shared by the session's programs,
   and noted in the session log); no file of the game's or a mod's changes. A file the game created this session lives in `Game Output\` (ours), so
   deleting it really deletes it, plus a deleted-list entry if a mod or vanilla file sits under it. Creating the path
   again takes it off the list.
6. **Child processes** (launchers, tools the game starts) inside the game's folder are started paused and injected the
   same way, from the same index; a program elsewhere (Steam, a browser) runs as it is. What a tool starts gets it too when
   it lies in the tool's folder or is a console program: that is where its helpers are.
7. **After exit:** no mod has to be undone. The session log says which mods' files were opened and what was deleted. What
   was written is in Game Output, to keep, move into a mod or delete; what was deleted is there again at the next start. A view
   of one session's changes was planned and dropped (#45, the user, 2026-12-31).
8. **A crash or power cut leaves nothing behind:** no file of the game's has to be repaired. A folder DLL that should
   have come out is taken out at Stroma's next start.

## Compared: links, USVFS, Stroma

```
                    LINKS                  USVFS                  STROMA
                    ─────                  ─────                  ──────
BEFORE LAUNCH       put links into the     build a tree of        compile ONE read-only index
                    game folder, move      mappings in shared     at every launch from Stroma
                    vanilla files aside    memory, every launch
GAME READS          real file (the link)   tree → mod's file      index → mod's file
GAME LISTS          real folder            real listing + mod     merged before, in batches
a folder                                   entries, one per call
GAME WRITES         changes the mod or     changes the mod or     copy to Game Output on the
an existing file    vanilla file           vanilla file IN PLACE  first write, write the copy
GAME CREATES        in the game folder     to Overwrite           to Game Output
a new file
GAME DELETES        really deleted         really deleted;        deleted list only; nothing
or renames                                 handle-based ones      on disk changes
                                           missed entirely
CHILD PROCESSES     (n/a)                  paused + injected      paused + injected
AFTER EXIT          remove links, put      nothing to undo        nothing to undo; the log says
                    vanilla back                                  what was used and deleted
CRASH               half-modded folder     nothing left           nothing left
```

|                              | Links                                                                    | USVFS                                                        | Stroma                                                             |
| ---------------------------- | ------------------------------------------------------------------------ | ------------------------------------------------------------ | ------------------------------------------------------------------ |
| Reading                      | files really in the game folder                                          | only the hooked game sees them                               | only the hooked game sees them                                     |
| Steam update / verify        | can replace links or write through them; vanilla backups go stale        | not affected                                                 | not affected                                                       |
| Vanilla files a mod replaces | moved aside, put back later                                              | untouched                                                    | untouched                                                          |
| Game writes / deletes        | real, into mods or vanilla                                               | real, into mods or vanilla                                   | into `Game Output\` / deleted list                                 |
| Own risks                    | same drive, symlinks need admin or Developer Mode, games rejecting links | Windows changing under its hooks, antivirus, debuggers, Wine | the same as USVFS, plus the copy-on-write and deleted-list surface |

### A mod replacing a vanilla file (`textures\sky.dds`)

- **Reading, the same in both:** the lookup finds the mod's file and opens it; the vanilla file stays on disk,
  untouched. Size and dates come from the mod's file; "where is this file?" answers the game-folder path; a listing
  shows `sky.dds` once. Several mods replacing it: USVFS lets the last one linked win (MO2 links in priority order);
  Stroma decides when compiling the index, and the conflicts view reads the same index, so it shows exactly what the
  game gets. A Steam update rewriting the vanilla file changes nothing: the mod still wins next launch.
- **The game writes to it:** USVFS writes the mod's file in place (the mod is changed for good). Stroma copies it to
  `Game Output\` and writes the copy; mod and vanilla stay untouched.
- **The game deletes it:** USVFS deletes the mod's file and drops its mapping, so the path falls through to the real
  folder and **the vanilla `sky.dds` reappears**: the delete undid the mod and damaged it. Stroma puts the path on the
  deleted list: the game sees no `sky.dds`, both files stay, and the next start has it again.

```
                    USVFS                                  STROMA
game: "delete       mod's file → DELETE it from disk       mod's file → delete nothing; put the
sky.dds"            → drop the mapping                     path on the deleted list; "deleted OK"
game: "exists?"     not mapped → falls through to the      on the deleted list → "not found"
                    game folder → VANILLA sky.dds
game lists folder   shows vanilla sky.dds                  leaves sky.dds out
after the session   mod missing a file; nothing says so    both untouched; the log names it
```

## Performance

**Folder listings, measured** (#137; 25,000 files of 50 mods in 200 folders, a release build on efficiency cores, the files in Windows' cache). A
listing's sizes and times are read from the mods' folders, a folder at a time (`details.rs`); before, Windows was asked for each file.

| All folders listed                  | Mods in the game's folder | VFS before | VFS now |
| ----------------------------------- | ------------------------- | ---------- | ------- |
| 50 files of a mod in one folder     | 0.024 s                   | 0.96 s     | 0.13 s  |
| 2 or 3 files of a mod in one folder | 0.024 s                   | 0.96 s     | 0.72 s  |

**A program's start, measured** (#137; same build, 25,000 files): 69 ms through the VFS, 13 ms without. Reading and checking the index takes
under 3 ms. About 50 ms are MinHook's: before it switches the hooks on it stops the program's other threads, and finds them by going through all threads
on the PC (6,767 here). Left as it is: it is once per program, and asking only for the program's own threads would mean a MinHook of our own.

To measure again: `cargo test --release -p stroma-vfs-hook --test inject -- --ignored --nocapture how_fast` in `src-tauri`.

### Expected, not measured

Size doesn't matter, counts do: neither system copies file contents to make them visible, so a 500 GB list costs what
a 5 GB one does with the same number of files and folders (a 500 GB Skyrim list is a few hundred thousand files).

| Step                     | USVFS (with MO2)                         | Stroma                                               | Likely winner                |
| ------------------------ | ---------------------------------------- | ---------------------------------------------------- | ---------------------------- |
| Mapping the mods         | walks every mod folder, every launch     | the same: what was changed by hand has to be noticed | even                         |
| Opening a file           | tree lookup, microseconds                | binary search, microseconds                          | even                         |
| Reading data             | straight from the real file              | straight from the real file                          | even: zero overhead in both  |
| Listing folders          | real listing + merge, one entry per call | names merged before, batched                         | **Stroma, clearly**          |
| Writing an existing file | in place, free                           | copy on the first write                              | USVFS (rare: configs, saves) |
| Deleted list             | (none)                                   | a set lookup per open                                | negligible                   |

The folder listing is the known one: USVFS's own issue #95 measured batching on Skyrim (start-up file scan 21.4 s →
2.8 s, time to main menu down about a third).

**Why a launch doesn't take the saved index** (#150): a file added, changed or deleted by hand in a mod has to reach the game,
and a folder's own time doesn't show a change deeper down. So every mod's folders are read at each launch, and once they are,
making the index of them takes a third of a second for 196,000 files. A start outside Stroma does take the index written
before, as nothing of Stroma runs then.

## What reading USVFS taught

**How it works.** The manager links each mod folder over the game folder before launch; one folder (Overwrite) is
the target for new files. The mappings are a mutable tree in shared memory: when it fills, a new block is allocated
and copied, the old one marked outdated, and other processes hunt for the newest by name. Hooks at two levels: ntdll
(create/open, attribute queries, directory listings, the path-of-handle queries, close, terminate) and
kernelbase/kernel32 (attributes, directories, delete, current directory, move, copy, ini files, full path names,
find-first, DLL loading, module file names, process creation, exit). Relative opens through a handle-to-path tracker.
Listings: the real listing first (skipping names a mod provides), then each mapped mod folder's entries, with a skip
list. Children: created paused, a small machine-code stub injected (by redirecting the main thread's start, or a
remote thread), resumed; an executable blacklist. Extras: skip suffixes and directories, force-loading a DLL into
named processes, a dump, a shared-memory log. Tests: hook library, injector, fixture trees before and after.

**What it doesn't do.** No copy-on-write (its header lists it under "maybe"): an existing file opened for writing is
written in place, a mod's or a vanilla one. Deletes are real. No virtual delete or hide (their #92 asks for one). Not
hooked: renames and deletes through a handle (`NtSetInformationFile` rename and disposition, delete-on-close),
`NtDeleteFile`, open by file id, hard-link creation, `ReplaceFile`, change notifications. So it can't keep the game
folder untouched, even with the manager writing nothing.

**Its issues.**

- #73: relying on which Win32 call uses which broke with Windows 11 24H2. Hook at the bottom and cover every call that
  takes or returns a path.
- #95: one listing entry per call is the main slowness; batching cut Skyrim's start-up scan by 87 %.
- #105: the tree is keyed on long names, so 8.3 short paths (`PROGRA~2`) miss it.
- #106: clean-up at process exit crashes or deadlocks exiting processes; Windows reclaims everything anyway.
- #102: the `NtQueryObject` hook breaks `GetFinalPathNameByHandle` under Wine.
- #89: hooks break call stacks for debuggers and profilers.
- #100: a handle leaked per exited thread.

## Where Stroma does better, and what it costs

**Better:**

1. Copy-on-write and virtual deletes/renames: mods and the game folder never change.
2. Every file call hooked in ntdll, including renames and deletes through a handle, which USVFS misses. Only starting programs and
   asking for a file's or module's name are hooked in kernelbase as well.
3. The compiled, read-only index: no reallocation dance; listings merged before and batched; reused by starts outside Stroma.
4. Short names resolved; no clean-up at exit.
5. The access log.

**Harder (where it could end up worse if done carelessly):**

- **Copy on the first real write**, including memory-mapped writes: subtle.
- **Hidden deletes must look real everywhere:** listings, attributes, opens, renames, folder-is-empty checks. One place
  that forgets makes a file reappear.
- **More hooks, more risk:** each extra call intercepted is a new way to crash a game.
- **The index can't change mid-session:** a mod installed while the game runs applies next launch.
- **Real-world surprises** (launchers, anti-tamper, odd engines, Wine/Proton): USVFS has met most of them; we meet them
  one by one.
- **USVFS's years of real use are its lead:** ours runs whole mod lists in several games by now, but has met far fewer setups.

## Root files and DLL loaders (no Root Builder)

MO2 maps mods onto the game's `Data` folder only, so files for the game's root (script extenders, ASI loaders,
`dxgi.dll`/ReShade, `.ini` beside the exe) need a third-party plugin, Root Builder, which mostly copies or links them
into the game folder. Stroma maps mods onto the whole game folder, so a root file is an ordinary entry in the index.

The hard case is a DLL the game imports directly (`dinput8.dll`, `winmm.dll`, `version.dll`, `dxgi.dll` proxies that
ASI loaders and ReShade use): Windows loads those while the process starts, before code injected by a remote thread
runs, so the hooks miss them. That is why Root Builder copies DLLs even in its link mode. Stroma's answer is to load
first: start the game suspended and add our DLL as the first entry of its import table in memory (the method Microsoft
Detours ships as `DetourCreateProcessWithDlls`), so the hooks are in place before any other DLL runs. That alone doesn't
replace an imported DLL: Windows maps all of an exe's imports before it runs any of their code. The next point does.
Not covered either way: Windows' KnownDLLs (system DLLs no mod replaces) and anything loaded before the game's own
imports.

- **A mod's copy of a DLL the game imports** (#51), on both ways in (the import table and the folder DLL, next section):
  Windows has the system's copy by then. So `StromaVFS.dll` (`asi.rs`, `Proxies`) loads a mod's copy of an
  imported DLL itself, before the ASI mods, and puts its functions into the import tables of the game's own images
  (the exe and the DLLs in the game's folder) in place of the system's. Loading alone isn't enough: ReShade as
  `dxgi.dll` waits for the first call of one of its functions. No code is changed. What stays the system's: a function
  the mod's DLL doesn't have, one already looked up with `GetProcAddress`, and the imports of Windows' own DLLs.
  A DLL that is really in the game's folder is loaded already, whether the exe asks for it or another DLL does (The Witcher 3's `dxgi.dll`), so a mod's in its place isn't used and the log says so, unless the two
  are the same build. The start asks about it once before (`games/taken_places.rs`, #160).
- **The game's own copy of a system DLL stays unused, as without Stroma** (#168): The Witcher 3's folder has old copies of
  `Wldap32.dll` and `normaliz.dll`, but Windows takes these two from System32 whatever lies beside the exe (its known DLLs). `Proxies`
  loaded the old ones, as it only asked whether a file of that name is there. Now a DLL that isn't loaded yet has to come from Stroma
  (`from_stroma`: a mod's, or one in Game Output).
- **A start that is put off** (2026-12-28): UE4SS (`dwmapi.dll`) queues its start for the main thread (`QueueUserAPC`), which Windows
  runs as the last thing before the exe's code. A mod's copy is loaded a moment later, so `deliver_queued` runs what is queued
  after them. Before that UE4SS was loaded and never did anything. Proven in Hogwarts Legacy, with UE4SS only as a mod.
- **A DLL that waits for the C runtime's start** (2026-12-29): the preloader of Skyrim's Engine Fixes (`d3dx9_42.dll`) puts its own
  function in the place of the exe's `_initterm_e`. The other start-up functions are called within that one, so loading at them
  was too late and Engine Fixes ended the game with a message. `_initterm_e` counts as a first call too now, and goes on with what
  its slot holds once the DLLs are in. SKSE's own hook on it stays in the chain.
- **The Steam overlay first** (`launch::OVERLAY_VAR`, `asi.rs`'s `load_overlay`): in a game Steam starts, its overlay is
  in before these DLLs; in one Stroma starts, the game's own `steam_api64.dll` brought it long after them. Cyberpunk 2077
  with ReShade then crashed in Direct3D 12 at every start (2026-12-21, 14 of 14; from Steam 0 of 3), so Stroma names the
  overlay's DLL and it is loaded first. Not for a game whose overlay the user has off in Steam (#106,
  `steam_options::Steam::overlay_on`: the game's own setting, else the one for all games).
- **Proven with ReShade 6.8** in a Direct3D 12 test program started through the folder DLL (2026-12-17): its log reads as
  with the DLL really in the folder, up to its effect runtime. Its settings and log go to Game Output.
- **Proven with Cyberpunk 2077's loaders** (2026-12-17), in a test program started through its import table: RED4ext's
  `winmm.dll` loads `RED4ext.dll`, and Cyber Engine Tweaks' `version.dll` finds and loads the plugins in `bin\x64\plugins`.
- **Crimson Desert was the first game it ran in** ("Crimson Desert first" below).

## The folder DLL (#44, built 2026-12-15)

A game started outside Stroma (Steam, a shortcut, Steam starting the exe again) never goes through the import-table
launch, so it would run without its mods. The user's decision (#44): Stroma puts one small DLL of its own into the
game's folder, which the game loads itself, and the mods reach the game however it is started.

**Every launch of a game that has one goes through it** (2026-12-22): the launch puts it in with a note naming this run's index, starts the exe as it is (`launch::start`, no import change: Steam's DRM wrapper refused a changed exe, when the import-table launch still left it changed, The Witcher's "Application load error 3:0000065432"), and when the run ends `follow` takes it out again unless the player wants mods outside Stroma (also at Stroma's next start, after a crash). A game without one keeps the import-table launch, as do tools. It is built for 64-bit and 32-bit games (`<name>.x86.exports`, the 32-bit Windows DLL's exports; x86 stubs `jmp [REAL + 4i]`), picked by the exe's header; names: pdh, hid, dbghelp, wtsapi32 (Hogwarts Legacy's, whose exe imports none of the others at its start; The Witcher's `System\dbghelp.dll`).

- **The DLL:** `StromaFolder.dll` (crate `stroma-vfs-proxy`), copied as a system DLL the game imports, named by its
  plugin (`GamePlugin::folder_dll`: Crimson Desert's `bin64\pdh.dll`; a game file's `folder-dll`, Cyberpunk 2077's
  `bin\x64\hid.dll`). It is built once per name (`stroma_game_api::FOLDER_DLLS`; the exports
  are in `vfs-proxy\exports\`): not one Windows always loads from System32 (`KnownDLLs`), and none a mod loader takes
  (winmm, version, dxgi, winhttp, xinput), nor one behind an API set that other DLLs use. Until 2026-12-28 Cyberpunk 2077
  had `powrprof.dll`: `dxgi.dll` asks for `api-ms-win-power-setting-l1-1-0.dll`, which Windows takes from System32's
  `powrprof.dll` straight away. Its loader works on several DLLs at once, so when that came first the name was taken, the
  one in the folder was passed over, and the game ran without mods (four of five hidden starts). Each function jumps on to System32's DLL of that name; as it loads, it reads the note beside it and loads `StromaVFS.dll` with the note's paths set as the
  VFS's variables. It does nothing when the note says `vanilla` (Play Vanilla), when `StromaVFS.dll` is loaded
  already, or without a note.
- **The note:** `<dll>.stroma-vfs.toml` beside it (`bin64\pdh.stroma-vfs.toml`; `StromaVFS.toml` until 0.66.0, read and replaced still; `stroma_vfs::folder::Note`): the game's folder, the default profile's
  index (`Generated\Index.bin`), Game Output, the log (`Generated\Session.log`), `StromaVFS.dll`'s path and the
  exe that loads ASI mods. Readable and commented, as every file Stroma writes.
- **What Stroma does (`folder_dll.rs`):** Stroma.exe carries both DLLs (its `build.rs` builds them). A launch writes
  `StromaVFS.dll` to `%APPDATA%\Stroma\VFS\<hash>\` (a running game keeps its own locked;
  earlier versions' are cleared at a start of Stroma, except those a game's note names: `clear_old`), the folder DLL and the
  note into the game's folder (recorded first in `Generated\Folder DLL.toml`), and has Steam start the game
  (`running.rs`: started directly, Crimson Desert quits and has Steam start it again, without any variables Stroma
  gave it). So the note says what that start plays: the launched profile's index (`Generated\Launch Index.bin`),
  or no mods; it goes back to the default profile when the game has ended. Every change to the game's mods
  or profiles compiles the default profile's index again, so a start from Steam runs what Stroma shows; a mod list
  that can't compile removes it (a run without mods, never a stale list).
- **ASI mods without an ASI loader:** `StromaVFS.dll` swaps the C runtime's start-up functions in the ASI exe's
  import table (`IsProcessorFeaturePresent`, `InitializeSListHead`, `GetStartupInfoW`, `GetSystemTimeAsFileTime`, `_initterm_e`);
  the first one called puts them back and loads every `.asi` in its folder (the mods' ones included, through the
  VFS) before the game's own code runs. The exe's code is never changed: hooking Crimson Desert's entry point made
  it quit at once (exit code 1, its protection; first live launch, 2026-12-15), and `tests/inject.rs` checks the
  entry point's bytes.
- **The notice:** a start outside Stroma has the DLL start `Stroma.exe --game-notice <pid>` (the note's `notice`;
  `notice.rs`), which says in the bottom right corner that the game plays its mods, never over a window of the game's. A launch from Stroma has none: its window is
  locked by a card that says so.
- **Taken out again** when the game leaves Stroma, when its library moves (the note is written again) and when
  Stroma is uninstalled; a file there Stroma didn't write is never replaced or removed. The vanilla check leaves
  Stroma's two files out; any other DLL in their place is an extra file its Clean Up moves away.
- **The session log's first line** (`access::began`) is written once the file calls are hooked, before the program's own
  code runs, so a program that runs on without one has no mods in it. `running.rs` counts only a log written since the
  run began, waits ten seconds of the running program, and says so in the card and at the end. When the DLL gives up (no
  list, a damaged one, an updated game, a hook that can't go in) it writes why (`loader-failed`).
- **All the hooks it needs, or none** (#172, `vfs-hook/src/hooks.rs`): opening, listing, reading, writing and closing. Where a
  security program or an unknown build of Windows keeps one out, the others are taken out again and the game runs without mods, as
  half of them could let it write over its own files. A function only newer versions of Windows have may be missing, but not
  refused. Without the hooks for starting programs and asking for a path the mods' files still come in; the log says what doesn't
  work then. The detours go through until all are in (`STATE` is set last). The test makes a function that can't be hooked:
  `vfs-probe`'s `guard:`.
- **While the game mounts its mods** the session log says how far that is (`access::step`, the plugin's loader's `part`
  and `mounted`), each line written through a handle of its own, as Windows tells of a write only when the file is closed.
  `access::Mounting` reads them for both that show it: the window's card (`running.rs`, `GameRunning.svelte`) and the
  notice's pill. They watch the log until all is in, so nothing is read while the game is played.
- **Files inside archives** (`stroma_game_api::packed`, `[packed]` in a game's file; Cyberpunk 2077's `.archive`): the
  game's own order decides (the first archive wins: `modlist.txt`, then by name), not the mod list's, as authors name
  their archives for it. `Load order.toml`'s `wins-over` keeps the user's exceptions; only with one that changes a winner
  does a launch make a `modlist.txt` (every archive in it: what the game does with one left out isn't known).
  A tool may write one too (#56; the Archive Conflict Checker at every start): it is taken out as the tool ends
  (`tool_order.rs`), and only if it changes who wins is the user asked. Use This Order makes it `wins-over` picks, so
  one place says who wins; picks go between whole mods, so files whose winner they can't give are counted and said.
- **Files found by name alone** (`by-name` in a game's `[mods]`; The Witcher's `Data`, #97): two mods' files of one name in
  different folders are one file to the game, and which it takes isn't documented. `Index::one_of_each_name` leaves only
  the last mod's in the list and the listings, so the mod list decides. A mod's own doubles stay, and so do the game's own
  files, except where a copy left out had replaced one: the winner's stands in there. Tested with starts from and outside Stroma.
- **After a game update** (`folder::Known`, `Generated\Game Version.toml`: the exe's version, Steam's build and the
  files every update writes anew, as they were when the mods were last played) a start outside Stroma is held: the DLL
  starts `Stroma.exe --game-updated <pid>` and waits. The notice's pill asks (`notice::ask`), makes the default profile's
  mods ready again with a progress bar, and its exit code (`folder::Answer`) says how the game goes on: with its mods,
  without them, or not at all. Only the game's own exe asks; a Stroma that can't ask lets it go on. A launch from Stroma
  asks in its card first (`games/version.rs`). Only the answer moves the record on, never Stroma's own work meanwhile.
- **Play Vanilla** starts the game with `STROMA_VFS_OFF=1`, and takes the folder DLL and its note out for the run
  (`folder_dll::take_out_all`, keeping the record; another Stroma's too); they go back in when the game has closed. Before
  that the folder is checked against Steam's record (`check_plain` in `commands/launch.rs`): files that could be a mod's
  are asked about, each once.
- **The player's switch** (#75, 2026-12-20): `Game.toml`'s `mods-outside-stroma` (`ManagedGame::outside`). A game added
  has it on without a question once its files were checked (#125; one that is still not set, at Stroma's next start), unless
  its anti-cheat may ban for mods: then it is off, and a notification says so; on, the folder DLL goes in right away, no launch
  from Stroma needed first; off, it comes out and a launch from Stroma takes it out again after the run
  (`folder_dll::follow`). Not set, a game set up already counts as on. Home's badge, the status bar's item and the
  toggle in each of the game's menus (and the command palette's Toggle Mods Outside Stroma) show and switch it.
- **The plugin's loader** (`FolderDll::loader`, built 2026-12-15): a DLL the ASI exe loads before the ASI mods
  (`launch::LOADER_VAR`, the note's `loader`), for what the game doesn't read as files. Crimson Desert's serves the
  packed data from the same index; what it does, or can't do, is in the session log (`access::loader`), and Stroma says
  what it couldn't do once the game has ended. How it finds and hooks the game's lookups: the top of
  `plugins/crimson-desert/loader/src/lib.rs` and `locate.rs`.
- **Made files** (`GamePlugin::make`, `session::prepare`): what the plugin makes from the mods' files lies in
  `Generated\Files\` (a launch's in `Generated\Launch Files\`), a layer over every mod. Made from a file of the game's
  (a texture table without some rows), it fits only that version: `Index.made-from` keeps each one's size and time, and
  after a game update `StromaVFS.dll` serves nothing until Stroma has made them again (its next launch does).
  The default profile's are made on a thread of their own after each change (`ManagedGame::keep_index_current`).
- **Prebuilt packs** (`plugins/crimson-desert/src/prebuilt.rs`): a mod's `0036\0.pamt` and `0.paz` are taken apart at the
  install, so its files are served like any other's. A pack that can't be read, or a changed copy of one of the game's
  own `.paz` files, stays out of the index (`Layer::skip`), as does a mod's `meta\0.papgt`: laid over the game's list of
  packs, an old one hides the game's files. A table edit that can't be made is left out and said at the launch.

## Mapped folders: a profile's own saves and settings (#74, 2026-12-20)

A profile can have its own saves and settings, which live outside the game's folder (Cyberpunk 2077's
`Saved Games\CD Projekt Red\Cyberpunk 2077`, Crimson Desert's `%LOCALAPPDATA%\Pearl Abyss\CD\save`). The user's
decision: redirect, never swap, so Steam Cloud only ever syncs the shared ones.

- **Where they are:** a game file's `[profile-folders]` (a plugin's `profile_folders`): paths from one of the user's
  known folders (`%SAVEDGAMES%`, `%LOCALAPPDATA%`...; `PROFILE_ROOTS`), `*` for each folder there (Crimson Desert's
  account folders). A path whose last part has an ending is a file.
- **The switch (`src-tauri/src/profile_folders.rs`):** a profile has its own when its folder holds `Saves\` or
  `Settings\`: one copy of each real folder or file, by its name. On: empty, a copy of the shared ones, or the ones kept
  when it was last turned off (`Saves (off)\`). Off: kept aside, copied over the shared ones, or to the Recycle Bin.
  Copy Saves To copies a profile's saves (its own, or the shared ones) into another's (or the shared ones). The Saves &
  Settings view lists them file by file (`items`); its actions take only a file it listed (`listed`), so a path from
  the interface never reaches anything else. Backups and profile copies carry
  them, as they are in the profile's folder.
- **The map:** `STROMA_VFS_FOLDERS` (`stroma_vfs::launch::folders_value` / `folders`): pairs of full paths, `from>to`
  (a file's `from*>to`), `|` between them (none can be in a path). Programs started through the VFS inherit it.
  `session::prepare` writes the profile's beside the index it compiles (`Folders.txt`, `Launch Folders.txt`); a start
  of the exe or a tool from Stroma passes the launch's, and the folder DLL's note names the file of the index it plays
  (`folders`), so a start outside Stroma gets the default profile's.
- **A mapped file** takes its siblings whose names go on from its name along (`UserSettings.json.tmp`): a settings file
  written to a temp file and renamed stays on the profile's drive, as a rename can't cross drives.
- **ReShade's settings (#80, `src-tauri/src/reshade/presets.rs`)** use the same map for files in the game's folder: `ReShade.ini`,
  `ReShadePreset.ini` and the folder `reshade-presets` beside its DLL are opened in the profile's `ReShade\`.
- **In the hook (`vfs-hook/src/maps.rs`):** a path in a mapped folder or under it, opened by its full path or relative
  to a handle of a folder above, is opened in the other folder instead, whole: no merging, no copy on write, no deleted
  list; what the program writes, deletes or renames happens there for real. One opened relative to a handle of the
  mapped folder needs nothing (the handle is the other folder's). A rename to a full path in a mapped folder has its
  target written again. The real folder is never touched (`tests/inject.rs`,
  `a_mapped_folder_is_replaced_by_its_own_and_never_touched`).
- **Into the game's folder** (2027-01-02, #169): a folder can also be mapped to a path in the game's own folder. An open there
  goes through the mods as if it had been asked for in the game's folder, listing and all. The Witcher 2 looks for its user
  packages in the player's documents, and finds those of the mods (`UserContent\<name>`) there; each is mapped by itself, so
  the player's own beside them stay. A plugin asks for it with `Making::folders`. The folder above doesn't list them.
- **Not forced onto the disk:** a mapped file that lies beside the launch's index (Skyrim's `Launch Plugins.txt`) is made
  anew for each start, so a `NtFlushBuffersFile` on it is answered at once. Skyrim writes its list again and again on the
  way to its menu and flushes it each time, which cost a library on a hard disk 5 s a start. A profile's own settings
  and saves lie in the profile and are flushed as ever.

## Crimson Desert first (decided 2026-12-13)

The user's idea: Crimson Desert is the VFS's first real game, before Witcher 3. **Done:** it starts through its folder DLL, and nothing is
copied into `bin64` any more. The reasons, as they were written then:

- **Hooks at this level already run there:** played through MO2, the ASIs' logs land in MO2's `overwritein64`, so
  USVFS catches the game's file writes in-process without trouble (the logouts came from probe tools' memory scans
  and hardware watches, not file hooks).
- **A small scope that holds the hardest part:** the game's mods are packed data served by our loader's hooks on the
  game's own pack lookups, not by file calls. What is left for the VFS is `bin64`: the ASI loader (a proxy DLL), the
  `.asi` files, their `.ini` files and what they write. That is exactly the early-loading case above.
- **A safe fallback:** the `bin64` session method stayed until the VFS was proven there. The VFS has replaced it since.
- **Something to compare with:** DMM's mount log, MO2CDLoader's log and the session method's results; and it is the
  game the user plays daily.
- **Two managers, one VFS:** the VFS is a component of its own (a launcher plus the hook DLL, reading a compiled index). Stroma uses it for
  every game; the MO2CrimsonDesert plugin could start the game through it too (not as an MO2 executable, so USVFS isn't involved),
  compiling the index from MO2's active mods.

## Browsing the virtual folder

MO2 shows the merged folder two ways: its Data tab (a tree of the virtual `Data` folder, each file's winning mod) and
"Explore Virtual Folder", which starts a bundled Explorer++ inside USVFS. Windows Explorer itself can't be hooked.

- **Built in (0.39.0, #78):** the compiled index already holds the whole merged tree and every file's winner and
  losers, so the Explorer view shows it as VS Code's Explorer shows a folder (`virtual_folder.rs`): files with their
  winning mod and the mods they beat, vanilla files dimmed, Reveal in File Explorer opening the real file (in the
  mod's folder or the game's). No new system, only a view on the index.
- **Real Explorer, later (research):** Windows' Projected File System (ProjFS, the optional "Windows Projected File
  System" feature, used by VFS for Git) can show the merged tree as a folder of our own (in the library, never the
  game folder) that Explorer and any other program browse; files come from the index on demand. Turning the feature
  on needs admin once. Read-only for a start.
- **Not taken:** bundling a third-party file browser run inside the VFS, as MO2 does.

## Open questions

- Renaming a folder that a mod or the game has: refused until now (milestone 5).
- Unwind information for the hooks, so debuggers and profilers keep working (USVFS #89).
- Answering "what path is this handle" without breaking under Wine (USVFS #102).
- Whether Windows bind links count as touching the game folder (no file written, but system-wide and admin): research
  only for now.
- Whether the MO2CrimsonDesert plugin adopts the VFS.
- ProjFS for browsing in Explorer: worth it, and read-only or not.
- A library on a drive that isn't NTFS (exFAT, FAT32): not tried (#174).

**Settled since:** the hook DLL gets in through the import table or the folder DLL, and by a queued call into programs of .NET Framework
(milestone 6); the hooks are MinHook's; early loading works in Crimson Desert; Stroma was the first manager to use the VFS;
a library can be on any drive, the game's or another (#36).

## Milestones (from #14, adjusted)

1. The index compiler in the core, with tests (pure logic, no game). **Done 2026-12-14** (`src-tauri/vfs/`, crate
   `stroma-vfs`): mods as layers (a folder and the game folder it goes to, `bin64` for Crimson Desert's ASIs); only
   what mods provide and the folders they add to are in it (the rest falls through to the real folder); names
   compared and sorted as NTFS does (one-unit upcase, so `ß` stays); a stored form the DLL searches in place. **Not
   saved for reuse (measured 2026-12-15):** knowing whether the mods changed takes the same walk as compiling, and
   a real Crimson Desert mod set (3,431 files in 1,121 folders) walks in 1.8 s cold, 0.03 s warm. File /
   folder clashes are found (2026-12-14: `Index::clashes`, each side named; the launch waits until the mod list is
   fixed).
2. Inject + hook opening files and reading attributes; a test program that opens files through every Win32 path,
   run in CI without a game. **Done 2026-12-14**: `stroma_vfs::launch` starts the game paused, puts `StromaVFS.dll`
   first in a copy of its import table (placed within 4 GB after the image; bound imports cleared), the DLL's folder
   first in its `PATH`, and the index and game folder in `STROMA_VFS_INDEX` / `STROMA_VFS_GAME`; nothing on disk
   changes. As it starts, the DLL gives the exe's header its own import entries back (`inject::put_back`, 2026-12-28):
   Windows is done with them, and Steam's DRM wrapper then finds the exe as it is (Skyrim 1.5.97, a real run). The DLL (crate `stroma-vfs-hook`, MinHook compiled in) hooks ntdll's `NtCreateFile`, `NtOpenFile`,
   `NtQueryAttributesFile` and `NtQueryFullAttributesFile` (and `NtQueryInformationByName` since 2026-12-28: how
   Python's `os.path.exists` asks on Windows 11 24H2) and hands the original the winning mod file's name when the index
   has one. `tests/inject.rs` runs `vfs-probe` (CreateFileW, std::fs, GetFileAttributesW,
   GetFileAttributesExW) plainly and through the VFS. (Stroma's launch still used the session method then.)
3. Directory listings from the index, batched. **Done 2026-12-14**: an open of a folder a mod adds to is remembered by
   its handle (forgotten at `NtClose`); `NtQueryDirectoryFile(Ex)` on it is answered from the merged listing (`.` and
   `..` first, then NTFS's order), as many entries per call as fit, each with its real file's times, sizes and
   attributes (read once per listing). Patterns match through ntdll's own `RtlIsNameInExpression` (`*`, `?` and DOS's
   `<`, `>`, `"`). Answered: the classes Win32 uses (Directory, FullDirectory, BothDirectory, Names, IdBothDirectory,
   IdFullDirectory); any other, and calls with an APC routine, get the real folder's listing. A folder only mods have
   opens at the first mod's folder (stored index v2: folders carry a source). Short names and file ids are 0, as on an NTFS drive
   with 8.3 names off. **8.3 short names, 2026-12-15** (`vfs-hook`'s `short.rs`, USVFS #105): so a program only meets
   the short names of what is on the disk (the game's folder's own path, its real folders); a path into the game's
   folder with a short part is written long (`GetLongPathNameW`, the longest leading part the disk has) before the
   index is asked, while every hook on that thread stands aside, and a launch given the game's folder short matches
   too. Tested by `short_names_reach_the_mods_files`. Tested by `vfs-probe` (`FindFirstFileW`, `std::fs::read_dir`).
4. The access log. **Done 2026-12-14** (`stroma_vfs::access`): the DLL appends `<layer>\t<path>` to
   `STROMA_VFS_LOG` the first time each mod's file is opened, written to disk at once so a crash keeps it; the app
   reads it back for the Game Log. Opens of the game's own files aren't logged
   (the review asks which mods were used, not what the game read).
5. Copy-on-write and the deleted list. **First part done 2026-12-14** (`vfs-hook`'s
   `output.rs`): what the game makes goes to `Game Output\` (`STROMA_VFS_OUTPUT`): a new file or folder, and a file
   replaced whole (`CREATE_ALWAYS`, `TRUNCATE_EXISTING`, supersede: its content is thrown away, so nothing is copied).
   What this session made comes before the index in every lookup and is merged into listings; a create in a folder
   that doesn't exist still fails as it would. A file that exists, opened for writing (`cow.rs`), is opened read-only
   and copied to `Game Output\` on its first real write (a write, a size, time or attribute change, a writable
   mapping); every call on the handle then goes to the copy, at the same position and bound to the same completion
   port. Opened for writing and never written: nothing is copied. There is one copy for all handles opened for writing, in
   every thread and process of the session (2026-12-29, #136: until then a second handle copied the original over the first
   one's changes); it is made under a name of its own (`….stroma-copying`, `whole.rs`), written to the disk and only then
   renamed, so a process ended in the middle leaves no half file: the next start deletes what is left. **Different from
   Windows:** a handle that only reads, or was duplicated, before the first write goes on reading the original; byte-range
   locks from before it aren't carried over; and until it, others can open the file although the share mode forbids it; and a write through a handle that stayed open while the file was deleted brings the file back.
   Deletes and renames (`deletes.rs`): a handle opened to delete or rename in
   the game's folder never gets that right on a mod's or the game's file; a delete is noted and done at close, as
   Windows does: the path goes on the session's deleted list (every lookup, listing and attribute query checks it
   first; a deleted folder hides everything under it; a folder must be empty as the game sees it). What this session
   made is deleted for real. A rename copies a mod's or the game's file to `Game Output\` under the new name and
   deletes the old name; what this session made moves for real. A file or folder moved in from elsewhere goes to
   `Game Output\`, copied when that is on another drive, and a hard link with an end in the game's folder is a copy
   (`arrive.rs`, 2026-12-28: until then a rename from outside went into the real game folder, as Wrye Bash's patch
   did). Deletes and makes-again are journalled in the session
   log (`deleted`, `restored`) for the review. Opens relative to an open folder of the game's (`RootDirectory`, as
   `remove_dir_all` uses) resolve through that folder's path; relative to a folder no hook saw opened (the process's
   current folder, opened with it before the hooks were in: a command prompt's `echo x> file`), through the path the
   file system gives that folder (2026-12-19: such a write went into the real game folder).
   A program started from a mod's folder as if from its place in the game (#56, a tool mod "Into the Game"):
   `STROMA_VFS_SELF` names that place, which `GetModuleFileNameW` and `GetModuleFileNameA` answer for its own module, and `STROMA_VFS_DIR`
   the folder it starts in, set by the DLL through the hooks (it may be there only through the mods). Both are taken
   out of the environment as the DLL starts, so the programs it starts are themselves. Still open: renaming a folder a mod or the game has
   (refused), the review.
6. Child processes. **Done 2026-12-14** (`vfs-hook`'s `child.rs`): `CreateProcessInternalW` (every Win32 way of
   starting a program ends there) is hooked; the child is created paused, gets `StromaVFS.dll` first in its import
   table as the game did (`inject::put_in`), then runs (unless its parent asked for it paused). A child given an
   environment of its own gets the VFS's variables and the DLL's folder added to it; the DLL puts its folder first in
   its own process's `PATH` as it starts, so a child inheriting the environment finds it too (the folder DLL loads
   it by full path and sets no `PATH`: Crimson Desert starting Steam then failed with "StromaVFS.dll was not found"). Only a program inside the game's folder is injected, and for a tool (its own program lies outside it) those in its
   folder and console programs anywhere (2026-12-28: DynDOLOD's LODGen saw the bare game and failed; Synthesis runs
   its patchers with `dotnet`; browsers have windows, so they stay out). A child of the other kind (32-bit in a 64-bit game, or the
   other way round) gets the DLL of its kind (2026-12-28; before, it ran without the VFS). One the DLL can't go into runs
   without it, and the session log says so (`loader-failed`).

   **Programs only the mods have** (`place.rs`, 2026-12-28), started by their place in the game's folder: Windows opens a
   program itself, past the hooks, so it found none there (or the game's own, where a mod replaces it). Its search for the
   program does go through the hooks and ends in `NtCreateUserProcess`: that call is refused for such a place, and the mod's own file
   started instead as if from there (`STROMA_VFS_SELF`, as Stroma starts a tool of a mod's). A batch file goes to the command
   prompt. The same for a folder to start in that only the mods have (`STROMA_VFS_DIR`). Such a program finds the DLLs it
   imports beside its own file, not those another mod puts at its place.

   **What the others do** (`journal.rs`, 2026-12-28): each process keeps what the session made and deleted itself, as it
   is asked at every lookup. Until now it only knew its own changes and what was in `Game Output\` when it started, so
   Nemesis never saw what its converter wrote. The processes of a session (`STROMA_VFS_SESSION`, set by the first, inherited)
   share a list of changes in memory: a lookup compares one number, and only when it differs takes the new ones in, in order. When the list
   is full (8 MB) it starts again with what is deleted, and who is behind reads `Game Output\` again. A process that can't get at the
   list within two seconds goes on by itself, asks again at each lookup without waiting, and then tells the others what it did.

   **Programs of .NET Framework** (2026-12-28; Papyrus' compiler, Script Merger, FNIS): Windows doesn't read their import
   table, and .NET refuses a changed one (`BadImageFormatException`, tried on x64, x86 and "any CPU" programs). They get a queued
   call instead (`QueueUserAPC` of `LoadLibraryW` with the DLL's full path on the paused first thread), which runs once Windows
   has set the process up and before .NET starts. The call has to come from a program of the same kind, so for one of the
   other kind, and for everything a 32-bit program starts that is 64-bit, `StromaLoad.exe` does it (crate `stroma-vfs-load`, built for both,
   beside the DLL): given the ids of the process and its thread, it ends when the DLL is in. An "any CPU" program says 32-bit in
   its header and runs as 64-bit: what counts is what the process runs as. .NET's later versions start through an
   ordinary program and use the import table.

   **32-bit games** (The Witcher): Stroma carries a second, 32-bit build of `StromaVFS.dll` (`build.rs`, target `i686-pc-windows-msvc`), written out as `StromaVFS.x86.dll` beside the 64-bit one in `VFS\<hash>\` (a name of its own, so `PATH` never finds the wrong kind). The import names the one of the exe's kind (`launch::Machine`); the import rewrite handles PE32 (4-byte thunks, data directories 96 bytes into the optional header, `DependentLoadFlags` at 0x36). A 32-bit tool of a 64-bit game gets it the same way. The folder DLL (starts outside Stroma) has a 32-bit build as well, which goes in for a 32-bit exe (`folder_dll::machine_of`).
   Names (`names.rs`, 2026-12-19): a handle opened elsewhere (a mod's file, a folder a mod has, one in `Game
Output\`) is named by its path in the game's folder: `GetFinalPathNameByHandleW` (what `std::filesystem::canonical`
   and `relative` ask) answers the game's path with a drive letter or none; a volume GUID or device name stays the
   real one's. Cyber Engine Tweaks loads a mod's `init.lua` only when `relative` finds it inside the mod's folder: a
   folder from `Game Output\` and its file from a mod were two unrelated places, and every CET mod with a log or
   settings file in `Game Output\` failed to load ("sol: file error: cannot open").

7. Crimson Desert `bin64` end to end (the ASIs loaded early, their writes). **Done:** through the folder DLL, without an ASI loader and
   without the session method.
8. Witcher 3 end to end, measured against MO2 on a large list (thousands of files, listings). **It runs with its mods**; the
   measuring against MO2 is open.
9. The virtual folder view (the index as an Explorer-like tree): done in 0.39.0 (#78).
10. Bind-link prototype (parallel, small, research).

If our own system ever couldn't be made to work, USVFS stays possible as a fallback: Stroma would then be released
under GPL-3, as MO2 is (the planned MPL-2.0 allows that).
