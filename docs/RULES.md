# The rules Stroma is built by

For whoever works on Stroma every day. New here, or here for one fix? [CONTRIBUTING.md](../CONTRIBUTING.md) is all you need.

## Before committing

```
npm run format   # Prettier + rustfmt
npm run lint     # formatting check, svelte-check, clippy with warnings as errors
npm test         # unit tests: the interface's (vitest, src/**/*.test.ts) and the core's (cargo test)
```

All three must pass; CI runs the same on every push (`.github/workflows/ci.yml`: `lint:ui` / `test:ui` on Linux,
`lint:core` / `test:core` on Windows; pushes that only touch docs or `tools/` skip it). The Rust version is pinned in
`rust-toolchain.toml` for both; raising it is its own commit, with whatever its clippy finds fixed. Pure logic in the interface (lib/\*.ts) gets tests
next to it; a test file that needs a DOM asks for one at its top (`// @vitest-environment happy-dom`).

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
  own research. Open-source libraries are fine; `python tools/release/notices.py` adds them to `THIRD_PARTY_NOTICES.md`.
- **Matching VS Code, before any interface work:** compare twice, every time.

  1. The source (Code - OSS, MIT): values, especially its Modern UI (`src/vs/workbench/contrib/modernUI`, sizes in
     `platform/theme/common/sizes/baseSizes.ts`), and who sets each CSS variable at run time (a `var(--x, fallback)`
     fallback is not what VS Code shows: the frosted glass is 80 %, set from a setting, not the 92 % fallback).
  2. Live: drive both windows, VS Code and Stroma. Click, hover, drag, press keys, right-click, resize; watch the
     behaviour, the mouse pointer's shape, timing, focus, every literal detail; capture and measure both. Translucency
     and blur are compared over a high-contrast pattern, never over flat backgrounds.

  Then write the code, and check it live again. Findings go in `docs/VSCODE-PARITY.md`. Code taken from VS Code keeps
  its MIT notice (THIRD_PARTY_NOTICES.md). Saying that Stroma looks and works like VS Code is fine. Stroma is never called "VS Code" or "Visual Studio Code",
  never uses its logo, and never reads as if it came from Microsoft.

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

## How a feature behaves

What the audit of 2026-12 found wrong was seldom one mistake: the same few causes came back in one part after another.
So a new feature is held against these, and a bug is looked for wherever its cause can be:

- **People already know how it works.** Do what VS Code does in the nearest place, keys, menus and all; where it has
  nothing like it, what Windows does. Something else needs a reason, written in `docs/VSCODE-PARITY.md`.
- **Finish the feature.** What a user would try next is part of it: several at once, the keyboard, the right-click menu,
  Escape, undoing it, the way back. Look what the same thing elsewhere in Stroma can do.
- **Repair the cause, not the place it showed.** A second key listener, flag or timer for one case is a sign that the
  shared piece is missing something: extend that (`ListState`, `place`, `finds`, `trackPointer`, `holdFocus`).
- **What shows is true.** No mark, count or button without the behaviour behind it, and no behaviour without a sign of
  it. "Nothing here" is said only once it was read; still reading, and couldn't be read (why, Try Again), say so.
- **Take the target before waiting.** The game, the profile and the rows are taken when the user asks and passed along to
  the end (`targetOf`); after an `await`, "the open one" may be another. The core is told the profile and the names, never
  "the current" or a row's number.
- **What remembers a thing by its name follows a new one.** Open tabs, every profile's order, tools' paths, a mod's own
  record: all follow a rename or a move, or none does.
- **A name from outside isn't a key.** What an installer, Steam, Nexus Mods or a file edited by hand names can come twice
  and hold any letter: drop doubles where the list is read, and cut text with `get`, never at a byte.
- **When work leaves the window's thread, ask what can be clicked now that couldn't be before.** Changes to one game take
  its turn (`alone`); launching, tools and closing wait for them.
- **Several rows are one action:** one question, one call to the core, one message that names what failed, and the rest
  still done.
