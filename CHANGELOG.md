# Changelog

All notable changes to Strata are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Project set up: Tauri 2 with a Rust core and a Svelte 5 + TypeScript interface.
- Strata's logo: three layers in VS Code's blues (assets/logo.svg), as the app icon and in the title bar; a bolder
  drawing for 32 px and below (assets/logo-small.svg) keeps it solid at 16 px.
- Window shell in VS Code's Dark+ look: own title bar with window buttons, activity bar, side bar with profiles and
  categories, editor tabs, status bar, with VS Code's codicons. The side bar and the editor are rounded cards on
  the window frame, as in current VS Code.
- Matched to VS Code from side-by-side captures: 43 px activity bar with a rounded square behind the active icon,
  cards with 6 px corners and a line drawn over their edge, 33 px tab strip with the first tab at the card's edge,
  breadcrumbs under the tabs, 12 px semi-bold side bar title and section headers, a 28 px status bar whose first
  icon sits under the activity bar, Windows' own window-button glyphs, and the search box centred with back and
  forward arrows (tab history). Side bar title buttons show on hover; a title bar button hides the side bar.
- Behaves like VS Code, checked by driving both apps side by side: the hand cursor on everything clickable,
  VS Code-style tooltips (500 ms, with a pointer), keyboard focus rings, a side bar resize handle (blue on hover,
  double-click resets), list scrollbars that show on hover, wheel scrolling without animation, a shadow under the
  breadcrumbs while the list is scrolled. Ctrl+B or clicking the active activity icon toggles the side bar.
- Behaves like a desktop app, not a web page: no browser right-click menu, no browser shortcuts (F5 reload, Ctrl+F,
  Ctrl+P, ...); right-clicking the title bar shows Windows' window menu; the window opens on the frame colour.
- Find in the mod list (Ctrl+F), VS Code's find box: slides in, highlights matches, Enter / Shift+Enter (F3) move
  between them, match case / whole word / regular expression (Alt+C / W / R), "show only matches" (Alt+L), resizable.
  It replaces the filter box; Launch moved to the tab strip and the enabled count to the status bar.
- Mod list: groups from separators (fold open and closed), enable checkboxes, selection, filter box and priority
  numbers. Shows sample data for now.
- Logging: one log for the core and the interface, in the console and in a rotating `strata.log` in the app's log
  folder.
