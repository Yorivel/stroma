"""A download's page in the Mod view, and collections (#130), on a desktop nobody sees, with the test library of The Witcher 3.

    python tools/live/download.py [Stroma.exe] [folder]      # without: the debug build, `testing/runs/download`

One click only looks: nothing opens and the list keeps its width. A double click and Enter open the page: the mod's own, at
Nexus Mods, where it is installed. It follows the arrows, and Go Back leads back. A collection opens in a tab on a double click.
Pictures in the folder. Ends with 1 when something is another way.
"""
import sys
import time
from pathlib import Path

from gestures import SIDE, opened, prepared
from live import ROOT, RUNS, Live, on_hidden_desktop

wrong = []
TITLE = "document.querySelector('[data-part=secondary] h1')?.innerText ?? null"
TAB = "document.querySelector('[data-part=secondary] .mod-view .navbar .checked')?.innerText ?? null"
VIEWS = "[...document.querySelectorAll('[data-part=secondary] .tab')].filter(t => !t.closest('.mod-view')).map(t => t.innerText)"
NAMES = f"{SIDE}.map(e => [e.ariaLabel, !!e.querySelector('.manage')])"


def check(what: str, good, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({shown})', flush=True)
    if not good:
        wrong.append(what)


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    to = RUNS / (sys.argv[2] if len(sys.argv) > 2 else 'download')
    on_hidden_desktop(200)
    stroma = Live(exe, prepared(to))
    try:
        w = opened(stroma)
        page = w.page
        page.js("window.__errors = []; addEventListener('error', e => __errors.push(String(e.error?.stack ?? e.message)))")
        page.send('Emulation.setDeviceMetricsOverride', width=1600, height=900, deviceScaleFactor=1, mobile=False)

        def look(name: str) -> None:
            page.capture().save(to / f'{name}.png')
            if errors := page.js('__errors.splice(0)'):
                check(f'{name}: no error', False, errors)

        def until(expression: str, seconds: float = 8):
            end = time.time() + seconds
            while not (found := page.js(expression)) and time.time() < end:
                time.sleep(0.05)
            return found

        def row(name: str) -> list:
            find = f'{SIDE}.find(e => e.ariaLabel === {name!r})'
            page.js(f"{find}?.scrollIntoView({{ block: 'nearest' }})")
            time.sleep(0.2)
            at = w.at(find)
            if not at:
                raise SystemExit(f'{name}: not in the view')
            return at[:2]

        w.base('downloads')
        until(f'{SIDE}.length')
        time.sleep(1)
        rows = page.js(NAMES)
        print('     ', len(rows), 'downloads in sight, installed:', sum(1 for r in rows if r[1]), flush=True)
        fresh = next((r[0] for r in rows if not r[1]), None)
        mine = next((r[0] for r in rows if r[1]), None)
        before = w.state()
        one = mine or fresh
        page.click(*row(one), settle=0.6)
        s = w.state()
        check('one click opens nothing', s['right'] is None and s['width'] == before['width'], s)
        check('it selects', one[:50] in (s['picked'] or ''), s['picked'])
        page.click(*row(one), right=True, settle=0.4)
        check('the menu starts with Open', w.state()['menu'].startswith('Open'), w.state()['menu'])
        page.keys('Escape', settle=0.3)

        if mine:
            w.twice(*row(mine))
            until(TITLE)
            time.sleep(0.6)
            check('an installed one: its mod, at Nexus Mods', (page.js(TAB) or '').lower() == 'nexus mods', (page.js(TITLE), page.js(TAB)))
            check('the tab stays', w.state()['tab'] == before['tab'])
            check('the keyboard stays in the view', w.state()['focus'] == 'sidebar', w.state()['focus'])
            look('1-installed')
        if fresh:
            w.twice(*row(fresh))
            until(f"({TITLE}) === {fresh!r}")
            time.sleep(0.6)
            check('one not installed: its page', page.js(TITLE) == fresh and page.js("!!document.querySelector('[data-part=secondary] .mod-view')"), (fresh, page.js(TITLE)))
            check('in the same view', page.js(VIEWS) == ['Mod'], page.js(VIEWS))
            look('2-not-installed')
        if fresh and mine:
            page.click(*row(mine), settle=0.8)
            check('open, it follows a click', page.js(TITLE) != fresh, page.js(TITLE))
            was = page.js(TITLE)
            page.keys('Down', settle=0.8)
            check('and the arrows', page.js(TITLE) != was, (was, page.js(TITLE)))
            w.twice(*row(fresh))
            time.sleep(0.8)
            page.js("document.querySelector('[data-part=secondary] button[aria-label=\"Go Back\"]').click()")
            time.sleep(0.8)
            check('Go Back leads to the one before', page.js(TITLE) not in (None, fresh), page.js(TITLE))
        page.send('Emulation.setDeviceMetricsOverride', width=960, height=800, deviceScaleFactor=1, mobile=False)
        time.sleep(0.5)
        if fresh:
            w.base('downloads')
            until(f'{SIDE}.length')
            w.twice(*row(fresh))
            time.sleep(1)
            check('large by itself at 960', not page.js("document.querySelector('main')?.getClientRects().length"), '')
            look('3-960')
            page.keys('Escape', settle=0.8)
            check('and Escape closes it', w.state()['right'] is None, w.state()['right'])
        page.send('Emulation.setDeviceMetricsOverride', width=1600, height=900, deviceScaleFactor=1, mobile=False)

        w.base('collections')
        if until(f'!!{SIDE}.find(e => e.ariaLabel)', 25):
            first = page.js(f'{SIDE}.find(e => e.ariaLabel).ariaLabel')
            tabs = w.state()['tabs']
            page.click(*row(first), settle=1)
            check('a click on a collection opens nothing', w.state()['tabs'] == tabs and w.state()['tab'] == before['tab'], w.state())
            page.keys('Enter', settle=1.5)
            check('Enter opens it in a tab', w.state()['tabs'] == tabs + 1 and w.state()['tab'] != before['tab'], w.state())
        else:
            look('4-no-collections')
            print('      no collections came: not tried', flush=True)
    finally:
        print(stroma.close())
    print('GOOD' if not wrong else f'{len(wrong)} WRONG: {wrong}', flush=True)
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
