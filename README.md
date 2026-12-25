# Stroma

**Stroma Mod Manager**: a mod manager for PC games with a VS Code-style interface. Mods stay in their own folders and are
layered over the game (a virtual file system), so the game folder stays vanilla.

Status: early development. Stroma starts Skyrim Special Edition, Crimson Desert, Cyberpunk 2077 and The Witcher: Enhanced
Edition with mods; for other Steam games it can install and organise them.

## Stack

- **Core:** Rust (Tauri 2): mod lists, profiles, file scanning, conflicts, launching.
- **Interface:** Svelte 5 + TypeScript (SvelteKit, static), VS Code Dark+ look, codicons.

## Develop

Needs Rust (stable), Node.js 22.17 or newer and the WebView2 runtime (part of Windows 11).

```
npm install
npm run tauri dev      # run with hot reload
npm run tauri build    # release build + installer
npm run format         # format everything
npm run lint           # all checks (formatting, types, clippy)
python scripts/make_icons.py   # rebuild the app icons from assets/logo*.svg
cargo test --manifest-path src-tauri/Cargo.toml
```

How the code is organised: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). The rules it follows (commits, comments,
logging): [CONTRIBUTING.md](CONTRIBUTING.md).

Logs: `%LOCALAPPDATA%\com.yorivel.stroma\logs\stroma.log`.

## Conventions

Conventional Commits, a Keep a Changelog [CHANGELOG.md](CHANGELOG.md), Semantic Versioning (`0.x` until the first
public release). Details in [CONTRIBUTING.md](CONTRIBUTING.md). Never commit game files, anything extracted from
them, mod archives or personal setups (profiles, sign-in tokens).

## Licence

Stroma is licensed under the [Mozilla Public License 2.0](LICENSE): its own files stay open when changed and shared,
while game plugins and other work built on it may use any licence. Third-party work it includes or fetches is listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
