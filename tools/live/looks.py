"""Pictures of the window while a mod, a download, a conflict and a collection are looked at (#130), at three widths.

    python tools/live/looks.py [Stroma.exe] [folder] [width...]     # the debug build, `testing/runs/looks`, every width

What `gestures.py` tells in words. The state of each picture is printed.
"""
import json
import sys
import time
from pathlib import Path

from gestures import LIST, SIDE, opened, prepared
from live import ROOT, RUNS, Live, on_hidden_desktop

CONFLICT = f'{SIDE}.find(e => !e.ariaExpanded)'
WIDTHS = {1280: 720, 1600: 900, 2560: 1440}


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    to = RUNS / (sys.argv[2] if len(sys.argv) > 2 else 'looks')
    on_hidden_desktop(200)
    stroma = Live(exe, prepared(to))
    try:
        w = opened(stroma)
        page = w.page
        page.js("window.__errors = []; addEventListener('error', e => __errors.push(String(e.error?.stack ?? e.message)))")

        def look(name: str) -> None:
            page.move(5, 5, 0.5)
            page.capture().save(to / f'{name}.png')
            print(name, json.dumps(w.state(), ensure_ascii=False), flush=True)
            if wrong := page.js('__errors.splice(0)'):
                print('WRONG', '\n'.join(wrong), flush=True)

        def on(row: str, twice: bool = False) -> None:
            end = time.time() + 15
            while not (at := w.at(row)) and time.time() < end:
                time.sleep(0.1)
            if not at:
                page.capture().save(to / 'wrong.png')
                raise RuntimeError(f'none here: {row}')
            w.twice(*at[:2]) if twice else page.click(*at[:2])
            time.sleep(0.6)

        mod = f"{LIST}.find(e => e.dataset.name.startsWith('Better NPC Fur'))"
        for width, height in WIDTHS.items():
            if len(sys.argv) > 3 and str(width) not in sys.argv[3:]:
                continue
            page.send('Emulation.setDeviceMetricsOverride', width=width, height=height, deviceScaleFactor=1, mobile=False)
            time.sleep(0.3)
            w.base('list')
            look(f'{width}-1-list')
            on(mod, twice=True)
            look(f'{width}-2-mod-double-click')
            w.base('downloads')
            on(f'{SIDE}[1]')
            look(f'{width}-3-download-click')
            w.click_on('[data-part=activity] [data-view-id="conflicts"]', 0.5)
            if not w.at(CONFLICT):  # (its mods are folded)
                on(f"{SIDE}.find(e => e.ariaLabel.startsWith('Better NPC Fur') || e.ariaLabel.startsWith('Witcher Native'))")
            on(CONFLICT)
            look(f'{width}-4-conflict-click')
            w.base('list')
            on(mod)
            page.keys('Ctrl+Enter', settle=0.8)
            look(f'{width}-6-mod-beside')
            w.click_on('[data-part=activity] [data-view-id="conflicts"]', 0.5)
            on(CONFLICT)
            look(f'{width}-7-conflict-with-mod-beside')
            w.base('collections')
            on(f'{SIDE}.find(e => e.ariaLabel)')
            look(f'{width}-5-collection-click')
    finally:
        print(stroma.close())
    return 0


if __name__ == '__main__':
    sys.exit(main())
