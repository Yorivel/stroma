# Help with Stroma

Good to have you here. Stroma is young and changes quickly, so small, finished pieces work best.

## What helps

- **Reports.** [Tell what went wrong](https://github.com/Yorivel/stroma/issues/new?template=bug.yml), with the log and the steps. Trying the
  newest release on a setup you can afford to lose is a real help.
- **Fixes.** Anything in the [issues](https://github.com/Yorivel/stroma/issues) marked as a bug, or one you found yourself.
- **Games.** Many need one text file: [Adding a game](docs/ADD-A-GAME.md).
- **The guide.** A step that is wrong or unclear (`guide/`).

For anything new or larger, [open an issue](https://github.com/Yorivel/stroma/issues/new?template=idea.yml) first, so you don't build something that is
already under way or that doesn't fit.

## Build it

You need Windows 11 and:

- [Rust](https://rustup.rs) with the C++ build tools it asks for. The right version and the 32-bit target come by themselves
  (`rust-toolchain.toml`)
- [Node.js](https://nodejs.org) 22.17 or newer

```
npm ci
npm run tauri dev
```

The first build takes a while. This Stroma keeps its settings apart from an installed one (`%APPDATA%\Stroma Dev`). It can find the
libraries you have on your drives, though: try your changes on a game or profile you can do without.

## Send a fix

1. Fork the repository and make a branch.
2. Before you commit:

   ```
   npm run format   # puts the code in shape
   npm run lint     # types, lints, formatting
   npm test         # the tests
   ```

   The same runs on your pull request. Only touched the interface? `npm run lint:ui` and `npm run test:ui` are enough, and quick.

3. Would a user notice it? Add a line in plain words under `## [Unreleased]` in [CHANGELOG.md](CHANGELOG.md).
4. Open the pull request, and say what you tried and what you didn't.

A fixed bug should bring the test that would have found it, where that is possible.

## Good to know

- Stroma follows VS Code in how it looks and behaves. "VS Code does it like this" is a good reason for a change.
- **Never include** game files, anything taken out of them, other people's mods, or code from other mod managers.
- By sending a change you agree that it is under the project's licence, [MPL-2.0](LICENSE).
- You can skip what compares Stroma with a running VS Code (`tools/parity`) and the tests with real games (`tools/live`). They need a
  setup of their own; the maintainer runs them. Is your change about speed? [How it is measured](docs/PERFORMANCE.md).

More, if you want it: [how the code is organised](docs/ARCHITECTURE.md), [the rules it is built by](docs/RULES.md),
[what is planned](docs/ROADMAP.md).

Found a security problem? Please don't open an issue: [SECURITY.md](SECURITY.md).
