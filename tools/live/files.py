"""How files open (#130), on a desktop nobody sees, with the test library of The Witcher 3: the Explorer, Saves & Settings.

    python tools/live/files.py [Stroma.exe] [folder]      # without: the debug build, `testing/runs/files`

One click only selects. A double click and Enter open a text in a tab; with one open the selection is followed in a preview tab,
and with a mod's page open that goes to the file's mod. Only reads: the settings may be the PC's own, so nothing is typed.
Ends with 1 when something is another way.
"""
import sys
import time
from pathlib import Path

from gestures import SIDE, opened, prepared
from live import ROOT, RUNS, Live, on_hidden_desktop

wrong = []
TEXTS = r"/\.(ini|xml|txt|settings|csv|json)$/i"
ROWS = f"{SIDE}.map(e => [e.querySelector('.label, .name')?.innerText ?? e.innerText.split('\\n')[0], e.ariaLevel, e.ariaExpanded])"
FILES = f"{SIDE}.filter(e => {TEXTS}.test((e.querySelector('.label, .name')?.innerText ?? e.innerText.split('\\n')[0]).trim()))"
EDITOR = "[...document.querySelectorAll('main .monaco-editor .view-line')].some(e => e.getClientRects().length && e.innerText.trim())"


def check(what: str, good, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({shown})', flush=True)
    if not good:
        wrong.append(what)


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    to = RUNS / (sys.argv[2] if len(sys.argv) > 2 else 'files')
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

        def file(at: int) -> list:
            page.js(f"{FILES}[{at}]?.scrollIntoView({{ block: 'nearest' }})")
            time.sleep(0.2)
            return w.at(f'{FILES}[{at}]')[:2]

        w.base('explorer')
        until(f'{SIDE}.length')
        page.js("document.querySelector('[data-part=sidebar] button[aria-label^=\"Expand\"]')?.click()")
        got = until(f'{FILES}.length > 1', 20)
        look('1-explorer')
        if got:
            before = w.state()
            page.click(*file(0), settle=0.8)
            s = w.state()
            check('Explorer: a click opens nothing', s['tabs'] == before['tabs'] and s['tab'] == before['tab'], s)
            w.twice(*file(0))
            since = time.time()
            shown = until(EDITOR, 30)
            print(f'      its text showed after {time.time() - since:.1f} s', flush=True)
            check('a double click opens the text', shown and w.state()['tabs'] == before['tabs'] + 1, w.state())
            first = w.state()['tab']
            look('2-text')
            page.click(*file(1), settle=1)
            s = w.state()
            check('with one open, a click shows the next', s['tab'] != first and s['tabs'] == before['tabs'] + 2, s)
            check('the keyboard stays in the tree', s['focus'] == 'sidebar', s['focus'])
        else:
            check('the Explorer has text files', False, page.js(ROWS)[:20])

        w.base('saves')
        if until(f'{FILES}.length', 15):
            before = w.state()
            page.click(*file(0), settle=0.6)
            s = w.state()
            check('Saves & Settings: a click opens nothing', s['tabs'] == before['tabs'], s)
            page.click(*file(0), right=True, settle=0.4)
            check('the menu starts with Open', w.state()['menu'].startswith('Open'), w.state()['menu'])
            page.keys('Escape', settle=0.3)
            page.keys('Enter', settle=0.5)
            check('Enter opens the settings file', until(EDITOR) and w.state()['tabs'] == before['tabs'] + 1, w.state())
            look('3-settings')
        else:
            print('      no settings files here: not tried', page.js(ROWS)[:10], flush=True)
    finally:
        print(stroma.close())
    print('GOOD' if not wrong else f'{len(wrong)} WRONG: {wrong}', flush=True)
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
