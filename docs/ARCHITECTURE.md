# Architecture

How Stroma is put together, and where new code goes. Keep this file current: a change that moves a boundary updates
it in the same commit.

## Two halves

```
┌──────────────────────────────┐   invoke("command", args)   ┌──────────────────────────────┐
│ Interface (src/)             │ ──────────────────────────▶ │ Core (src-tauri/src/)        │
│ Svelte 5 + TypeScript        │ ◀────────────────────────── │ Rust                         │
│ shows state, sends requests  │   results, events           │ disk, game, network, VFS     │
└──────────────────────────────┘                             └──────────────────────────────┘
```

- **The core owns every side effect.** Reading and writing mod folders and profiles, scanning files, conflicts,
  launching the game, downloads and the Nexus API all happen in Rust. The interface never touches the disk.
- **The interface owns presentation.** It holds a copy of the state it shows, sends requests through Tauri commands,
  and updates from their results (and, later, from events the core sends).
- **Types cross the boundary as JSON.** A Rust struct sent to the interface derives `serde::Serialize` with
  `#[serde(rename_all = "camelCase")]`, and has a matching TypeScript interface in `src/lib/types.ts`.

## Core (`src-tauri/src/`)

| Module        | Job                                                                                                                                                                                                                                                             |
| ------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `lib.rs`      | Builds the app: plugins, commands, start-up. No logic of its own.                                                                                                                                                                                               |
| `logging.rs`  | Log targets, levels and rotation; the start-up lines.                                                                                                                                                                                                           |
| `desktop.rs`  | Makes the window behave like a desktop app: WebView2's browser shortcuts and right-click menu off, developer tools in debug builds, the exe's product name and network-drive checks. The only module allowed `unsafe` (COM and Win32).                          |
| `commands.rs` | The commands the interface calls and the state they share (the workspace or why there is none, the settings, the Steam games as read last). Thin: open the game, call the module, answer with the saved view; errors become messages.                           |
| `workspace/`  | The folder Stroma.exe is in: `Stroma\Library` and `Stroma\System`, `Settings.toml` (one list of settings the file's notes and the Settings page come from; watched, so a hand edit applies at once), the placement check (where Stroma.exe shouldn't be).       |
| `games/`      | The managed games: `Game.toml`, where each is installed on this PC (`This PC\Games.toml`), Steam's libraries and manifests. `ManagedGame` is one game opened for work; every profile change goes through it, so `Game.toml` always names a profile that exists. |
| `library/`    | A game's setup: `Mods\` with `Mod.toml`, `Profiles\` with `Load order.toml`, and the edits on them. Names are matched to the folders on disk without regard to case.                                                                                            |
| `nexus/`      | Nexus Mods: the sign-in (OAuth 2.0 with PKCE, a loopback redirect on `127.0.0.1`), the tokens in Windows' credential store, the account from userinfo, the HTTP client with Nexus's application headers and rate limits, nxm links. No API keys, ever.          |
| `files.rs`    | Safe writes (temporary file, flushed, then swapped in), the `Document` trait for TOML files with comments for people, folder helpers, and names: `FolderName` (a checked Windows folder name) and `same_name` (compared as Windows does).                       |
| `error.rs`    | The core's error type; every error names what it is about.                                                                                                                                                                                                      |

Planned, by milestone (docs/ROADMAP.md):

- Game support per game (Crimson Desert first: how mods load, launch), as plugins (M7).
- `vfs/`: layering mods over the game folder without copying, for games without their own mod loading.
- `nexus/`: the Nexus Mods API, nxm links, downloads, update checks.

Errors: functions return `crate::error::Result`; its `Error` (`thiserror`) names the file or thing each error is
about, so a message needs no more context. Commands turn errors into messages the interface can show. No `unwrap()`
outside tests; `expect("why this cannot fail")` only where failure is a bug.

Names from outside (the interface, a hand-edited file) never become paths directly: they become a `FolderName`
first, which refuses slashes, `..`, device names and everything else Windows refuses. Reading a file the user may
have edited never loses their work silently: settings and records fall back to their defaults with a warning and
keep the file as it is until it is written again; a load order that can't be read is an error.

## Interface (`src/`)

