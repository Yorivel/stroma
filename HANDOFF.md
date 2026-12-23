# Handoff

For the agent picking this up in VS Code on Windows. Branch `claude/kind-hopper-9t1a1w`, on top of 0.50.0 (`196b441`),
written 2026-12-23. Not merged, no pull request, no release. **Delete this file before merging.**

It was made in a Linux container: Stroma itself never ran. The interface was driven in Chromium over a made-up core, so
everything under "To check on Windows" is still open.

CI passed on `bc26125` (interface, and the core's rustfmt, clippy and tests on Windows); the core is unchanged since.
See the branch's latest run for the interface.

## Done

1. **Ignore Conflict (#84)**, `8d93dc5`. A file in the Conflicts view (and in a mod window's Conflicts tab) has Ignore
   Conflict in its menu; the eye in the view's title, Show Ignored Conflicts, shows the ignored ones dimmed.
   - Core: `LoadOrder::ignored` (`library/load_order.rs`), written as `[[ignored-conflict]]` with `file` and two `mods`;
     `conflicts.rs` marks each `Contest` with the mods it is `ignored` with; the command is `ignore_conflict`.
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

**For the user to decide** (each changes what they see, so none was done)

| Where                     | Found                                                                                    | Suggestion                                              |
| ------------------------- | ---------------------------------------------------------------------------------------- | ------------------------------------------------------- |
| View menu                 | No Browse Nexus Mods, though it has a command and a key (Ctrl+Shift+N)                   | Add it after Collections                                |
| File menu                 | No Storage, Back Up All Games or Settings: only the gear or the command palette has them | Add Storage, Back Up and a Preferences submenu          |
| Edit menu                 | Holds only Find                                                                          | Move Go to Mod... and Filter Mods... there, or drop it  |
| Run menu                  | No Check Game Files or Mods Outside Stroma                                               | Add both                                                |
| Home, a game's menu       | Recount Sizes, though Home shows no sizes                                                | Leave it to the Storage page and the breadcrumb pickers |
| Home, a game's menu       | No Browse Nexus Mods or Open Game Settings, which its tab's menu has                     | Add both                                                |
| Home, Storage, tab menus  | Launch and Play Vanilla stay on for a game that isn't installed                          | Turn them off, as Home's launch button's menu does      |
| Output view               | The channel list has one channel, Stroma, and picking it does nothing                    | Hide it until there are more                            |
| Collections, a mod's menu | "Open Mod Page", where every other menu says "Open on Nexus Mods"                        | Use the same words                                      |
| Mod window, Game Output   | Del does nothing on selected files, though the menu has Delete                           | Make the key work and show it                           |
| Command palette           | No Import Backup (only on the Storage page)                                              | Add a command                                           |

## Next

1. The checks above, then the user's answers to the table.
2. #85 (mod details in the right card): how it opens is decided in the issue's comment.
3. #89 waits on its eight open questions. The Crimson Desert issues need the real game.
