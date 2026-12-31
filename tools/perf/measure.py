"""Stroma's performance numbers (docs/PERFORMANCE.md): start-up, memory and frame times of a release build.

    python tools/perf/measure.py [Stroma.exe]           prints the numbers and checks them against BUDGET
    python tools/perf/measure.py [Stroma.exe] --show    opens the same library on the screen, to try by hand

Without a program it takes the release build here (`npx tauri build --no-bundle`). It runs on a desktop nobody sees, on a library of its
own in the user's temporary folder: a made-up game and a profile of 600 entries (30 separators, 570 mods with empty folders). The
user's own library, mouse and keyboard are never touched: everything is driven through DevTools.

Not in `testing/`, as other tests: a real Stroma has its data on Windows' own drive. The page waits for WebView2 to open its storage
there, and with the repo on a hard disk a start took twice as long (#163).

- Start-up: five launches; from starting the process to the window with the mod list in it, as the window waits until it is
  drawn (the first run is cold, the budget uses the median of the others).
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
import tempfile
import time
from pathlib import Path

import psutil

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools' / 'live'))
from live import made_library, made_steam, on_hidden_desktop, started  # noqa: E402
from parity import Page  # noqa: E402

EXE = next((Path(a).resolve() for a in sys.argv[1:] if a.endswith('.exe')), ROOT / 'src-tauri' / 'target' / 'release' / 'stroma.exe')
OUT, PORT, LIBRARY = Path(tempfile.gettempdir()) / 'stroma-perf', 9335, 'fe1f00d0600e47a0b0c1d2e3f4a5b6c7'

# What we keep under: the first measurements (2026-11-15) with headroom. What was measured last is in docs/PERFORMANCE.md.
BUDGET = {
    'start: window with the mod list (ms)': 800,
    'memory: private (MB)': 400,
    'memory: JS heap growth over three rounds (MB)': 2,
    'memory: element growth over three rounds': 0,
    'frames: slowest (ms)': 25,
}


def set_up_library() -> None:
    """The library and the user data, made anew: a game without files, and its profile of 600 entries."""
    shutil.rmtree(OUT, ignore_errors=True)
    game = made_steam(OUT / 'steam', 'Skyrim Special Edition', 489830, 'SkyrimSE.exe')
    (game / 'Data').mkdir()
    setup = made_library(OUT, 'Skyrim Special Edition', 489830, game, LIBRARY)
    entries = []
    for number in range(570):
        if number % 19 == 0:
            entries.append(f'[[entry]]\nseparator = "Group {number // 19 + 1:02}"\n')
        name = f'Perf Mod {number + 1:03}'
        (setup / 'Mods' / name).mkdir()
        entries.append(f'[[entry]]\nmod = "{name}"\nenabled = {"true" if number % 3 else "false"}\n')
    (setup / 'Profiles/Default/Load order.toml').write_text('\n'.join(entries), encoding='utf-8')


def environment(**more: str) -> dict[str, str]:
    """This library and the made-up Steam for the Stroma started, so it can't find the user's own."""
    return os.environ | {'STROMA_USER_DATA': str(OUT / 'user'), 'STROMA_STEAM': str(OUT / 'steam'),
                         'WEBVIEW2_USER_DATA_FOLDER': str(OUT / 'webview')} | more


def launch():
    env = environment(WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f'--remote-debugging-port={PORT} '
                      '--disable-features=CalculateNativeWinOcclusion --disable-renderer-backgrounding '
                      '--disable-background-timer-throttling')
    t0 = time.perf_counter()
    # (the hidden desktop's programs run below normal priority, which a user's Stroma doesn't)
    proc = subprocess.Popen([str(EXE)], cwd=EXE.parent, env=env, creationflags=subprocess.NORMAL_PRIORITY_CLASS)
    started(proc.pid)
    return proc, t0


def wait_until(test, limit=15.0, step=0.01):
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
    wait_until(lambda: window_shown(proc.pid))
    page = Page(PORT)
    listed = wait_until(lambda: page.js("document.querySelectorAll('main .monaco-list-row').length > 0"))
    return proc, page, round((listed - t0) * 1000)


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
    x, y = page.centre('main .monaco-list')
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
    page.click(*page.centre('main .monaco-list-row', 1), settle=0.2)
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
    if '--show' in sys.argv:
        set_up_library()
        subprocess.Popen([str(EXE)], cwd=EXE.parent, env=environment())
        return
    on_hidden_desktop(240, before=set_up_library)
    results = {}
    starts = []
    for _ in range(5):
        proc, _, took = start_once()
        starts.append(took)
        stop(proc)
    results['start: cold run (ms)'] = starts[0]
    results['start: window with the mod list (ms)'] = statistics.median(starts[1:])

    proc, page, _ = start_once()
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
        shutil.rmtree(OUT, ignore_errors=True)

    print(json.dumps(results, indent=1))
    over = [k for k, limit in BUDGET.items() if limit is not None and results[k] > limit]
    if over:
        print('OVER BUDGET:', ', '.join(over))
        sys.exit(1)
    print('within budget')


if __name__ == '__main__':
    main()