| Path                         | Job                                                                                                                                                                                                                                                                                                                                                                                                                          |
| ---------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `app.css`                    | The theme: every colour, radius and size as a CSS variable named after VS Code's own colour or size, with values from VS Code 1.146's source (see `docs/VSCODE-PARITY.md`). Components use the variables, never literal colours (the logo's brand art aside). Also the shared rules: icon buttons (`.icon-button`), input boxes (`.monaco-inputbox`), `.label-description`, frosted glass, hovers, overlay scrollbars.       |
| `lib/types.ts`               | Types shared by the components (tabs, menus, quick input requests, notices), and the shapes the core sends.                                                                                                                                                                                                                                                                                                                  |
| `lib/commands.ts`            | The shape of a command and its helpers. Every action is a command defined once in `+page.svelte`; menus (`menuEntry`), the command palette (`paletteItems`) and the keyboard (`runShortcut`) all take it from there.                                                                                                                                                                                                         |
| `lib/keys.ts`                | Keyboard movement through items: `navigate` (pure: which item a key moves to) and `rove` (moves the focus). Every list, menu, bar and tab strip uses it.                                                                                                                                                                                                                                                                     |
| `lib/pointer.ts`             | `trackPointer`: follows a press until it ends; every drag uses it, so listeners never outlive a drag.                                                                                                                                                                                                                                                                                                                        |
| `lib/sash.ts`                | VS Code's sash behaviour as an action (`use:sash`): the hover delay, the drag, the window-wide cursor.                                                                                                                                                                                                                                                                                                                       |
| `lib/tree.ts`                | The mod list's rows from a load order (groups, folding, filtering) and where a drag lands; pure.                                                                                                                                                                                                                                                                                                                             |
| `lib/history.svelte.ts`      | Back / forward through the editor tabs shown.                                                                                                                                                                                                                                                                                                                                                                                |
| `lib/dom.ts`, `lib/tauri.ts` | Small helpers: `reveal` (scroll into view after the DOM updates), `fromTextField`; `unlisten` for Tauri listeners in `$effect`.                                                                                                                                                                                                                                                                                              |
| `lib/log.ts`                 | Logging into the core's log. Use instead of `console.*`.                                                                                                                                                                                                                                                                                                                                                                     |
| `lib/hover.ts`               | VS Code's hovers as an action: `use:hover={{ text, placement, pointer }}`. Use it instead of `title`.                                                                                                                                                                                                                                                                                                                        |
| `lib/scrollbar.ts`           | VS Code's overlay scrollbars as an action: `use:scrollbar` on every scrolling element.                                                                                                                                                                                                                                                                                                                                       |
| `lib/filters.ts`             | VS Code's quick pick matcher (`matchesFuzzy`), ported from its `filters.ts`.                                                                                                                                                                                                                                                                                                                                                 |
| `lib/logsyntax.ts`           | VS Code's `log` grammar ported: a log line to coloured pieces (dates, levels, strings, numbers); pure.                                                                                                                                                                                                                                                                                                                       |
| `lib/output.svelte.ts`       | The Output view's state: this run's lines from the core (`log_lines`, then `log-line` events), the filter, the levels shown, auto scrolling, Clear Output.                                                                                                                                                                                                                                                                   |
| `lib/find.ts`                | The find box's matching (query and options to matches and highlight pieces); no UI.                                                                                                                                                                                                                                                                                                                                          |
| `lib/*.test.ts`              | Unit tests for the pure modules (vitest: `npm test`).                                                                                                                                                                                                                                                                                                                                                                        |
| `lib/components/`            | One component per part of the window, each rebuilt from its VS Code counterpart: `TitleBar` (+ `MenuBar`, `Menu`), `ActivityBar`, `SideBar` (+ `SideSection`), `Sash`, `EditorTabs`, `Breadcrumbs`, `ModList` (+ `FindWidget`), `StatusBar`, `Notifications`, `QuickInput`, `Welcome`, `Watermark`, `Modal` (+ `SettingsEditor`), `Panel` (+ `OutputView`, `OutputActions`); shared controls: `Select` (VS Code's dropdown). |
| `routes/+page.svelte`        | Puts the window together and holds the app state: the core's data, the commands, the tabs, the quick input.                                                                                                                                                                                                                                                                                                                  |

Components take data through props and report changes through `$bindable` props or callbacks; they don't reach into
global state. Answers from the core apply in the order they were asked for (`showView`): a late answer never replaces
a newer view, and a failed one keeps what shows.

## Logging

One log for both halves: the console in dev, `stroma.log` in the workspace's `Stroma\System\Logs` (the app's own
log folder if there is no workspace; rotated at 5 MB, 5 old files kept), and the Output view, which gets this run's
last 10,000 lines from the core (`log_lines`) and each new one as a `log-line` event. Debug builds log at `Debug`,
release builds at `Info`. See `logging.rs` and `lib/log.ts`.

## Window settings in `tauri.conf.json`

- `decorations: false`: Stroma draws its own title bar (`TitleBar.svelte`).
- `backgroundColor: #3c3c3c`: the window shows the frame colour, not white, before the interface has loaded.
- `additionalBrowserArgs`: wry's defaults plus `--disable-smooth-scrolling`, because VS Code's lists jump one step
  per wheel notch instead of gliding.
