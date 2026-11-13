# Changelog

All notable changes to Strata are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Project set up: Tauri 2 with a Rust core and a Svelte 5 + TypeScript interface.
- Window shell in VS Code's Dark+ look: own title bar with window buttons, activity bar, side bar with profiles and
  categories, editor tabs, status bar, with VS Code's codicons. The side bar and the editor are rounded cards on
  the window frame, as in current VS Code.
- Matched to VS Code from side-by-side captures: 43 px activity bar with a rounded square behind the active icon,
  cards with 6 px corners and a line drawn over their edge, 33 px tab strip with the first tab at the card's edge,
  breadcrumbs under the tabs, 12 px semi-bold side bar title and section headers, a 28 px status bar whose first
  icon sits under the activity bar, Windows' own window-button glyphs, and the search box centred with back and
  forward arrows (tab history). Side bar title buttons show on hover; a title bar button hides the side bar.
- Mod list: groups from separators (fold open and closed), enable checkboxes, selection, filter box and priority
  numbers. Shows sample data for now.
- Logging: one log for the core and the interface, in the console and in a rotating `strata.log` in the app's log
  folder.
