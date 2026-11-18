# Working on Stroma

The rules the code follows. They hold from the first commit, so the code never needs a clean-up pass.

## Before committing

```
npm run format   # Prettier + rustfmt
npm run lint     # formatting check, svelte-check, clippy with warnings as errors
npm test         # unit tests: the interface's (vitest, src/**/*.test.ts) and the core's (cargo test)
```

All three must pass; CI runs the same on every push (`.github/workflows/ci.yml`: `lint:ui` / `test:ui` on Linux,
`lint:core` / `test:core` on Windows; pushes that only touch docs or `tools/` skip it). The Rust version is pinned in
`rust-toolchain.toml` for both; raising it is its own commit, with whatever its clippy finds fixed. Pure logic in the interface (lib/\*.ts) gets tests next to it; a test file that needs a DOM asks
for one at its top (`// @vitest-environment happy-dom`).

## Commits and the changelog

- [Conventional Commits](https://www.conventionalcommits.org/): `type(scope): summary`, summary in the imperative,
  under ~72 characters. Types: `feat`, `fix`, `refactor`, `perf`, `docs`, `test`, `chore`, `build`, `ci`. The body
  says _why_ when the diff doesn't.
- One logical change per commit; formatting-only changes go in their own commit.
- Every change a user would notice adds a line to `## [Unreleased]` in `CHANGELOG.md`, in plain words. Released
  sections are never rewritten.
- Commit as the project's noreply address (`git config user.email`), never a private one.

## Code

- **Own code only.** No code taken from other mod managers or game tools. Knowledge of game formats comes from our
  own research. Open-source libraries are fine; add them to `THIRD_PARTY_NOTICES.md`.
- **Matching VS Code, before any interface work:** compare twice, every time.

  1. The source (Code - OSS, MIT): values, especially its Modern UI (`src/vs/workbench/contrib/modernUI`, sizes in
     `platform/theme/common/sizes/baseSizes.ts`), and who sets each CSS variable at run time (a `var(--x, fallback)`
     fallback is not what VS Code shows: the frosted glass is 80 %, set from a setting, not the 92 % fallback).
  2. Live: drive both windows, VS Code and Stroma. Click, hover, drag, press keys, right-click, resize; watch the
     behaviour, the mouse pointer's shape, timing, focus, every literal detail; capture and measure both. Translucency
     and blur are compared over a high-contrast pattern, never over flat backgrounds.

  Then write the code, and check it live again. Findings go in `docs/VSCODE-PARITY.md`. Code taken from VS Code keeps
  its MIT notice (THIRD_PARTY_NOTICES.md). Never use the names "Visual Studio Code" / "VS Code" or Microsoft's logo for
  Stroma.

- **Everything new goes through the baseline:** a new function, interface element or behaviour isn't done until it
  uses the baseline's shared pieces (an existing component, helper, token, command or style, extended if needed; say
  which, or why none fits), has its parity check (`tools/parity/checks`) and parity record, stays within the
  performance budget (`tools/perf/measure.py`) when it touches start-up, lists or motion, and passes the tests and CI.
  Nothing grows its own stray version of something the baseline has.
- **Decisions are never final:** before revisiting a part or starting the next one, review the decisions that touch it
  (`docs/ROADMAP.md`, the issues, the deliberate differences in `docs/VSCODE-PARITY.md`) and say which still hold.
- **One implementation per kind of thing:** a button, menu, list, input, drag or style that exists is used or extended,
  never copied for one more place.
- **Comments say why**, not what the next line does. Every module starts with a doc comment saying what it is for;
  every public Rust item has a `///` doc (the `missing_docs` lint enforces it); exported TypeScript functions and
  types get a `/** */` comment.
- **Names are whole words** (`profile`, not `prf`), except the usual short ones (`i`, `e`, `id`, `ui`).
- **Rust:** no `unwrap()` outside tests; errors are `Result`s with a module error type. `unsafe` only in modules that
  need Windows APIs, each block with a `// SAFETY:` comment.
- **Interface:** colours and sizes come from the variables in `app.css`; no logic that touches the disk.
- **No dead code**, commented-out code or debug leftovers in commits.

## Files people may open

Every file Stroma writes for people to see (settings, load orders, mod info) is meant to be read and edited by hand:

- TOML, never JSON for these (TOML allows comments and reads like an INI file).
- A header comment saying what the file is and whether editing it by hand is fine.
- A comment above each setting saying what it does and which values work.
- Readable names for files and folders (`Load order.toml`, `Game Output\`), no full paths inside.

Write them with `files::write_toml(path, value, header, notes)`, which adds the comments.

## Logging

- Rust: `log::error!` / `warn!` / `info!` / `debug!`. Interface: `log` from `$lib/log`, never `console.*`.
- `error`: something failed and the user lost something (a file not written, a launch that didn't happen).
  `warn`: something unexpected that we worked around. `info`: what the user did and its outcome (profile switched,
  mod installed). `debug`: details for tracing a problem.
- Say what happened and with what: `"profile switched: Default -> Testing (41 mods)"`, not `"switching profile"`.
- Never log the user's name, account details or sign-in tokens. Prefer paths relative to the folder they belong to.
