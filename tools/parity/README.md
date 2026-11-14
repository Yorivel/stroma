# Parity tool

Compares Stroma with VS Code live (issue #15). Interface work starts by comparing VS Code's source and both
windows driven live, and checks live again after (CONTRIBUTING.md, "Matching VS Code"); this tool makes that quick
and repeatable.

## Setup

- Python 3 with Pillow and websocket-client (`python -m pip install pillow websocket-client`).
- Stroma started with its webview's DevTools port, so checks can read its elements and CSS:
  `npm run dev:parity` (the usual `tauri dev`, with WebView2's `--remote-debugging-port=9333`).
- VS Code open as you normally use it. Checks drive it from outside only (it is your editor): don't type in it while a
  check runs, and every check puts it back as it found it.

## In the background (preferred)

Checks that only need what the page draws drive both apps through their DevTools ports, never the user's mouse,
keyboard or screen, so the PC stays usable while they run:

- Stroma: `npm run dev:parity` (its webview keeps rendering while hidden).
- VS Code: a private sandbox instance, `CodeSandbox().start()`: its own profile in `%LOCALAPPDATA%\stroma-parity`
  with the user's settings and keybindings copied in (so it looks as theirs does), pushed behind other windows. The
  user's own VS Code is never touched. It starts without the `ELECTRON_*` / `VSCODE_*` variables a shell inside VS Code
  inherits. It carries one extension of ours, `sandbox-extension/` (views VS Code only shows through extensions,
  such as a tree with checkboxes), installed into its own extensions folder at start.
- `Page`: `move()`, `click()`, `drag()`, `native_drag()` (VS Code's HTML5 drags, through DevTools' drag interception), `keys()`, `capture()` (rendered by the page), `pointer()` (the CSS cursor the
  page asks for: it decides the shape in both apps), `box()`, `style()`, `js()`, `stripes()`.

Only Windows' own parts (window buttons, the window menu) need the real screen and input (`App`, `InputLock`).

## Running a check

```
python tools/parity/checks/menus.py
```

Each check locks your keyboard and mouse while it drives the windows (at most 55 s, always released), prints what it
measured next to VS Code's numbers, and writes side-by-side captures to `tools/parity/out/` (not committed).

## Writing a check

`parity.py` has the pieces; a check is a short script that uses them:

- `App('Code')` / `Stroma()`: a window; `front()`, `move()`, `click()`, `double_click()`, `drag()`, `wheel()`,
  `grab()`, `frames()`, `pointer_at()`. Coordinates are window-relative from the window's outer corner.
- `Stroma` also reads its page: `box(selector)`, `centre(selector)`, `style(selector, 'prop', ...)`, `js(...)`,
  `stripes(...)` (a test pattern under floating parts, injected without code changes).
- `keys('Ctrl+Shift+P')`, `type_text()`, `pointer()` (a system name, or `custom:<fingerprint>` of the picture, so
  two apps' custom pointers compare), `InputLock()`.
- Comparing: `channel_ranges()` (how much shows through a translucent surface), `edge_profile()` (border and shadow),
  `side_by_side()`, `stripes_image()` (the stripes as a PNG to open in VS Code).

What a check finds goes into `docs/VSCODE-PARITY.md`, with the source line and "checked live".
