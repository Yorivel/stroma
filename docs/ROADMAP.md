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
- **Workspace = the folder `Stroma.exe` is in, named Stroma** (the setup page makes one; 0.1.36, the user: the exe
  belongs inside it). Beside the exe, the games' setups (`Library`) and Stroma's own files (`System`) are kept apart,
  with names people can read; nothing is made outside it:

  ```
  Stroma\
    Stroma.exe
    Library\
      Crimson Desert\           named from the exe's version info (ProductName), else the store's name
        Mods\<Mod name>\        each mod in its own folder, with Mod.toml (version, Nexus id, source archive)
        Profiles\<Profile>\     Load order.toml (order + what is enabled)
        Downloads\              the archives (the default; the user may pick another folder)
        Game Output\            what the game or its ASIs write while running
        Generated\              merges and the serve list; rebuilt any time, never edited (a README says so)
    System\
      Settings.toml
      Plugins\
      Logs\
      Tools\                   tools fetched rather than shipped: 7-Zip, for rar archives
      This PC\                  the only machine-specific part: where each game is installed on this PC
  ```

- **Portable:** a workspace copied to another PC is the same setup. Nothing stores a full path; games are recorded by
  store and app id (Crimson Desert: Steam 3321460) and found again through the store on a new PC, which fills in
  `System\This PC\`.
- **UI state (#20):** what happens inside the app (side bar width and visibility, open sections and tabs, the palette's
  place, find history) is remembered in `System\State.toml` and travels with the workspace; the window's size, place
  and maximised state depend on the PC's screens, so they stay in `System\This PC\Window.toml`.
- **Downloads folder:** each game's `Downloads\` by default; the user may pick another folder (downloads are
  temporary, so a fast or spare drive suits them). A chosen folder is machine-specific, so it is stored in
  `System\This PC\`; a workspace copied to another PC falls back to the game's own `Downloads\`.
- **Where `Stroma.exe` may live:** Stroma warns once, plainly, with a suggestion, when it sits at a drive's root,
  under `Program Files` or `Windows`, in a OneDrive / Dropbox folder, on the Desktop, in Downloads or Temp, on a
  network drive, or inside a game's own folder; and when it is on another drive than a game it manages (firm only
  for games deployed with hard links, which need one drive; Crimson Desert's loader reads from any drive).
- **The game folder stays vanilla.** Stroma writes there only during a session (bin64 for Crimson Desert), records
  every file it puts down, removes them after exit, and replays the record after a crash.
- **Vanilla check, kept simple:** file hashes recorded when the folder is known clean (right after Steam's "Verify
  integrity"); the check finds stray, missing and changed files. It is quiet: a status bar shield that turns yellow,
  one notification only when something new turns up or after a game update, never blocking a launch. Strays can be
  moved to a quarantine folder; changed and missing files go to Steam's own repair (`steam://validate/<appid>`).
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
  personal use, so the key path is removed before Stroma is public-facing; with a client id, sign-in uses OAuth.
  Nexus registers apps after reviewing their code with the base framework in place (support ticket, 2026-11-18), so
  the framework is built ahead (`src-tauri/src/nexus/`); a build without the client id Nexus issues can't sign in and
  says so (#32). Stroma becomes the handler for nxm links only when the user turns it on, so it never takes them from
  another manager unasked.
- **License:** closed and unlicensed until release, then **MPL-2.0** (Stroma's own files stay open; plugins may use
  any license).

## How Stroma runs Crimson Desert

MO2 needed its virtual file system only to show the loader the mod files. Stroma knows which file wins for every
path, so it doesn't:

1. **Build** (on launch, skipped when nothing changed): the winning file for every path; merges (`.xml` / `.css`
   `.merge`, xml-patch), JSON byte patches (format 2) and table edits (format 3) combined into `Generated\`; a
   **serve list** (game path to the real file).
2. **Deploy:** the ASI loader, our loader (MO2CDLoader, adapted to read the serve list) and the user's ASI mods into
   `bin64`, recorded.
3. **Launch** from the tab strip's ▷. The loader serves files straight from the mod folders.
4. **After exit:** remove what was deployed, move what the game or ASIs wrote into `Game Output\`, read the loader's
   log for a STOP (the game was patched and a lookup changed) and say so.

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

## Throughout

- Rust unit tests for every format (merges, patches, tables), on fixtures we write ourselves, never game files.
- Long tasks (install, build, hashing) run as background jobs with progress in the status bar and the log.
- Every user-visible change adds a line to the changelog; this file changes when a decision does.
