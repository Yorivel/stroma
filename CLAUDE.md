# Stroma: working rules

- The user's design philosophy for every project applies in full. Its form for this project is "How a feature behaves" in
  `CONTRIBUTING.md`: read it before building anything.
- The model is VS Code, and following it is imperative. Where it has nothing like it: what Windows does. Differences and
  their reasons go into `docs/VSCODE-PARITY.md`.
- Protect the VFS, the files, the profiles, the plugins, and above all the saves.
- Commits, changelog, docs and checks as in `CONTRIBUTING.md`.
- Nothing risky on the user's real setup.
- Live tests (a window, an update, a game): `tools/live/README.md`. All they need or write goes into `testing/` (not committed),
  never on a drive's root or in a session's temporary folder; new test tools go into `tools/live/`.
- On the released 0.50.0 with Crimson Desert, never use Own Saves > "Move Them into the Shared Saves": it can delete those
  saves for good.
