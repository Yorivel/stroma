"""A mod's page beside the list (#130), on a desktop nobody sees, with the test library of The Witcher 3.

    python tools/live/page.py [Stroma.exe] [folder]      # without: the debug build, `testing/runs/page`

Opened by a double click and by Enter; the list, its place and the keyboard stay; it follows the arrows; large and back; its
notes; a narrow window; the columns that give way. Pictures in the folder. Ends with 1 when something is another way.
"""
import sys
import time
from pathlib import Path

from gestures import LIST, opened, prepared
from live import ROOT, RUNS, Live, on_hidden_desktop

wrong = []
NAME = "document.querySelector('.mod-view h1')?.innerText ?? null"
HEADS = "[...document.querySelectorAll('main .mod-table [role=columnheader], main .mod-table .header .cell')].map(e => e.innerText.trim()).filter(Boolean)"


def check(what: str, good, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({shown})', flush=True)
    if not good:
        wrong.append(what)


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    to = RUNS / (sys.argv[2] if len(sys.argv) > 2 else 'page')
    on_hidden_desktop(150)
    stroma = Live(exe, prepared(to))
    try:
        w = opened(stroma)
        page = w.page
        page.js("window.__errors = []; addEventListener('error', e => __errors.push(String(e.error?.stack ?? e.message)))")

        def size(width: int, height: int) -> None:
            page.send('Emulation.setDeviceMetricsOverride', width=width, height=height, deviceScaleFactor=1, mobile=False)
            time.sleep(0.4)

        def mod(name: str) -> list:
            return w.at(f"{LIST}.find(e => e.dataset.name.startsWith('{name}'))")[:2]

        def look(name: str) -> None:
            page.capture().save(to / f'{name}.png')
            if errors := page.js('__errors.splice(0)'):
                check(f'{name}: no error', False, errors)

        def until(expression: str, seconds: float = 4):
            end = time.time() + seconds
            while not (found := page.js(expression)) and time.time() < end:
                time.sleep(0.05)
            return found

        # a double click
        w.base('list')
        heads = page.js(HEADS)
        before = w.state()
        w.twice(*mod('Better NPC Fur'))
        until(NAME)
        time.sleep(0.6)
        s = w.state()
        check('the page shows the mod', (page.js(NAME) or '').startswith('Better NPC Fur'), page.js(NAME))
        check('nothing lies over the list', s['over'] is None, s['over'])
        check('the list keeps its place', s['scroll'] == before['scroll'], (before['scroll'], s['scroll']))
        check('the tab stays', s['tab'] == before['tab'])
        check('the keyboard stays in the list', s['focus'] == 'editor', s['focus'])
        width = page.js("document.querySelector('[data-part=secondary]').getBoundingClientRect().width")
        check('it is 420 wide at 1600', abs(width - 420) < 12, width)
        check('Notes gave way, Priority not', 'Notes' in heads and 'Notes' not in page.js(HEADS) and any(h.startswith('Prior') for h in page.js(HEADS)), page.js(HEADS))
        look('1-double-click')

        # the arrows go on, the page follows
        was = page.js(NAME)
        page.keys('Down', settle=0.7)
        check('the page follows the arrows', page.js(NAME) not in (was, None), page.js(NAME))
        page.keys('Up', settle=0.7)
        check('and back', page.js(NAME) == was, page.js(NAME))

        # Enter, with the page closed before
        w.base('list')
        check('no page', w.state()['right'] is None)
        page.click(*mod('New Clouds'), settle=0.3)
        check('one click opens nothing', w.state()['right'] is None)
        page.keys('Enter', settle=0.8)
        check('Enter opens it', page.js(NAME) == 'New Clouds', page.js(NAME))
        check('the keyboard still in the list', w.state()['focus'] == 'editor', w.state()['focus'])

        # large and back
        w.base('list')
        page.click(*mod('New Clouds'), settle=0.3)
        page.keys('Ctrl+Enter', settle=0.9)
        steps = page.js("document.querySelector('.steps')?.innerText.trim() ?? null")
        check('Ctrl+Enter opens it large', bool(steps) and not page.js("!!document.querySelector('main [role=tree]')?.checkVisibility()"), steps)
        look('2-large')
        was = page.js(NAME)
        page.keys('Alt+Down', settle=0.8)
        check('Alt+Down goes to the next', page.js(NAME) not in (was, None), page.js(NAME))
        here = page.js(NAME)
        page.keys('Escape', settle=0.8)
        s = w.state()
        check('Escape goes back to the list', s['right'] is None and page.js("!!document.querySelector('main [role=tree]')?.checkVisibility()"), s['right'])
        check('at the mod that was shown', s['row'] == here[:50], (s['row'], here))
        page.keys('Ctrl+Enter', settle=0.9)
        for _ in range(25):  # (far out of sight)
            page.keys('Alt+Down', settle=0.15)
        time.sleep(0.6)
        far = page.js(NAME)
        page.keys('Escape', settle=0.8)
        s = w.state()
        seen = page.js("(e => { if (!e) return false; const r = e.getBoundingClientRect(); return r.top > 130 && r.bottom < 870; })(document.querySelector('main [role=treeitem].focused'))")
        check('25 mods further too, in sight', s['row'] == far[:50] and seen, (s['row'], far, seen))
        here = far
        check('with the keyboard', s['focus'] == 'editor', s['focus'])

        # made large by its button: Escape makes it small again
        page.keys('Enter', settle=0.8)
        w.click_on('[data-part=secondary] button[aria-label^="Maximize "]', 0.6)
        page.keys('Escape', settle=0.8)
        check('Escape after the button leaves it beside', page.js(NAME) == here and page.js("!!document.querySelector('main [role=tree]')?.checkVisibility()"), page.js(NAME))

        # Edit Notes, typed, and the next mod
        w.base('list')
        page.click(*mod('New Clouds'), right=True, settle=0.4)
        entry = page.js("""(e => { if (!e) return null; const r = e.getBoundingClientRect(); return [r.left + 20, r.top + r.height / 2]; })
            ([...document.querySelectorAll('[role=menuitem]')].find(e => e.innerText.trim().startsWith('Edit Notes')))""")
        page.click(*entry, settle=0.9)
        check('Edit Notes puts the keyboard in them', page.js("document.activeElement?.matches('.mod-view textarea')"))
        page.send('Input.insertText', text='typed by a test')
        page.click(*mod('No Lingering'), settle=1.2)
        page.click(*mod('New Clouds'), settle=0.3)
        page.keys('Enter', settle=0.8)
        kept = page.js("window.__TAURI_INTERNALS__.invoke('games').then(g => window.__TAURI_INTERNALS__.invoke('game_view', { game: g[0].id })).then(v => v.entries.find(e => e.name === 'New Clouds').notes ?? null)")
        check('the notes are kept when another mod is picked', kept == 'typed by a test', kept)

        # room
        size(1280, 720)
        w.base('list')
        page.click(*mod('New Clouds'), settle=0.3)
        page.keys('Enter', settle=0.8)
        width = page.js("document.querySelector('[data-part=secondary]').getBoundingClientRect().width")
        check('300 wide at 1280', abs(width - 300) < 12, width)
        check('no Notes and no Priority at 1280', not any(h.startswith(('Notes', 'Prior')) for h in page.js(HEADS)), page.js(HEADS))
        look('3-1280')
        size(960, 600)
        w.base('list')
        page.click(*mod('New Clouds'), settle=0.3)
        page.keys('Enter', settle=0.9)
        check('large by itself at 960', page.js("!!document.querySelector('.steps')"))
        look('4-960')
        page.keys('Escape', settle=0.8)
        check('and back with Escape', w.state()['right'] is None and w.state()['focus'] == 'editor', w.state())
        size(1600, 900)
        w.base('list')
        check('the columns are back', page.js(HEADS) == heads, page.js(HEADS))
        look('5-as-before')
    finally:
        print(stroma.close())
    print('GOOD' if not wrong else f'{len(wrong)} WRONG: {wrong}')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
