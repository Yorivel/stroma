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

| Module        | Job                                                                                                                                                                                                                                    |
| ------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `lib.rs`      | Builds the app: plugins, commands, start-up. No logic of its own.                                                                                                                                                                      |
| `logging.rs`  | Log targets, levels and rotation; the start-up lines.                                                                                                                                                                                  |
| `desktop.rs`  | Makes the window behave like a desktop app: WebView2's browser shortcuts and right-click menu off, developer tools in debug builds, the exe's product name and network-drive checks. The only module allowed `unsafe` (COM and Win32). |
| `commands.rs` | The commands the interface calls, and the state they share. Thin: check input, call the module, turn errors into messages.                                                                                                             |
| `workspace/`  | The folder Stroma.exe is in: `Stroma\Library` and `Stroma\System`, `Settings.toml`, the placement check (where Stroma.exe shouldn't be).                                                                                               |
| `library/`    | A game's setup: `Mods\` with `Mod.toml`, `Profiles\` with `Load order.toml`, and the edits on them.                                                                                                                                    |
| `files.rs`    | Safe writes (temporary file, then swap), TOML files with comments for people, Windows folder-name checks.                                                                                                                              |
| `error.rs`    | The core's error type; every error names what it is about.                                                                                                                                                                             |

Planned, by milestone (docs/ROADMAP.md):

- `games/`: what each supported game needs (Crimson Desert first): where it lives, how mods load, launch.
- `vfs/`: layering mods over the game folder without copying, for games without their own mod loading.
- `nexus/`: the Nexus Mods API, nxm links, downloads, update checks.

Errors: functions return `Result` with a module error type (`thiserror`); commands turn them into a message the
interface can show. No `unwrap()` outside tests; `expect("why this cannot fail")` only where failure is a bug.

## Interface (`src/`)

| Path                  | Job                                                                                                                                                                                                                                                                                                |
| --------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `app.css`             | The theme: every colour, radius and size as a CSS variable named after VS Code's own colour or size, with values from VS Code 1.146's source (see `docs/VSCODE-PARITY.md`). Components use the variables, never literal colours. Also the shared rules: frosted glass, hovers, overlay scrollbars. |
| `lib/types.ts`        | Types shared by the components, and the shapes the core sends.                                                                                                                                                                                                                                     |
| `lib/log.ts`          | Logging into the core's log. Use instead of `console.*`.                                                                                                                                                                                                                                           |
| `lib/hover.ts`        | VS Code's hovers as an action: `use:hover={{ text, placement, pointer }}`. Use it instead of `title`.                                                                                                                                                                                              |
| `lib/scrollbar.ts`    | VS Code's overlay scrollbars as an action: `use:scrollbar` on every scrolling element.                                                                                                                                                                                                             |
| `lib/filters.ts`      | VS Code's quick pick matcher (`matchesFuzzy`), ported from its `filters.ts`.                                                                                                                                                                                                                       |
| `lib/find.ts`         | The find box's matching (query and options to matches and highlight pieces); no UI.                                                                                                                                                                                                                |
| `lib/components/`     | One component per part of the window, each rebuilt from its VS Code counterpart: `TitleBar` (+ `Menu`), `ActivityBar`, `SideBar` (+ `SideSection`), `Sash`, `EditorTabs`, `Breadcrumbs`, `ModList` (+ `FindWidget`), `StatusBar`, `Notifications`, `QuickInput`, `Welcome`.                        |
| `routes/+page.svelte` | Puts the window together and holds the app state.                                                                                                                                                                                                                                                  |

Components take data through props and report changes through `$bindable` props or callbacks; they don't reach into
global state.

## Logging

One log for both halves: the console in dev, and `stroma.log` in `%LOCALAPPDATA%\com.yorivel.stroma\logs`
(rotated at 5 MB, 5 old files kept). Debug builds log at `Debug`, release builds at `Info`. See `logging.rs` and
`lib/log.ts`.

## Window settings in `tauri.conf.json`

- `decorations: false`: Stroma draws its own title bar (`TitleBar.svelte`).
- `backgroundColor: #3c3c3c`: the window shows the frame colour, not white, before the interface has loaded.
- `additionalBrowserArgs`: wry's defaults plus `--disable-smooth-scrolling`, because VS Code's lists jump one step
  per wheel notch instead of gliding.
