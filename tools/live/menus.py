"""A mod's menu, its submenus and the names in them (#129), in Stroma's own window, on test data.

    python tools/live/menus.py [Stroma.exe]      # without: the debug build

Uses a mod's menu with mouse and keyboard in a copy of `testing/data/update`, compares it with the Mod view's and a mod window's,
and keeps pictures in `testing/runs/menus`. Ends with 1 when something is another than expected.
"""
import json
import re
import shutil
import sys
import time
from pathlib import Path

from live import DATA, ROOT, RUNS, Live, on_hidden_desktop
from update import moved_here

WORK = RUNS / 'menus'
GAME = '0123456789abcdef0123456789abcdef/Crimson Desert'
MOST = 18  # (entries at the first level: 16, and what a mod needs just now)
wrong = []


def check(what: str, good: bool, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({shown})')
    if not good:
        wrong.append(what)


class Window:
    def __init__(self, stroma: Live):
        self.stroma, self.page = stroma, stroma.page

    def until(self, js: str, seconds: float = 6):
        end = time.time() + seconds
        while time.time() < end:
            if value := self.page.js(js):
                return value
            time.sleep(0.05)
        return None

    def menus(self) -> list[list[str]]:
        """The entries of each open menu, the first level first; ticked ones with a tick."""
        return self.page.js("""[...document.querySelectorAll('[role=menu]')].map(m => [...m.querySelectorAll('[role^=menuitem]')]
            .filter(e => e.closest('[role=menu]') === m).map(e => e.innerText.trim().split('\\n')[0] + (e.ariaChecked === 'true' ? ' \u2713' : '')))""")

    def open(self, name: str) -> list[str]:
        self.page.click(*self.page.centre(f'[role=treeitem][data-name={json.dumps(name)}]'), right=True)
        return (self.menus() or [[]])[0]

    def at(self, label: str) -> tuple[float, float]:
        return tuple(self.page.js("""(l => { const e = [...document.querySelectorAll('[role^=menuitem]')].findLast(e => e.innerText.trim().split('\\n')[0] === l);
            const r = e.getBoundingClientRect(); return [r.left + 20, r.top + r.height / 2]; })(%s)""" % json.dumps(label)))

    def pick(self, label: str, settle: float = 0.5) -> None:
        self.page.click(*self.at(label), settle=settle)

    def focused(self) -> str:
        return self.page.js("document.activeElement?.innerText?.trim().split('\\n')[0] ?? ''")

    def picture(self, name: str) -> None:
        time.sleep(0.3)
        self.page.capture().save(WORK / f'{name}.png')

    def tool(self, name: str) -> str | None:
        entries = self.stroma.ask('game_view', game=GAME, profile='Default')['entries']
        return next(e.get('tool') for e in entries if e['name'] == name)


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    on_hidden_desktop(60)
    shutil.rmtree(WORK, ignore_errors=True)
    shutil.copytree(DATA / 'update', WORK)
    moved_here(WORK / 'data' / 'User' / 'Libraries.toml', WORK / 'lib')
    state = WORK / 'data' / 'User' / 'State.toml'
    version = json.loads((ROOT / 'package.json').read_text(encoding='utf-8'))['version']
    text = re.sub('last-version = .*', f'last-version = "{version}"', state.read_text(encoding='utf-8'))
    state.write_text(text.replace('/Cyberpunk 2077', '/Crimson Desert'), encoding='utf-8')
    stroma = Live(exe, WORK / 'data')
    try:
        time.sleep(2)
        w, page = Window(stroma), stroma.page
        for name in ('Mine One', 'Mine Two'):
            stroma.ask('new_mod', game=GAME, profile='Default', name=name, above=None)
        page.js('location.reload()')
        time.sleep(1.5)
        page = w.page = stroma.page = stroma.window()
        check('the mods show', bool(w.until('!!document.querySelector(\'[data-name="Mine Two"]\')')), page.js('document.title'))

        first = w.open('Mine One')
        print('     ', ' | '.join(first))
        w.picture('1-menu')
        check(f'at most {MOST} entries', 0 < len(first) <= MOST, len(first))
        check('Files and Nexus Mods are in it', {'Files', 'Nexus Mods'} <= set(first), first)
        check('nothing goes by an old name', not re.search('Disable|Enable|Fix Files|Mark as|to the Side|Switch', ' '.join(first)), first)
        page.move(*w.at('Files'))
        check('resting on Files opens it', bool(w.until("document.querySelectorAll('[role=menu]').length === 2", 2)), w.menus())
        w.picture('2-files')
        print('     ', ' | '.join(w.menus()[-1]))
        w.pick('Use as a Tool')
        w.picture('3-tool')
        check('three menus fit beside each other', page.js(
            "[...document.querySelectorAll('[role=menu]')].every(m => (r => r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight)(m.getBoundingClientRect()))"))
        check('none covers another', page.js("""(boxes => boxes.every((a, i) => boxes.every((b, k) => i >= k || Math.min(a.right, b.right) - Math.max(a.left, b.left) < 12
            || Math.min(a.bottom, b.bottom) <= Math.max(a.top, b.top))))([...document.querySelectorAll('[role=menu]')].map(m => m.getBoundingClientRect()))"""))
        w.pick('Run from Its Own Folder', 1)
        check('a click three menus deep does it', w.tool('Mine One') == 'own', w.tool('Mine One'))
        check('and closes them all', not w.menus(), w.menus())

        # the same by keyboard
        page.click(*page.centre('[role=treeitem][data-name="Mine One"]'))
        page.keys('Shift+F10', settle=0.4)
        check('Shift+F10 starts at the first entry', w.focused() == 'Open', w.focused())
        for _ in range(30):
            if w.focused() == 'Files':
                break
            page.keys('Down', settle=0.05)
        page.keys('Right', settle=0.3)
        check('Right goes into Files', w.focused() == 'Choose Where Its Files Go...', w.focused())
        page.keys('End', settle=0.1)
        page.keys('Right', settle=0.3)
        check('the way it runs is ticked', w.menus()[-1][0] == 'Run from Its Own Folder \u2713', w.menus()[-1])
        page.keys('Left', settle=0.3)
        check('Left goes back', w.focused() == 'Use as a Tool', w.focused())
        page.keys('Right', settle=0.3)
        page.keys('End', settle=0.1)
        check('Not a Tool is last', w.focused() == 'Not a Tool', w.focused())
        page.send('Input.dispatchKeyEvent', type='keyDown', key='Enter', code='Enter', windowsVirtualKeyCode=13, text='\r')
        time.sleep(0.8)
        check('Enter there does it', w.tool('Mine One') is None, w.tool('Mine One'))
        names = page.js("[...document.querySelectorAll('[role=menu]')].length")
        check('no menu is left open', names == 0, names)

        # Turn Off, and its way back
        w.open('Mine Two')
        w.pick('Turn Off')
        off = w.until("document.querySelector('[data-name=\"Mine Two\"] [role=checkbox]')?.ariaChecked === 'false'")
        check('Turn Off unticks it', bool(off))
        check('Turn Off becomes Turn On', 'Turn On' in w.open('Mine Two'), w.menus())
        page.keys('Escape')

        # the same submenus in the Mod view and a mod's window
        w.open('Mine One')
        page.move(*w.at('Files'))
        time.sleep(0.5)
        files = w.menus()[-1]
        page.keys('Escape', settle=0.2)
        page.keys('Escape', settle=0.2)
        page.click(*page.centre('[role=treeitem][data-name="Mine One"]'))
        page.keys('Ctrl+Enter', settle=0.8)
        w.picture('4-beside')
        for where in ('the Mod view', "the mod's window"):
            if where != 'the Mod view':
                page.click(*page.centre('[role=treeitem][data-name="Mine One"]'))
                page.keys('Enter', settle=0.8)
            gears = page.js("""[...document.querySelectorAll('button[aria-label="Manage"], button[aria-label^="Manage"]')].filter(e => e.checkVisibility())
                .map(e => { const r = e.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2, !!e.closest('[aria-modal=true]')]; })""")
            inside = [g for g in gears if g[2] == (where != 'the Mod view') and g[0] > 100]
            check(f'{where} has its gear', bool(inside), gears)
            if not inside:
                continue
            page.click(*inside[-1][:2], settle=0.4)
            shown = w.menus()[0] if w.menus() else []
            print('     ', where + ':', ' | '.join(shown))
            if 'Files' in shown:
                page.move(*w.at('Files'))
                time.sleep(0.5)
            check(f'{where} has the same Files', w.menus()[-1:] == [files], w.menus()[-1:])
            w.picture('5-window' if inside[-1][2] else '4-view')
            for _ in range(3):
                page.keys('Escape', settle=0.2)

        # the old names in the palette
        for typed, wanted in (('vanilla', 'Play Without Mods'), ('mods outside', 'Toggle Loading Mods'), ('fix files', "Fix a Mod's Files"),
                              ('disable', 'On and Off')):
            page.keys('Ctrl+Shift+P', settle=0.4)
            page.send('Input.insertText', text=typed)
            time.sleep(0.3)
            rows = page.js("[...document.querySelectorAll('.quick-input-list [role=option], .quick-input-list .row')].map(r => r.innerText.trim().split('\\n')[0])")
            check(f'"{typed}" finds {wanted}', any(r.startswith(wanted) for r in rows), rows)
            page.keys('Escape', settle=0.2)
        errors = [line for line in (WORK / 'data' / 'Logs').rglob('*.log') if ' ERROR ' in line.read_text(encoding='utf-8', errors='replace')]
        check('no error in the log', not errors, errors)
    finally:
        print(stroma.close())
    print('GOOD' if not wrong else f'{len(wrong)} WRONG: {wrong}')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
