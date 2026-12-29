"""Stroma's performance numbers (issue #26): start-up, memory, frame times, measured on a release build.

    npx tauri build --no-bundle          (once, or after changes)
    python tools/perf/measure.py         (prints the numbers and checks them against BUDGET)

It runs src-tauri/target/release/stroma.exe with its own WebView2 data folder (so a running dev build doesn't block
it) and a DevTools port, with user data and a library next to it set up for the run (target/release/Stroma Data,
named with STROMA_USER_DATA, and target/release/Library): the dev library's game with a "Perf" profile of 600 entries
(30 separators, 570 mods with empty folders). It never touches the dev library or the user's input: everything is
driven through DevTools.

- Start-up: five launches; from starting the process to the window showing, and to the mod list on screen (the first
  run is cold, the budget uses the median of the others).
- Memory: Stroma and its WebView2 processes after 5 s idle (private bytes, summed; WebView2's graphics process makes
  this move by tens of MB between runs), and the page's JavaScript heap and element count after each of three rounds
  of the work below: they must not grow (a leak).
- Frames: requestAnimationFrame intervals inside the page while it scrolls the list, opens and closes the command
  palette, walks the menus, types in the find box and drags the palette, each three times; per scenario the median
  of the three slowest frames (one-off hitches such as a garbage collection don't count) and of the long-frame counts
  (longer than 1.5 refresh intervals).
"""
import json
import os
import shutil
import statistics
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

import psutil

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'parity'))
from parity import Page  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
EXE = ROOT / 'src-tauri' / 'target' / 'release' / 'stroma.exe'
DATA = EXE.parent / 'Stroma Data'
LIBRARY = EXE.parent / 'Library'
DEV_LIBRARY = ROOT / 'src-tauri' / 'target' / 'debug' / 'Library'
DEV_GAMES = Path(os.environ['APPDATA']) / 'Stroma Dev' / 'User' / 'Games.toml'
PORT = 9335
WEBVIEW_DATA = Path(os.environ['LOCALAPPDATA']) / 'stroma-perf' / 'webview'

# What we keep under: the first measurements (2026-11-15, docs/PERFORMANCE.md) with headroom.
BUDGET = {
    'start: window shown (ms)': 100,  # (measured 23)
    'start: mod list on screen (ms)': 800,  # (measured 540, 600 entries)
    'memory: private (MB)': 400,  # (measured 233-316)
    'memory: JS heap growth over three rounds (MB)': 2,  # (measured 0.1)
    'memory: element growth over three rounds': 0,  # (measured 0)
    'frames: slowest (ms)': 25,  # (measured 6-18: at most three frames late at 165 Hz)
}
# (Long frames are counted, not budgeted: each letter typed in find costs one while the list keeps all its rows in the
#  page; a virtual list, as VS Code's, takes that to none: issue #31.)


def set_up_library(library=LIBRARY, use=True):
    """The release build's own library: the dev library's game, with a 600-entry "Perf" profile (in use when `use`).
    Only ever this library: its mod folders show up in every profile of the game they are in."""
    if not library.exists():
        shutil.copytree(DEV_LIBRARY, library)
        user = DATA / 'User'
        user.mkdir(parents=True, exist_ok=True)
        marker = (library / 'Library.stromalibrary').read_text(encoding='utf-8')
        lib_id = next(l.split('"')[1] for l in marker.splitlines() if l.startswith('id ='))
        (user / 'Libraries.toml').write_text(f"[[library]]\nid = \"{lib_id}\"\nlast-found = '{library}'\n",
                                             encoding='utf-8')
        shutil.copy2(DEV_GAMES, user / 'Games.toml')
    game = next(g for g in library.iterdir() if 'Crimson' in g.name)
    mods = game / 'Mods'
    lines = ['# Performance profile (tools/perf/measure.py): 600 entries.', '']
    for group in range(30):
        lines += ['[[entry]]', f'separator = "Group {group + 1:02}"', '']
        for i in range(19):
            name = f'Perf Mod {group * 19 + i + 1:03}'
            (mods / name).mkdir(parents=True, exist_ok=True)
            lines += ['[[entry]]', f'mod = "{name}"', f'enabled = {"true" if i % 3 else "false"}', '']
    (game / 'Profiles' / 'Perf').mkdir(parents=True, exist_ok=True)
    (game / 'Profiles' / 'Perf' / 'Load order.toml').write_text('\n'.join(lines), encoding='utf-8')
    state = DATA / 'User' / 'State.toml'
    if not state.exists():  # (a first start looks for libraries on every drive, and so finds the user's own)
        state.parent.mkdir(parents=True, exist_ok=True)
        state.write_text('last-version = "0.0.0"\n', encoding='utf-8')
    toml = game / 'Game.toml'
    text = toml.read_text(encoding='utf-8')
    if 'mods-outside-stroma =' not in text:  # (else Stroma's DLL goes into the real game's folder, without a question)
        text = 'mods-outside-stroma = false\n' + text
        toml.write_text(text, encoding='utf-8')
    if not use:
        return
    toml.write_text('\n'.join('profile = "Perf"' if l.startswith('profile =') else l for l in text.splitlines()) + '\n',
                    encoding='utf-8')


