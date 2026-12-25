# Development log

Where the work is, so that it can be picked up without looking back. Newest first; "Where things stand" is rewritten each time.
What users get is in `CHANGELOG.md`, the plan and decisions waiting for the user are the GitHub issues.

## Where things stand (2026-12-25)

- **Branch `claude/kind-hopper-9t1a1w`,** on top of 0.50.0: the UX audit, phases 1 to 6, built and tested on Windows. Pushed. Not merged,
  no pull request, no release: each waits for the user's word.
- **Last done:** the seven small faults the live tests found are repaired, a commit each (`1a0f828` to `9f7aa8b`), and tried in the running
  program: "The seven small failures, repaired" in `LIVE-TESTS.md`.
- **Next:** the user's word on merging. Known and open: four small accessibility findings
  (contrast, roles). Tests that are left are in "Still open" in `LIVE-TESTS.md`; none of them
  needs to hold up the branch.
- **One part not tried:** something larger than the Recycle Bin with the bin turned on (it is off on this PC; the user's setting).
- **After this branch is merged:** support for Skyrim Special Edition, approved by the user. Nothing of it is in this repository yet.
- **Left as it was found:** "Mods Outside Stroma" is on again for The Witcher 1 after the tests. No test copy is running.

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
- The project's working rules went into `CLAUDE.md` (part B of `HANDOFF.md`).
