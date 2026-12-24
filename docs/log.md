# Development log

Where the work is, so that it can be picked up without looking back. Newest first; "Where things stand" is rewritten each time.
What users get is in `CHANGELOG.md`, the plan and decisions waiting for the user are the GitHub issues.

## Where things stand (2026-12-25)

- **Branch `claude/kind-hopper-9t1a1w`,** on top of 0.50.0: the UX audit, phases 1 to 6, built. Not merged, no pull request, no
  release: each waits for the user's word. Another agent builds on this branch (`HANDOFF.md`); the live tests on Windows only report.
- **Last done:** the live tests, all in `LIVE-TESTS.md`. The code tested is `a1b130f`; later commits are documents only.
- **Next:** archives and files dragged from Windows, and Maximize with a real pointer, on the user's screen. Asked, not answered yet.
- **After that, one at a time, each with the user's OK:** the tests with the Recycle Bin on, then the ones that use the Nexus account.
  The whole list is "Still open" in `LIVE-TESTS.md`.
- **Faults found and not fixed yet,** all small, for the agent that builds:
  1. The mod list deletes a mod while its game runs; the mod's own window doesn't allow it.
  2. Ctrl+P first shows the files of the game that was open before.
  3. New File... in a mod's window opens another file when no text file was open there yet.
- **Left as it was found:** "Mods Outside Stroma" is on again for The Witcher 1 after the tests. No test copy is running.

## 2026-12-24

- Live tests run again on the new builds, with programs that see the mods, and with The Witcher 1 started three times.
- Interface tests 327 of 327; core 362 passed, 12 ignored.
- The project's working rules went into `CLAUDE.md` (part B of `HANDOFF.md`).
