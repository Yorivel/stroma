"""The cards with a list to pick from, and names typed in place (#129), in Stroma's own window, on test data.

    python tools/live/cards.py [Stroma.exe]      # without: the debug build

Uses New Mod..., Clean Up Unused Mods, Update All Mods and a link that arrives meanwhile, with mouse and keyboard, in a copy of
`testing/data/update`, with one mod and with 300. The updates are the test's own answers (`FAKE`); its
Nexus Mods tab reads the real site, and nothing is downloaded. Pictures are kept in `testing/runs/cards`. Ends with 1 when something is another than expected.
"""
import json
import re
import shutil
import sys
import time
from contextlib import contextmanager
from pathlib import Path

from live import DATA, ROOT, RUNS, Live, on_hidden_desktop
from update import moved_here

WORK = RUNS / 'cards'
GAME = '0123456789abcdef0123456789abcdef/Crimson Desert'
LONG = 'A mod with a name so long that no list has room for all of it, ' * 3
OTHER_TAB = 'Browse Nexus Mods'
CARD = '.monaco-dialog-box'
wrong = []

# The core's answers go through `fetch`: those named here are put in their place.
FAKE = """(() => {
    const real = window.fetch;
    window.__fake = {};
    window.fetch = async (to, how) => {
        const command = decodeURIComponent(String(to?.url ?? to).split('/').pop());
        const fake = String(to?.url ?? to).includes('ipc.localhost') && window.__fake[command];
        if (!fake) return real(to, how);
        const answer = fake.over ? await (await real(to, how)).json() : null;
        return new Response(JSON.stringify(fake.give(answer)), { headers: { 'Content-Type': 'application/json', 'Tauri-Response': 'ok' } });
    };
})()"""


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

    def typed(self, text: str, settle: float = 0.15) -> None:
        self.page.send('Input.insertText', text=text)
        time.sleep(settle)

    def enter(self, settle: float = 0.5) -> None:
        for kind in ('keyDown', 'keyUp'):
            self.page.send('Input.dispatchKeyEvent', type=kind, key='Enter', code='Enter', windowsVirtualKeyCode=13, text='\r' if kind == 'keyDown' else '')
        time.sleep(settle)

    def space(self) -> None:
        for kind in ('keyDown', 'keyUp'):
            self.page.send('Input.dispatchKeyEvent', type=kind, key=' ', code='Space', windowsVirtualKeyCode=32, text=' ' if kind == 'keyDown' else '')
        time.sleep(0.1)

    def command(self, name: str) -> None:
        self.page.keys('Ctrl+Shift+P', settle=0.4)
        self.typed(name, 0.3)
        self.enter(0.7)

    def other_tab(self) -> None:
        """A tab of the game that isn't its list: its Nexus Mods tab."""
        self.command(OTHER_TAB)

    def menu(self, row: str, entry: str) -> None:
        self.page.click(*self.page.centre(f'[role=treeitem][data-name={json.dumps(row)}]'), right=True)
        at = self.page.js("""(l => { const r = [...document.querySelectorAll('[role^=menuitem]')].find(e => e.innerText.trim().split('\\n')[0] === l).getBoundingClientRect();
            return [r.left + 20, r.top + r.height / 2]; })(%s)""" % json.dumps(entry))
        self.page.click(*at, settle=0.5)

    def names(self) -> list[str]:
        return [e['name'] for e in self.entries()]

    def turn(self, names: list[str], on: bool) -> None:
        """On or off, and saved: a mod that is on in the saved list counts as used."""
        self.stroma.ask('set_mod_enabled', game=GAME, profile='Default', names=names, enabled=on)
        self.stroma.ask('save_mod_list', game=GAME, profile='Default')

    def made(self, name: str) -> None:
        """Waits for a new mod to be in the list, saved and shown."""
        end = time.time() + 8
        while name not in self.names() and time.time() < end:
            time.sleep(0.1)
        self.until(f"document.querySelector('[role=treeitem][aria-selected=true]')?.dataset.name === {json.dumps(name)}")

    def mods(self) -> list[str]:
        return [e['name'] for e in self.entries() if not e['isSeparator']]

    def entries(self) -> list[dict]:
        return self.stroma.ask('game_view', game=GAME, profile='Default')['entries']

    def rows(self) -> list[str]:
        """The card's: a tick, then the name."""
        return self.page.js(f"[...document.querySelectorAll('{CARD} [data-pick]')].map(r => (r.ariaChecked === 'true' ? '\u2713' : r.ariaChecked === 'mixed' ? '-' : ' ') + (r.dataset.pick || 'Select All'))")

    def accept(self) -> str:
        """Its button; `off` where it can't be pressed."""
        return self.page.js(f"(b => b.innerText + (b.disabled ? ' off' : ''))(document.querySelector('{CARD} .dialog-buttons button'))")

    def count(self) -> str:
        return self.page.js(f"document.querySelector('{CARD} .count')?.innerText")

    def focused(self) -> str:
        return self.page.js("(a => a?.dataset?.pick ?? (a?.getAttribute('aria-label') || a?.innerText?.trim() || a?.tagName))(document.activeElement)")

    def shows(self) -> bool:
        return bool(self.page.js(f"!!document.querySelector('{CARD}')"))

    def picture(self, name: str) -> None:
        time.sleep(0.4)  # (its fade)
        self.page.capture().save(WORK / f'{name}.png')

    def fits(self, what: str) -> None:
        """The card in the window, its title and its buttons too, and nothing in it wider than it."""
        time.sleep(0.4)
        m = self.page.js(f"""(() => {{ const c = document.querySelector('{CARD}'), r = c.getBoundingClientRect(), list = c.querySelector('.picks');
            const inside = e => (b => b.top >= r.top && b.bottom <= r.bottom && b.left >= r.left && b.right <= r.right)(e.getBoundingClientRect());
            return {{ window: r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight,
                parts: [c.querySelector('.dialog-message'), ...c.querySelectorAll('.dialog-buttons button')].every(inside),
                wide: list.scrollWidth - list.clientWidth, height: r.height, width: r.width }}; }})()""")
        check(f'it fits: {what}', m['window'] and m['parts'] and m['wide'] <= 1, m)


