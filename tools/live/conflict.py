"""A conflict and its two mods in the list (#130), on a desktop nobody sees, with the test library of The Witcher 3.

    python tools/live/conflict.py [Stroma.exe] [folder]      # without: the debug build, `testing/runs/conflict`

From the Conflicts view and from a mod's page: what is marked, where the list goes, who wins and why, Let the Other Win and
back, Always Win Over..., and when the marks go. Pictures in the folder. Ends with 1 when something is another way.
"""
import sys
import time
from pathlib import Path

from gestures import SIDE, opened, prepared
from live import ROOT, RUNS, Live, on_hidden_desktop

wrong = []
CARD = "[...document.querySelectorAll('.mod-view [role=treeitem]')]"
MATCH = "(m => m && [...m.querySelectorAll('p b')].map(e => e.innerText))(document.querySelector('.mod-view .match'))"
MARKS = """(() => { const l = document.querySelector('main [role=tree]').parentElement.getBoundingClientRect();
    const of = c => [...document.querySelectorAll(`main [role=treeitem].${c}`)].filter(e => !e.closest('.sticky')).map(e => { const r = e.getBoundingClientRect(); return { name: e.dataset.name, seen: r.top >= l.top && r.bottom <= l.bottom }; });
    return { wins: of('wins-over'), loses: of('loses-to'), ruler: document.querySelectorAll('main .ruler span').length }; })()"""


def check(what: str, good, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({shown})', flush=True)
    if not good:
        wrong.append(what)


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    to = RUNS / (sys.argv[2] if len(sys.argv) > 2 else 'conflict')
    on_hidden_desktop(150)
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

        def button(label: str, settle: float = 1.0) -> None:
            page.click(*page.js(f"(r => [r.left + r.width / 2, r.top + r.height / 2])([...document.querySelectorAll('.mod-view .match button')].find(b => b.innerText === {label!r}).getBoundingClientRect())"), settle=settle)

        def buttons() -> list:
            return page.js("[...document.querySelectorAll('.mod-view .match button')].map(b => b.innerText)")

        def turned(before: list) -> list:
            pressed, end = time.time(), time.time() + 15
            while (now := page.js(MATCH)) == before and time.time() < end:
                time.sleep(0.05)
            print(f'      turned round after {time.time() - pressed:.1f} s', flush=True)
            time.sleep(0.4)
            return now

        def names(marks: dict) -> tuple[list, list]:
            return [m['name'] for m in marks['wins']], [m['name'] for m in marks['loses']]

        # from the Conflicts view, without a page
        w.base('conflicts')
        end = time.time() + 20
        while not page.js(f'{SIDE}.length') and time.time() < end:
            time.sleep(0.2)
        selected = names(page.js(MARKS))
        file = w.at(f"{SIDE}.find(e => e.ariaLevel === '3')")
        page.click(*file[:2], settle=0.7)
        marks = page.js(MARKS)
        check('two mods are marked, no others', marks['ruler'] == 2, (selected, marks))
        check('one of them is in sight', any(m['seen'] for m in marks['wins'] + marks['loses']), marks)
        look('1-file')
        # the next one: the list stays while one of its mods shows
        scroll = w.state()['scroll']
        page.keys('Down', settle=0.6)
        check('the marks follow the arrows', page.js(MARKS)['ruler'] >= 1, page.js(MARKS))
        page.keys('Up', settle=0.6)
        check('the list keeps its place', w.state()['scroll'] == scroll, (scroll, w.state()['scroll']))
        check('no page came', not w.state()['right'], w.state()['right'])
        # the list again: its own marks
        page.js("document.querySelector('main [role=tree]').focus()")
        time.sleep(0.3)
        check('back in the list the marks are the selected mod\'s', names(page.js(MARKS)) == selected, (selected, names(page.js(MARKS))))
        # another view: gone too
        page.click(*file[:2], settle=0.5)
        w.click_on('[data-part=activity] [data-view-id="saves"]', 0.6)
        check('they go with the view', names(page.js(MARKS)) == selected, names(page.js(MARKS)))

        # with the page: who wins, why
        w.click_on('[data-part=activity] [data-view-id="conflicts"]', 0.6)
        page.keys('Escape')
        file = w.at(f"{SIDE}.find(e => e.ariaLevel === '3')")
        w.twice(*file[:2])
        time.sleep(1)
        check('a double click opens the page', w.state()['right'], w.state())
        page.click(*file[:2], settle=0.7)
        match = page.js(MATCH)
        marks = page.js(MARKS)
        print('     ', match, buttons(), flush=True)
        check('the page names the two', match and set(match[:2]) >= {m['name'] for m in marks['wins'] + marks['loses']}, (match, marks))
        look('2-page')

        # from the page's own rows: the rows stay under the mouse, and the other can win, and back
        rows = page.js(f"{CARD}.filter(e => e.ariaLevel === '1').length")
        row = w.at(f"{CARD}.filter(e => e.ariaLevel === '1').at(-1)")
        top = page.js(f"{CARD}[0].getBoundingClientRect().top")
        page.click(*row[:2], settle=0.7)
        check('the rows stay where they are', page.js(f"{CARD}[0].getBoundingClientRect().top") == top, rows)
        match = page.js(MATCH)
        check('a row of the page is looked at too', match[0] in row[2] or match[1] in row[2] or match[0][:20] in row[2] or match[1][:20] in row[2], (row, match))
        look('3-page-row')
        if 'Let the Other Win' in buttons():
            button('Let the Other Win', 0.1)
            now = turned(match)
            check('the other wins', now and now[:2] == [match[1], match[0]], (match, now))
            marks = page.js(MARKS)
            check('and is marked so', [m['name'] for m in marks['wins']] == [match[1]] or w.state()['focus'] == 'editor', marks)
            look('4-other-wins')
            button('Let the Other Win', 0.1)
            now = turned(now)
            check('and back', now[:2] == match[:2], now)
        else:
            check('Let the Other Win is offered', False, buttons())
        if 'Always Win Over...' in buttons():
            button('Always Win Over...', 1)
            look('5-always')
            check('the rule window opens', w.state()['over'], w.state())
            page.keys('Escape', settle=0.4)
        else:
            check('Always Win Over... is offered', False, buttons())

        # narrow: nothing is cut in two lines
        page.send('Emulation.setDeviceMetricsOverride', width=1280, height=800, deviceScaleFactor=1, mobile=False)
        time.sleep(0.6)
        high = page.js("document.querySelector('.mod-view .match')?.getBoundingClientRect().height")
        check('as high in a narrow page', high and abs(high - 120) < 3, high)
        look('6-narrow')

        # the Conflicts tab
        page.keys('Ctrl+Shift+P', settle=0.4)
        page.send('Input.insertText', text='Show All Conflicts')
        time.sleep(0.4)
        look('7-palette')
        page.keys('Escape', settle=0.2)
    finally:
        print(stroma.close())
    print('GOOD' if not wrong else f'{len(wrong)} WRONG', flush=True)
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
