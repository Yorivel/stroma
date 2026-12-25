# Development log

Where the work is, so that it can be picked up without looking back. Newest first; "Where things stand" is rewritten each time.
What users get is in `CHANGELOG.md`, the plan and decisions waiting for the user are the GitHub issues.

## Where things stand (2026-12-25)

- **`main`** has the UX audit, phases 1 to 6, since 2026-12-25 (from `claude/kind-hopper-9t1a1w`, fast-forward), on top of 0.50.0. Not
  released: that waits for the user's word. The changelog's Unreleased says what is new.
- **Last done:** the live tests on Windows, the seven small faults they found repaired and tried again, the merge.
- **Now:** support for Skyrim Special Edition, approved by the user, on the branch `feat/skyrim`. Built, 3 of 5 steps: the game check
  knows official content (`games/official.rs`); the game file, and Launch through SKSE's loader when a mod brings it (`[start] through`),
  followed on by the game it starts; the plugin list per profile (`plugin_files.rs`, the Plugins view, `[[plugin]]` in `Load order.toml`).
  Tried with the real game: SKSE in it, its end noticed, the profile's plugins read in their order, its own files unchanged.
- **Known of the plugin list:** Creations the user got in the game later than `Skyrim.ccc` lists them would count as foreign files; what a
  tool or the game changes in `Plugins.txt` during a run isn't taken over yet (step 5, LOOT).
- **Asked for on 2026-12-25, right after the plugin list and before the archives:** install many different mods of each supported game
  (Skyrim, Cyberpunk 2077, Crimson Desert, The Witcher) from Nexus Mods in a test library, never the real one; compare where their files
  went with what their pages and requirements say. Also together: mods that clash (who wins, shown and in the game), mods that need
  another (missing, off, in the wrong order), compatibility patches (last, and with one of their mods missing; chosen in an installer),
  and a whole list with mods turned off, updated, removed and undone. Repair the general rule behind each failure, with a test; report per game what
  worked, what was repaired and what is open. Then steps 4 and 5, then a review of the branch. No merge or release without the user.
- **The mod round, so far:** the sample is chosen from Nexus's most endorsed mods and, for Skyrim, from large collections (real mod
  lists), as the user asked. Nexus tells what is in each archive without a download (`modFileContents`), so the rules are first tried on
  the lists (test `real_mods` in `library/check.rs`, `STROMA_PLUGIN`, `STROMA_ARCHIVES`), then on downloads. One request at a time: two
  at once were refused (429). Skyrim: of 1,003 archives without an installer 968 are right, 6 partly, 29 not, nearly all of those tools
  and source code. Repaired for it: an archive that starts in Data goes there whole (`inside`), files beside the exe (`top-files`),
  mod managers' leftovers. The lists of the other three games are collected, not yet looked at.
- **Next:** those lists for all four games, what they show repaired, then downloads, clashes, requirements and patches.
- **Waits for the user:** what an install does about required mods that are missing (#90, `needs-user`); until then the recommended way
  is built: asked once before the install, in one list.
- **That question, checked after building (ux-pass):** one and three missing mods, one off, keyboard only, unticking, Escape, an
  installer in between, a download cut in the middle and Retry, the checker. Repaired: rows couldn't be ticked with the keyboard, Tab left
  the box, Enter in an installer changed a choice, a retried mod would come in after the one that needs it. Not tried: a free account.
- **The Plugins view, checked after building (ux-pass):** 304 plugins, keyboard only, Escape in a drag, menus on every kind of row, a
  damaged plugin, undo, the empty list, the checker: no fault of its own.
- **Not tried for Skyrim:** its main menu and playing, an SKSE that doesn't fit the game's version, ENB, the Plugins view when
  the plugins can't be read.
- **Read back:** the audit, its handover and the full test report were `HANDOFF.md` and `LIVE-TESTS.md`, taken out before the merge;
  `git show e2f425b:LIVE-TESTS.md` (or `:HANDOFF.md`) shows them.
- **Known and open:** four small accessibility findings (contrast, roles); a download cut off by a crash is kept and used, but
  nothing shows it; a mod restored from the Recycle Bin comes back at the bottom of the list and off.
- **Not tested:** something larger than the Recycle Bin with the bin on; Narrator by ear; 150 % display scale; a drive pulled out; a start
  slower than ten seconds, a game with a launcher of its own, a save made in the game, Own Settings' first start.
- **Left as it was found:** "Mods Outside Stroma" is on again for The Witcher 1 after the tests. No test copy is running.

## The user's decisions on the UX audit (2026-12-23), all built

- Deleting: to the Recycle Bin, the old one only after the new one is in place, a question only when something is really lost.
- Clean Up Unused Mods: a tick deletes. A new mod is on in the profile it was installed from, off in the others (a setting changes that).
- Order: dragging stays, several at once. Undo: the last 50 changes of a profile until Stroma closes; not in the Edit menu.
- Keys and names as VS Code's, one name for each action. While dragging: the line, rows don't move apart. A refused drop says why.
- The title bar's box: mods by default, `>` for commands. Explorer: one click previews, a double click keeps the tab.
- A mod's files: all that VS Code's Explorer has, a flag on a changed mod, a notice before an update goes over it.
- A drop at a place with a free account: remembered until the file comes, at most until Stroma closes. Updates never by themselves (#46).
- Decided without the user, to confirm: an ignored conflict (#84) is one file between two mods, per profile, none by default.
- Left out, to ask about first: undo of changes to a mod's files and in Fix Files; renaming, cut and paste in Fix Files; Ctrl+drag to copy;
  an `.exe` dropped on Tools; logs of mods and tools in Game Output.

## 2026-12-25

- The seven small faults repaired, at the user's word, with tests for five of them; the drag's words and the notification's line break were only
  tried in the running program.
- Live tests on the user's screen: archives and files dragged and pasted from Windows, Maximize with a real pointer. One small new fault (4).
- With the Recycle Bin on for a few minutes: deleting, restoring, something larger than it. One small new fault (7). The bin is off again.
- With the Nexus Mods account: updates, versions, pages, pause and resume, links from the website. Two small new faults (5, 6).
- On the invisible desktop: a game dragged onto another library, 2.1 GB copied into a mod, High Contrast, the parity checks again.

## 2026-12-24

- Live tests run again on the new builds, with programs that see the mods, and with The Witcher 1 started three times.
- Interface tests 327 of 327; core 362 passed, 12 ignored.
- The project's working rules went into `CLAUDE.md` (from the audit's handover).