- **A new setting gets its place in the same change** (#131): one of the six groups, a plain name that says what happens, and
  the words people would search for (`words` in `settings.rs`). One of a game or a profile goes into the game's tab
  (`gamesettings.ts`), and stays in the menu of what it acts on; one that lives elsewhere gets its line under "Elsewhere".
- **Nothing is lost.** The new one is in place before the old one goes, and that goes to the Recycle Bin. A question is
  asked only when something is really lost, and it names it. A file that can't be read is left as it is. "It worked" from
  Windows or a library isn't proof that a deletion can be undone: look. What the tests do in another way than the program
  (`#[cfg(test)]` in `files::recycle`) is tried on Windows by hand.
- **An effect doesn't follow what it sets off.** In an `$effect`, name what it follows and put the rest in `untrack`:
  everything read before the first `await` counts, in the functions it calls too.
- **The place is kept.** Reading again, switching tabs or a rename moves neither the scroll place, the active row, the
  selection nor what is being typed. The keyboard is never left nowhere (`lib/focus.ts`).
- **Seen, not assumed.** It is done when it was tried: with the mouse, a double click too, without it, with nothing in
  the list, with three hundred, while something else runs, and with the core answering an error. Say what wasn't
  tried.

## Files people may open

Every file Stroma writes for people to see (settings, load orders, mod info) is meant to be read and edited by hand:

- TOML, never JSON for these (TOML allows comments and reads like an INI file).
- A header comment saying what the file is and whether editing it by hand is fine.
- A comment above each setting saying what it does and which values work.
- Readable names for files and folders (`Load order.toml`, `Game Output\`), no full paths inside.

Write them with `files::write_toml(path, value, header, notes)`, which adds the comments.

## Errors and feedback

What the user is told, and how, written once (#23). VS Code is the model: it tells little, and what it tells can be
acted on.

- **Nothing, when the change shows itself.** A profile switched, a mod turned on, a setting changed: the screen is the
  answer. No "Saved" or "Done" notifications.
- **A notification** (`notify`, the toasts) for what the user should know and can't see:
  - _error_: what they asked for didn't happen (a file couldn't be written, a launch failed). Every failed command
    becomes one by itself (`call` in `Workbench.svelte`); the core's error is the message.
  - _warning_: it happened, but with a problem, or something needs their attention (a setting fell back to its
    default, Stroma sits somewhere it shouldn't). It carries the button that fixes it ("Open Settings (TOML)"), or
    Don't Show Again when nothing in the app can.
  - _info_: only what they asked to know (About), or the end of something long they started and may have looked away
    from.
- **Under the input, not after it:** a name or value typed into the quick input is checked as it is typed and its
  problem shows there (`validate`); the core's refusal is the backstop, not the way to say it.
- **The log only:** what happens without the user asking (start-up scans, folders read, a file read again), and the
  detail behind every notification. The Output view (#24) is where a user finds it.
- **A blocking dialog only to confirm** what can't simply be undone (deleting a profile): a card over the window
  (`confirm` in `#lib/tauri.ts`, in the core `question.rs`): the question as the message, a detail when it helps, the button
  named for what it does (`&Delete`) and Cancel. Enter picks the button, but Cancel where a yes can't be taken back at
  all. Never to report an error; nothing else blocks.
- **The status bar** shows lasting states (the vanilla check's shield, signed in to Nexus Mods), never events.
- **How errors read:** the core's errors (`error.rs`) are phrases in lower case that say what failed and with what:
  "couldn't write Stroma\User\Settings.toml: access is denied"; the user data's files named from `%APPDATA%`, a
  library's whole, the system's reason without its error number (the log keeps it: `Error::log_line`); never a token
  or an account detail.
  The interface capitalises the first letter when it shows one. A failed command is logged at the error's level
  (`Error::level`).
- **Crash safety:** a file is written whole or not at all (`write_atomic`, `write_toml`); a folder operation is done
  aside and moved into place (a profile copy), or handed to Windows whole (a profile delete goes to the Recycle Bin).
  Several files in a row are written in the order that, cut short anywhere, still opens (a new game's `Game.toml`
  before its folders, which are made again when missing).

## Logging

- Rust: `log::error!` / `warn!` / `info!` / `debug!`. Interface: `log` from `#lib/log.ts`, never `console.*`.
- `error`: something failed and the user lost something (a file not written, a launch that didn't happen).
  `warn`: something unexpected that we worked around. `info`: what the user did and its outcome (profile switched,
  mod installed). `debug`: details for tracing a problem.
- Say what happened and with what: `"profile switched: Default -> Testing (41 mods)"`, not `"switching profile"`.
- Never log the user's name, account details or sign-in tokens. Prefer paths relative to the folder they belong to.
- A line about many things names the first few and how many there were.

## The guide

`guide/` is shown by GitBook (`.gitbook.yaml`) and is built into Stroma (Help > Guide).

- For a player who has never seen Stroma: what to do comes first, how it works after it. One page for one thing a user wants to
  do, short friendly sentences, choices in tables, examples and what can go wrong folded away in `<details>`.
- Buttons and menus by their exact names, in bold. Every step is read in the code or tried, never written from memory.
- What is every game's stands in the general pages; what is one game's own in that game's guide.
- A feature and its page change in the same commit. Pictures: `docs/GUIDE-MEDIA.md`; films stay small, as they are in the
  download. `src/lib/guide.test.ts` fails when a link or picture leads nowhere, and when a bold name or a
  shortcut isn't one of the program's.

## The README

- It says only what the latest release has: people read it beside the download. What `main` has beyond that goes in with the release, as
  do its games and pictures.
- The same words, numbers and look as the Nexus Mods page, with a story of its own: Stroma's logo opens into your game, your mods and what you
  play. `tools/media/readme_art.py` draws that film, and the card for shared links; `supported_games.py` the row of covers; the pictures of the
  app are in `assets/app`, taken with the released build (`docs/GUIDE-MEDIA.md`).
- It stands on GitHub's dark and its light ground: look at both after a change.

## The Nexus Mods page

`docs/nexus/` is the page's only source: `page.bbcode` (text), `art.html` (artwork, its rules on top) with the pictures it uses, `numbers.toml`
(what was measured), `summary.txt`. `python tools/media/nexus_page.py` checks tags, guide links and length, then writes a preview and the finished
text to `testing/nexus-page/`. The page loads its pictures from the `nexus` branch: put `media/` there first. `page-tile.png` and
`page-banner.png` aren't on it: they are uploaded on Nexus Mods by hand. `tools/media/page_pictures.py` takes the pictures of the app, with the build
that is released.

- One story, told with one thing: a barrel three mods want, the list in the app that says who wins, then all 30,884 files like it. What doesn't
  belong to it is a line with a sign, or goes into a spoiler with links to its pages of the guide.
- One surface, the page's own: no boxes or grounds behind the artwork, nothing that looks like an advertisement. Words are the page's text
  wherever BBCode can set them, so they can be translated, searched and read aloud. A picture is for what it can't do.
- The app is shown as it is, with real mods and their real file names, so that it works out itself who wins. No made-up mods, on the page, in the
  guide or in its pictures. Whose mod the artwork is drawn from is named and linked on the page.
- Short: 550 words in sight, about 5,000 px closed, 2 MB of pictures. A film shows its result first, for places that don't play it.
- What looks clickable is a link, and is a picture of its own. Nexus Mods has no jump links, so no tabs or menus.
- Other mod managers are treated with respect, and what is said about them comes from their own documentation.
- A number names its list, PC, versions and runs, and what was the same. It is measured again before a release relies on it.
- A feature the page names has to be in the release people download.

What Nexus Mods does with a page, measured there: ground `#29292e`, text `#f1f1f1` in Inter, a column of 1020 px; `[size=2]` is 13 px, none 14, 4 is 18,
5 is 24 and 6, the largest, 32. Larger pictures are shrunk to the column, each alone, so what stands side by side has to fit together. A picture
stands on the line the letters stand on. Spoilers have to be nested cleanly. Animated PNGs and animated WebP
play there (seen on 2026-12-31).

## Releasing

Before it: every page and picture that shows something changed since the last release is brought up to date (`docs/GUIDE-MEDIA.md`
for the pictures, taken with the build to be released).

1. Look over `### Highlights` on top of the `## [Unreleased]` lines: three to eight things that somebody who plays would be
   glad about, each in one line without numbers. The release's page, Stroma's release notes and the guide's page of all
   versions start with them. Then move the lines under `## [x.y.z] - <date>` and set the version in `package.json`,
   `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`. `python tools/release/releases.py --history` puts it on the guide's
   page of all versions. Collect small fixes into one release instead of publishing each; once Stroma is officially out on Nexus
   Mods, releases come less often still.
2. Commit, push, and push the tag `v<x.y.z>`. GitHub builds Stroma.exe and StromaSetup.exe from it and attests them
   (`.github/workflows/release.yml`); it publishes nothing. `gh run watch` waits for it.
3. With the tag checked out: `python tools/release/release.py --github` takes these files, checks that GitHub built them from
   this tag and commit, signs the update and writes `dist/<x.y.z>/`. Never sign a file that didn't pass this. The signing key's
   private half is `%USERPROFILE%\.stroma\stroma-update.key` (or `STROMA_UPDATE_KEY`); it never goes in the repo, a secret or
   a workflow, and must be backed up: without it no update can be signed again. Its public half, `src-tauri/update-key.pub`,
   is built into Stroma, which refuses anything it didn't sign.
4. Only once Stroma is officially out on Nexus Mods, from that release on: scan the finished files with Microsoft Defender, its definitions brought up to date first (PowerShell):

   ```
   & "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" -SignatureUpdate
   & "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" -Scan -ScanType 3 -File "$PWD\dist\<x.y.z>" -DisableRemediation
   ```

   Go on only when it says "found no threats". Otherwise nothing is published: look at what it names, and send a wrong find to
   Microsoft (https://www.microsoft.com/wdsi/filesubmission). Clean here doesn't promise that SmartScreen or other scanners agree.

5. `python tools/live/update.py <the release before> <x.y.z>`: the published Stroma updates itself to these files on test
   data, and nothing is lost.
6. Publish three files, from `dist/<x.y.z>/`:

   ```
   gh release create v<x.y.z> StromaSetup.exe stroma-update-<x.y.z>.bin latest.json --verify-tag --title "Stroma <x.y.z>" --notes-file release-notes.md
   ```

   `StromaSetup.exe` and `latest.json` have to keep their names: the download links and every installed Stroma go to them.
   The `latest` links can lead to the release before for a minute or two: look that `latest.json` there names the new version.

7. `python tools/release/releases.py --fold` puts the notes of the release before into a dropdown.

Without `--github` the script builds on your PC, for tests.

To try an update locally, serve a newer build's `dist/<version>/` (`--base-url http://127.0.0.1:<port>`) and start
the older release build with `STROMA_UPDATE_URL=http://127.0.0.1:<port>/latest.json`. Debug builds never check.
