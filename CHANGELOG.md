# Changelog

All notable changes to Strata are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Project set up: Tauri 2 with a Rust core and a Svelte 5 + TypeScript interface.
- Window shell in VS Code's Dark+ look: own title bar with window buttons, activity bar, side bar with profiles and
  categories, editor tabs, status bar, with VS Code's codicons. The side bar and the editor are rounded cards on
  the window frame, as in current VS Code.
- Mod list: groups from separators (fold open and closed), enable checkboxes, selection, filter box and priority
  numbers. Shows sample data for now.
- Logging: one log for the core and the interface, in the console and in a rotating `strata.log` in the app's log
  folder.