def launch():
    env = dict(os.environ, STROMA_USER_DATA=str(DATA), WEBVIEW2_USER_DATA_FOLDER=str(WEBVIEW_DATA),
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f'--remote-debugging-port={PORT} '
               '--disable-features=CalculateNativeWinOcclusion --disable-renderer-backgrounding '
               '--disable-background-timer-throttling')
    t0 = time.perf_counter()
    proc = subprocess.Popen([str(EXE)], cwd=EXE.parent, env=env)
    return proc, t0


def wait_until(test, limit=30.0, step=0.01):
    end = time.perf_counter() + limit
    while time.perf_counter() < end:
        try:
            if test():
                return time.perf_counter()
        except Exception:  # noqa: BLE001 (not up yet)
            pass
        time.sleep(step)
    raise TimeoutError


def window_shown(pid):
    import ctypes
    from ctypes import wintypes as wt
    user32 = ctypes.windll.user32
    found = []

    @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def each(hwnd, _):
        owner = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd) and user32.GetWindowTextLengthW(hwnd):
            found.append(hwnd)
        return True

    user32.EnumWindows(each, 0)
    return bool(found)


def stop(proc):
    for p in [proc_ for proc_ in psutil.Process(proc.pid).children(recursive=True)] + [psutil.Process(proc.pid)]:
        try:
            p.kill()
        except psutil.Error:
            pass
    proc.wait(10)
    time.sleep(1)


def start_once():
    proc, t0 = launch()
    shown = wait_until(lambda: window_shown(proc.pid))
    page = Page(PORT)
    listed = wait_until(lambda: page.js("document.querySelectorAll('.area .monaco-list-row').length > 0"))
    return proc, page, round((shown - t0) * 1000), round((listed - t0) * 1000)


def memory(proc):
    total = 0
    for p in [psutil.Process(proc.pid)] + psutil.Process(proc.pid).children(recursive=True):
        try:
            total += p.memory_info().private
        except psutil.Error:
            pass
    return round(total / 2**20)


# (each recording has its own id: a loop from an earlier recording stops itself instead of adding to this one)
SAMPLER = r"""(() => { const id = (window.__sampling = (window.__sampling || 0) + 1); const frames = window.__frames = [];
  let last = performance.now();
  const tick = (t) => { if (window.__sampling !== id) return; frames.push(t - last); last = t; requestAnimationFrame(tick); };
  requestAnimationFrame(tick); })()"""


def frames(page, work):
    page.js(SAMPLER)
    time.sleep(0.2)
    work(page)
    page.js('window.__sampling++')  # (stops the loop)
    intervals = page.js('window.__frames.slice(2)')
    base = statistics.median(intervals)
    return {'frames': len(intervals), 'refresh (ms)': round(base, 1), 'slowest (ms)': round(max(intervals), 1),
            'long (count)': sum(1 for v in intervals if v > 1.5 * base)}


