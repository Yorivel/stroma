# Development log

Where the work is, so that it can be picked up without looking back. Newest first; "Where things stand" is rewritten each time.
What users get is in `CHANGELOG.md`, the plan and decisions waiting for the user are the GitHub issues.

## Where things stand (2026-12-25)

- **Branch `claude/kind-hopper-9t1a1w`,** on top of 0.50.0: the UX audit, phases 1 to 6, built. Not merged, no pull request, no
  release: each waits for the user's word. Another agent builds on this branch (`HANDOFF.md`); the live tests on Windows only report.
- **Last done:** the live tests, all in `LIVE-TESTS.md`. The code tested is `a1b130f`; later commits are documents only.
- **Next:** the seven small faults below, for the agent that builds, then the user's word on merging. Tests that are left are in
  "Still open" in `LIVE-TESTS.md`; none of them needs to hold up the branch.
- **After this branch is merged:** support for Skyrim Special Edition, approved by the user. Nothing of it is in this repository yet.
- **Faults found and not fixed yet,** all small, for the agent that builds:
  1. The mod list deletes a mod while its game runs; the mod's own window doesn't allow it.
  2. Ctrl+P first shows the files of the game that was open before.
  3. New File... in a mod's window opens another file when no text file was open there yet.
  4. A text file or folder held over the mod list is refused with "From another game".
  5. Choose Nexus Page says "No matching mods" while the catalogue is read for the first time.
  6. A long path runs out of a notification.
  7. Something larger than the Recycle Bin is asked about twice, by Windows and by Stroma.
- **Left as it was found:** "Mods Outside Stroma" is on again for The Witcher 1 after the tests. No test copy is running.

## 2026-12-25

- Live tests on the user's screen: archives and files dragged and pasted from Windows, Maximize with a real pointer. One small new fault (4).
- With the Recycle Bin on for a few minutes: deleting, restoring, something larger than it. One small new fault (7). The bin is off again.
- With the Nexus Mods account: updates, versions, pages, pause and resume, links from the website. Two small new faults (5, 6).
- On the invisible desktop: a game dragged onto another library, 2.1 GB copied into a mod, High Contrast, the parity checks again.

## 2026-12-24

- Live tests run again on the new builds, with programs that see the mods, and with The Witcher 1 started three times.
- Interface tests 327 of 327; core 362 passed, 12 ignored.
- The project's working rules went into `CLAUDE.md` (part B of `HANDOFF.md`).