@contextmanager
def part(title: str, w: Window):
    """What goes wrong in one part doesn't keep the others from running."""
    print(title)
    try:
        yield
    except Exception as error:  # noqa: BLE001
        w.picture('wrong-' + re.sub('[^a-z]+', '-', title.lower()).strip('-'))
        check(f'{title} ran to its end', False, repr(error))
    for _ in range(3):
        if w.shows():
            w.page.keys('Escape', settle=0.4)


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    on_hidden_desktop(200)
    shutil.rmtree(WORK, ignore_errors=True)
    shutil.copytree(DATA / 'update', WORK)
    moved_here(WORK / 'data' / 'User' / 'Libraries.toml', WORK / 'lib')
    state = WORK / 'data' / 'User' / 'State.toml'
    version = json.loads((ROOT / 'package.json').read_text(encoding='utf-8'))['version']
    text = re.sub('last-version = .*', f'last-version = "{version}"', state.read_text(encoding='utf-8'))
    state.write_text(text.replace('/Cyberpunk 2077', '/Crimson Desert'), encoding='utf-8')
    stroma = Live(exe, WORK / 'data')
    try:
        time.sleep(1.5)
        w = Window(stroma)
        for name in ('One', 'Two', 'Three'):
            stroma.ask('new_mod', game=GAME, profile='Default', name=name, above=None)
        stroma.ask('add_separator', game=GAME, profile='Default', label='Group', above={'name': 'Two', 'separator': False})
        stroma.page.send('Page.enable')
        stroma.page.send('Page.addScriptToEvaluateOnNewDocument', source=FAKE)
        stroma.page.js('location.reload()')
        time.sleep(1.5)
        # (the same connection: the script goes with it)
        page = stroma.page
        check('the mods show', bool(w.until("!!document.querySelector('[data-name=\"Three\"]')", 15)))

        with part('--- New Mod...', w):
            w.menu('Three', 'New Mod Above...')
            check('a row to type in, and no box on top', page.js("!!document.querySelector('[role=treeitem] .rename input') && !document.querySelector('.quick-input-widget')"))
            check('it says what it makes', 'new, empty mod' in w.focused(), w.focused())
            w.typed('two')
            check('a name that is taken says so', 'already exists' in (page.js("document.querySelector('.rename-message')?.innerText") or ''))
            w.picture('1-new-mod')
            page.keys('Escape', settle=0.3)
            check('Escape makes nothing', 'two' not in w.names() and not page.js("!!document.querySelector('.rename')"))
            w.menu('Three', 'New Mod Above...')
            w.typed('Mine')
            w.enter()
            w.made('Mine')
            names = w.names()
            check('it is made above the row', names.index('Mine') + 1 == names.index('Three'), names)
            check('it is on', next(e['enabled'] for e in w.entries() if e['name'] == 'Mine'))
            check('and selected', page.js("document.querySelector('[role=treeitem][aria-selected=true]')?.dataset.name") == 'Mine')
            page.click(*page.centre('[role=treeitem][data-name="Group"]'))  # (folds it)
            check('the group is folded', not page.js("!!document.querySelector('[data-name=\"Mine\"]')"))
            w.menu('Group', 'New Mod...')
            w.typed('First')
            w.enter()
            w.made('First')
            names = w.names()
            check('on a folded separator: first under it, and shown', names.index('First') == names.index('Group') + 1
                  and bool(page.js("!!document.querySelector('[data-name=\"First\"]')")), names)
            w.other_tab()
            check('another tab shows', not page.js("!!document.querySelector('[data-name=\"One\"]')?.checkVisibility()"))
            w.command('Mods: New Mod')
            check('from another tab the list comes first', page.js("!!document.querySelector('[role=treeitem] .rename input')?.checkVisibility()"), w.focused())
            w.typed('Last')
            w.enter()
            w.made('Last')
            check('then it is the last one', w.names()[-1] == 'Last', w.names())

        with part('--- Rename... in the Mod view', w):
            page.click(*page.centre('[role=treeitem][data-name="Last"]'))
            page.keys('Ctrl+Enter', settle=0.8)
            w.other_tab()
            page.click(*page.centre('.mod-view button[aria-label="Manage"]'), settle=0.4)
            page.keys('Escape', settle=0.3)
            page.keys('F2', settle=0.4)
            check('F2: in its title', page.js("document.activeElement.closest('.title-place') !== null && document.activeElement.value === 'Last'"), w.focused())
            w.picture('2-title')
            w.typed('Mine')
            check('a taken name says so there', 'already exists' in (page.js("document.querySelector('.title-place .rename-message')?.innerText") or ''))
            page.keys('Ctrl+A', settle=0.1)
            w.typed('Renamed')
            w.enter(1)
            check('it is renamed, and still shows', 'Renamed' in w.names() and page.js("document.querySelector('.mod-view h1')?.innerText") == 'Renamed', w.names())
            check('the keyboard stays in the view', page.js("!!document.activeElement.closest('.mod-view')"), w.focused())
            page.keys('Ctrl+W', settle=0.6)

        with part('--- Clean Up Unused Mods', w):
            w.turn([n for n in w.mods() if n not in ('One', 'Two')], True)
            w.turn(['One', 'Two'], False)
            w.command('Mods: Clean Up Unused')
            check('a card with a row each', w.until(f"!!document.querySelector('{CARD}')") and w.rows() == [' Select All', ' One', ' Two'], w.rows())
            check('nothing ticked: nothing to press', w.accept() == 'Delete off' and w.count() == '0 of 2 selected', (w.accept(), w.count()))
            check('the keyboard is in the list', w.focused() == '', w.focused())
            page.click(*page.centre('[data-pick="Two"]'))
            check('a click ticks, the button says how many', w.accept() == 'Delete 1 Mod' and w.rows()[0].startswith('-'), (w.accept(), w.rows()))
            page.click(30, 400)
            check('a click beside it loses nothing', w.shows() and w.count() == '1 of 2 selected', w.count())
            w.picture('3-clean-up')
            w.fits('two mods')
            page.keys('Escape', settle=0.4)
            check('Escape deletes nothing', not w.shows() and {'One', 'Two'} <= set(w.names()))
            w.command('Mods: Clean Up Unused')
            w.until(f"!!document.querySelector('{CARD}')")
            page.keys('Down', settle=0.1)
            w.space()
            check('by keyboard: Down, Space', w.rows() == ['-Select All', '\u2713One', ' Two'], w.rows())
            page.keys('Tab', settle=0.1)
            check('Tab goes to the button', w.focused() == 'Delete 1 Mod', w.focused())
            page.keys('Shift+Tab', settle=0.1)
            w.enter(1.5)
            asked = page.js(f"document.querySelector('{CARD} .dialog-message')?.innerText") or ''
            if 'Recycle Bin' in asked:  # (it is off on this drive: the core's own question for that; the mods are this run's copy)
                page.click(*page.centre(f'{CARD} .dialog-buttons button'), settle=1.5)
            check('Enter does it, without asking again', not w.shows() and 'One' not in w.names() and 'Two' in w.names(), w.names())

        with part('--- Update All Mods (with answers of its own)', w):
            mods = ['First', 'Mine', 'Three']
            page.js("""(mods => { const row = (n, i) => ({ key: 'k' + i, modId: 100 + i, name: n, archives: [], installed: [{ name: n, version: '1.0', fileId: 10 }] });
                const file = (id, version, changelogText) => ({ fileId: id, name: 'Main', version, category: 'MAIN', date: id, groupId: null, changelogText });
                Object.assign(window.__fake, {
                    nexus_account: { give: () => ({ available: false, account: { name: 'Test', avatar: null, premium: true }, signingIn: false, apiKey: true, refused: false }) },
                    downloads: { over: true, give: v => ({ ...v, downloads: mods.map(row) }) },
                    nexus_pages: { give: () => [] }, note_requirements: { give: () => false },
                    nexus_tracked: { give: () => null }, nexus_endorsed: { give: () => null },
                    nexus_files: { give: () => ({ 100: [file(30, '2.0', ['- Faster', '- Fits the new version']), file(20, '1.5', ['Fixed']), file(10, '1.0', ['First'])], 101: [file(30, '2.0', []), file(10, '1.0', [])] }) },
                    download_updates: { give: () => mods.map((n, i) => ({ key: 'k' + i, modName: n, updates: null, installedFile: 10, update: { kind: 'available', fileId: 30 }, file: file(30, '2.0', []) })) },
                }); })(%s)""" % json.dumps(mods))
            # (read again with those answers: the account as the window comes back to the front, the updates by their command)
            fakes = page.js("Object.entries(window.__fake).map(([k, v]) => `${JSON.stringify(k)}: { over: ${!!v.over}, give: ${v.give} }`).join(',')")
            head = ("const mods = %s; const row = (n, i) => ({ key: 'k' + i, modId: 100 + i, name: n, archives: [], installed: [{ name: n, version: '1.0', fileId: 10 }] });"
                    "const file = (id, version, changelogText) => ({ fileId: id, name: 'Main', version, category: 'MAIN', date: id, groupId: null, changelogText });" % json.dumps(mods))
            page.send('Page.addScriptToEvaluateOnNewDocument', source=f'(() => {{ {head} Object.assign(window.__fake, {{ {fakes} }}); }})()')
            page.js('location.reload()')
            time.sleep(2.5)
            w.command('Mods: Update All Mods')
            check('the mods with an update, all ticked', w.until(f"!!document.querySelector('{CARD}')") and w.rows() == ['\u2713Select All', '\u2713First', '\u2713Mine', '\u2713Three'],
                  w.rows() if w.shows() else page.js("document.querySelector('.quick-input-widget')?.innerText"))
            if w.shows():
                check('the button says how many', w.accept() == 'Update 3 Mods', w.accept())
                said = page.js("document.querySelector('[data-pick=\"First\"]').ariaLabel")
                check('both versions, also for a screen reader', '1.0 to 2.0' in said or 'no version to 2.0' in said, said)
                page.click(*page.centre('.row .link'), settle=0.6)
                news = page.js("document.querySelector('.news')?.innerText") or ''
                check("What's New: each version since, newest first", 'Faster' in news and 'Fixed' in news and 'First' not in news, news)
                check('and the ticks are as they were', w.count() == '3 of 3 selected', w.count())
                w.picture('4-updates')
                w.fits('with what is new')
                page.click(*page.centre('.row .link', 1), settle=0.6)
                check('nothing written: said so', 'wrote nothing' in (page.js("[...document.querySelectorAll('.news')].at(-1).innerText") or ''))
                for theme in ('light-modern', 'dark-hc', 'light-hc'):
                    page.js(f'document.documentElement.dataset.theme = {json.dumps(theme)}')
                    w.picture(f'5-{theme}')
                page.js('delete document.documentElement.dataset.theme')
                page.keys('Escape', settle=0.4)

        with part('--- a link that arrives while something is typed', w):
            # (two games for the link, known from the start; and no download, whatever goes wrong here)
            page.send('Page.addScriptToEvaluateOnNewDocument', source="""Object.assign(window.__fake, { download_nxm: { give: () => null },
                games: { over: true, give: v => v.flatMap(g => g.name === 'Crimson Desert' ? [g, { ...g, id: 'other/Crimson Desert', library: 'D:/Other' }] : [g]) } })""")
            page.js('location.reload()')
            time.sleep(2.5)
            page.js("window.__fake.take_given = { give: () => ({ links: ['nxm://crimsondesert/mods/1/files/2'], archives: [], games: [] }) }, 0")
            page.keys('Ctrl+F', settle=0.5)
            w.typed('Thr')
            check('the search has the keyboard', page.js("document.activeElement.matches('input')"), w.focused())
            before = w.focused()
            stroma.ask('plugin:event|emit', event='given', payload=None)
            time.sleep(0.8)
            check('the card shows', w.shows())
            if w.shows():
                check('the keyboard stays where it was', w.focused() == before, (before, w.focused()))
                w.typed('ee')
                check('and typing goes on', page.js('document.activeElement.value') in ('Three', 'ThrThree', 'ee'), page.js('document.activeElement.value'))
                w.picture('6-arrives')
                page.keys('Tab', settle=0.3)
                check('Tab goes into the card', page.js(f"!!document.activeElement.closest('{CARD}')"), w.focused())
                check('one is chosen, the arrows choose', w.rows()[0].startswith('\u2713') and w.accept() == 'Download', (w.rows(), w.accept()))
                page.keys('Down', settle=0.1)
                check('Down takes the other', [r[0] for r in w.rows()] == [' ', '\u2713'], w.rows())
                page.keys('Escape', settle=0.4)
                check('Escape: no download', not w.shows())
            page.js('delete window.__fake.take_given')

        with part('--- 300 mods, and a very long name', w):
            mods = WORK / 'lib' / 'Crimson Desert' / 'Mods'
            for i in range(300):
                (mods / (LONG[:120].strip() if i == 7 else f'Mod {i:03}')).mkdir()
            page.js('location.reload()')  # (folders that are new come into the list by themselves)
            time.sleep(3)
            names = w.mods()
            w.turn(names, False)
            page.js('location.reload()')
            time.sleep(3)
            start = time.time()
            w.command('Mods: Clean Up Unused')
            w.until(f"!!document.querySelector('{CARD}')")
            print(f'      shown after {time.time() - start:.1f} s (1.4 s of it typing)')
            total = len(w.rows()) - 1
            check('all of them', total == len(names) > 300, (total, len(names)))
            w.fits('300 mods')
            check('a long name leaves the card as wide as it is', page.box(CARD)[2] == 620, page.box(CARD))
            w.picture('7-many')
            for key in 'mod':
                page.send('Input.dispatchKeyEvent', type='keyDown', key=key, code=f'Key{key.upper()}', text=key)
            check('typing goes to a name', w.focused().startswith('Mod'), w.focused())
            page.keys('End', settle=0.2)
            last = page.js(f"(r => (l => r.top >= l.top && r.bottom <= l.bottom)(document.querySelector('{CARD} .picks').getBoundingClientRect()))(document.activeElement.getBoundingClientRect())")
            check('End goes to the last, in sight', last and w.focused() == w.rows()[-1][1:], w.focused())
            page.keys('Ctrl+A', settle=0.2)
            check('Ctrl+A ticks all', w.accept() == f'Delete {total} Mods', w.accept())
            page.send('Emulation.setDeviceMetricsOverride', width=520, height=420, deviceScaleFactor=1, mobile=False)
            w.fits('300 mods in a small window')
            w.picture('8-small')
            page.send('Emulation.clearDeviceMetricsOverride')
            page.keys('Escape', settle=0.4)
            check('and Escape leaves them all', len(w.mods()) == total)
        errors = [line for log in (WORK / 'data' / 'Logs').rglob('*.log') for line in log.read_text(encoding='utf-8', errors='replace').splitlines() if ' ERROR ' in line]
        check('no error in the log', not errors, errors[:3])
    finally:
        print(stroma.close())
    print('GOOD' if not wrong else f'{len(wrong)} WRONG: {wrong}')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