def scroll(page):
    x, y = page.centre('.area .monaco-list')
    page.move(x, y, 0.1)
    for i in range(120):
        page.send('Input.dispatchMouseEvent', type='mouseWheel', x=x, y=y, deltaX=0, deltaY=100 if i < 60 else -100)
        time.sleep(1 / 60)


def palette(page):
    for _ in range(5):
        page.keys('Ctrl+Shift+P', settle=0.35)
        page.keys('Escape', settle=0.35)


def menus(page):
    page.click(*page.centre('.menubar .menu', 0), settle=0.3)
    for _ in range(8):
        page.keys('Right', settle=0.15)
    page.keys('Escape', settle=0.2)
    page.keys('Escape', settle=0.2)


def find(page):
    page.click(*page.centre('.area .monaco-list-row', 1), settle=0.2)
    page.keys('Ctrl+F', settle=0.4)
    for ch in 'perf mod 1':
        page.send('Input.insertText', text=ch)
        time.sleep(0.08)
    time.sleep(0.3)
    page.keys('Ctrl+A', settle=0.05)
    page.keys('Backspace', settle=0.3)
    page.keys('Escape', settle=0.3)


def drag_palette(page):
    page.keys('Ctrl+Shift+P', settle=0.4)
    x, y = page.centre('.quick-input-header')
    page.drag([(x, y)] + [(x + i * 6, y + i * 4) for i in range(1, 50)], step=1 / 120, settle=0.2)
    page.keys('Escape', settle=0.3)


def main():
    if not EXE.exists():
        sys.exit(f'no release build at {EXE}: npx tauri build --no-bundle')
    set_up_library()
    results = {}
    starts = []
    for _ in range(5):
        proc, page, shown, listed = start_once()
        starts.append((shown, listed))
        stop(proc)
    warm = starts[1:]
    results['start: cold run (ms)'] = starts[0]
    results['start: window shown (ms)'] = statistics.median(s[0] for s in warm)
    results['start: mod list on screen (ms)'] = statistics.median(s[1] for s in warm)

    proc, page, _, _ = start_once()
    try:
        time.sleep(5)
        results['memory: private (MB)'] = memory(proc)
        work = {'scroll the list': scroll, 'palette open / close': palette, 'menus': menus, 'find': find,
                'drag the palette': drag_palette}
        rounds = {name: [] for name in work}
        heap, nodes = [], []
        for _ in range(3):
            for name, fn in work.items():
                rounds[name].append(frames(page, fn))
            time.sleep(2)
            heap.append(page.js('performance.memory.usedJSHeapSize') / 2**20)
            nodes.append(page.js('document.getElementsByTagName("*").length'))
        per = {name: {'slowest (ms)': statistics.median(r['slowest (ms)'] for r in runs),
                      'long (count)': statistics.median(r['long (count)'] for r in runs)} for name, runs in rounds.items()}
        results['frames'] = per
        results['frames: slowest (ms)'] = max(v['slowest (ms)'] for v in per.values())
        results['frames: long (count)'] = max(v['long (count)'] for v in per.values())
        results['memory: after the work (MB)'] = memory(proc)
        results['memory: JS heap after each round (MB)'] = [round(h, 1) for h in heap]
        results['memory: JS heap growth over three rounds (MB)'] = round(heap[-1] - heap[0], 1)
        results['memory: element growth over three rounds'] = nodes[-1] - nodes[0]
    finally:
        stop(proc)

    print(json.dumps(results, indent=1))
    over = [k for k, limit in BUDGET.items() if limit is not None and results[k] > limit]
    if over:
        print('OVER BUDGET:', ', '.join(over))
        sys.exit(1)
    print('within budget')


def show():
    """Opens the release build on its 600-entry workspace, to look at it by hand (`--show`)."""
    if not EXE.exists():
        sys.exit(f'no release build at {EXE}: npx tauri build --no-bundle')
    set_up_library()
    subprocess.Popen([str(EXE)], cwd=EXE.parent, env=dict(os.environ, WEBVIEW2_USER_DATA_FOLDER=str(WEBVIEW_DATA)))


if __name__ == '__main__':
    if '--show' in sys.argv:
        show()
    else:
        main()
