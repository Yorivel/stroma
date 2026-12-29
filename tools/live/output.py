"""Game Output's page in the Mod view (#130), on a desktop nobody sees, with the test library of The Witcher 3.

    python tools/live/output.py [Stroma.exe] [folder]      # without: the debug build, `testing/runs/output`

Its row opens a page like a mod's, which the arrows leave and come back to; a text of it opens in a tab, is changed and saved,
and goes on in the mod its file is made into. Ends with 1 when something is another way.
"""
import sys
import time
from pathlib import Path

from gestures import opened, prepared
from live import ROOT, RUNS, Live, on_hidden_desktop

wrong = []
TITLE = "document.querySelector('[data-part=secondary] h1')?.innerText ?? null"
FILES = "[...document.querySelectorAll('[data-part=secondary] .mod-view [role=treeitem]')]"
TEXT = "[...document.querySelectorAll('main .monaco-editor .view-line')].some(e => e.getClientRects().length && e.innerText.includes('first'))"
ROW = "[...document.querySelectorAll('main [role=treeitem]')].findLast(e => e.innerText.includes('Game Output'))"


def check(what: str, good, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({shown})', flush=True)
    if not good:
        wrong.append(what)


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    to = RUNS / (sys.argv[2] if len(sys.argv) > 2 else 'output')
    on_hidden_desktop(200)
    data = prepared(to)
    output = to / 'lib' / 'The Witcher 3' / 'Game Output'
    (output / 'a test').mkdir(parents=True, exist_ok=True)
    note = output / 'a test' / 'note.txt'
    note.write_text('first line\n', encoding='utf-8')
    (output / 'a test' / 'other.bin').write_bytes(b'\0\1')
    stroma = Live(exe, data)
    try:
        w = opened(stroma)
        page = w.page
        page.js("window.__errors = []; addEventListener('error', e => __errors.push(String(e.error?.stack ?? e.message)))")

        def look(name: str) -> None:
            page.capture().save(to / f'{name}.png')
            if errors := page.js('__errors.splice(0)'):
                check(f'{name}: no error', False, errors)

        def until(expression: str, seconds: float = 8):
            end = time.time() + seconds
            while not (found := page.js(expression)) and time.time() < end:
                time.sleep(0.05)
            return found

        def file(name: str) -> list:
            return w.at(f'{FILES}.find(e => e.innerText.trim().startsWith({name!r}))')[:2]

        w.base('list')
        page.keys('End', settle=0.4)
        check('its row is the last', page.js(f'!!{ROW}'))
        check('selecting it opens nothing', w.state()['right'] is None)
        w.twice(*w.at(ROW)[:2])
        check('a double click opens its page', until(f"({TITLE}) === 'Game Output'"), page.js(TITLE))
        check('its files are listed', until(f'{FILES}.length >= 3'), page.js(f'{FILES}.map(e => e.innerText)'))
        s = w.state()
        check('the list stays, with the keyboard', s['focus'] == 'editor' and page.js(f'!!{ROW}'), s)
        look('1-page')
        page.keys('Up', settle=0.8)
        check('the arrows go on to a mod', page.js(TITLE) not in (None, 'Game Output'), page.js(TITLE))
        page.keys('Down', settle=0.8)
        check('and back to it', page.js(TITLE) == 'Game Output', page.js(TITLE))
        until(f'{FILES}.length >= 3')

        w.twice(*file('note.txt'))
        check('its text opens in a tab', until(TEXT, 30) and ':output:' in w.state()['tab'], w.state()['tab'])
        page.keys('End', settle=0.2)
        page.send('Input.insertText', text=' and more')
        time.sleep(0.4)
        look('2-text')
        page.keys('Ctrl+S', settle=1)
        check('saved where it is', note.read_text(encoding='utf-8').startswith('first line and more'), note.read_text(encoding='utf-8'))

        page.click(*file('note.txt'), right=True, settle=0.4)
        menu = page.js("[...document.querySelectorAll('[role=menuitem]')].map(e => e.innerText.split('\\n')[0].trim()).join(' | ')")
        check('its menu: Open, and where it can go', menu.startswith('Open') and 'Create Mod from Files...' in menu, menu)
        page.click(*w.at("[...document.querySelectorAll('[role=menuitem]')].find(e => e.innerText.startsWith('Create Mod'))")[:2], settle=0.6)
        page.send('Input.insertText', text='Made of Output')
        time.sleep(0.3)
        page.keys('Enter', settle=2.5)
        moved = to / 'lib' / 'The Witcher 3' / 'Mods' / 'Made of Output'
        check('the file is in the mod', [p.name for p in moved.rglob('note.txt')] == ['note.txt'] and not note.exists())
        check('its tab goes on there', 'Made of Output' in w.state()['tab'], w.state()['tab'])
        look('3-made')
    finally:
        print(stroma.close())
    print('GOOD' if not wrong else f'{len(wrong)} WRONG: {wrong}', flush=True)
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
