# Strata

**Strata Mod Manager**: a mod manager for PC games with a VS Code-style interface. Mods stay in their own folders and are
layered over the game (a virtual file system), so the game folder stays vanilla.

Status: early development, private. Crimson Desert first.

## Stack

- **Core:** Rust (Tauri 2): mod lists, profiles, file scanning, conflicts, launching.
- **Interface:** Svelte 5 + TypeScript (SvelteKit, static), VS Code Dark+ look, codicons.

## Develop

Needs Rust (stable), Node.js LTS and the WebView2 runtime (part of Windows 11).

```
npm install
npm run tauri dev      # run with hot reload
npm run tauri build    # release build + installer
npm run check          # type-check the interface
cargo test --manifest-path src-tauri/Cargo.toml
```

## Conventions

- Commits follow [Conventional Commits](https://www.conventionalcommits.org/): `feat:`, `fix:`, `refactor:`, `docs:`,
  `chore:`, `test:`, `perf:`, with a scope where it helps (`feat(modlist): ...`).
- Every user-visible change adds a line to the `Unreleased` section of [CHANGELOG.md](CHANGELOG.md); released sections
  are never rewritten.
- Versions follow [Semantic Versioning](https://semver.org/); `0.x` until the first public release.
- Never commit game files, anything extracted from them, mod archives or personal setups (profiles, API keys).
