"""What mods say about other mods, in Stroma's own window, on test data: the marks, the menu, the place at an install.

    python tools/live/relations.py [Stroma.exe]      # without: the debug build

Installs small Crimson Desert mods made here into a copy of `testing/data/update`, uses the mod list with mouse and keyboard,
and keeps pictures in `testing/runs/relations`. Ends with 1 when something is another than expected.
"""
import json
import re
import shutil
import sys
import time
import zipfile
from pathlib import Path

from live import DATA, ROOT, RUNS, Live, on_hidden_desktop, running
from update import moved_here

WORK = RUNS / 'relations'
PAGE = 'ui/xml/gamemain/play/bankpanel.html'
MODS = {
    'Alpha Base': {},
    'Alpha Add-on': {'requires': 'Alpha Base'},
    'Beta First': {'load_order': {'before': ['Alpha Base']}},
    'Gamma Rival': {'load_order': {'conflicts_with': ['Beta First']}},
}
wrong = []


def check(what: str, good: bool, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f': {shown}')
    if not good:
        wrong.append(what)


def archive(name: str) -> str:
    file = WORK / 'archives' / f'{name}.zip'
    file.parent.mkdir(exist_ok=True)
    change = {'offset': 0, 'original': '00', 'patched': '00'}
    says = {'modinfo': {'title': name, 'version': '1.0', **MODS[name]}, 'patches': [{'game_file': PAGE, 'changes': [change]}]}
    with zipfile.ZipFile(file, 'w') as out:
        out.writestr(f'{name}/{name}.json', json.dumps(says))
    return str(file)


class List:
    """The open mod list."""

    def __init__(self, stroma: Live):
        self.stroma, self.page = stroma, stroma.page
        self.game = next(g for g in stroma.ask('games') if g['name'] == 'Crimson Desert')

    def install(self, name: str) -> None:
        self.page.js("""(async () => { const t = window.__TAURI_INTERNALS__; await t.invoke('install_mods', { game: %s,
            profile: 'Default', files: [%s], replace: null, answers: null, place: null, task: 't' + Date.now(),
            progress: '__CHANNEL__:' + t.transformCallback(() => {}) }); })()""" % (json.dumps(self.game['id']), json.dumps(archive(name))))
        # (the page didn't start it, so it doesn't know)
        self.page.js('location.reload()')
        time.sleep(1)
        self.page = self.stroma.page = self.stroma.window()
        self.until(lambda: name in self.names(), f'{name} shows in the list')

    def until(self, done, what: str) -> None:
        end = time.time() + 6
        while not done():
            if time.time() > end:
                check(what, False, self.names())
                return
            time.sleep(0.1)

    def names(self) -> list[str]:
        """The mods of this test, in the order they stand in."""
        entries = self.stroma.ask('game_view', game=self.game['id'], profile='Default')['entries']
        rows = self.page.js("[...document.querySelectorAll('[role=treeitem][data-name]')].map(r => r.dataset.name)")
        return [e['name'] for e in entries if e['name'] in MODS and e['name'] in rows]

    def flags(self, name: str) -> list[str]:
        return self.page.js(f"[...document.querySelectorAll('[role=treeitem][data-name={json.dumps(name)}] .codicon[aria-label]')]"
                            ".map(e => e.getAttribute('aria-label'))") or []

    def version(self, name: str) -> str:
        entries = self.stroma.ask('game_view', game=self.game['id'], profile='Default')['entries']
        return next(e['version'] for e in entries if e['name'] == name)

    def menu(self, name: str) -> list[str]:
        self.page.click(*self.page.centre(f'[role=treeitem][data-name={json.dumps(name)}]'), right=True)
        return self.shown()

    def shown(self) -> list[str]:
        return self.page.js("[...document.querySelectorAll('[role^=menuitem]')].map(e => e.innerText.trim().split('\\n')[0])")

    def pick(self, label: str) -> None:
        at = self.shown().index(label)
        self.page.click(*self.page.centre('[role^=menuitem]', at), settle=0.6)

    def picture(self, name: str) -> None:
        self.page.capture().save(WORK / f'{name}.png')


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    on_hidden_desktop(75)
    if running('Stroma.exe'):
        sys.exit('Stroma runs already: close it first')
    shutil.rmtree(WORK, ignore_errors=True)
    shutil.copytree(DATA / 'update', WORK)
    moved_here(WORK / 'data' / 'User' / 'Libraries.toml', WORK / 'lib')
    state = WORK / 'data' / 'User' / 'State.toml'
    text = state.read_text(encoding='utf-8')
    version = json.loads((ROOT / 'package.json').read_text(encoding='utf-8'))['version']
    text = re.sub('last-version = .*', f'last-version = "{version}"', text)  # (or the release notes open in front)
    state.write_text(text.replace('active-tab = "profile:0123456789abcdef0123456789abcdef/Cyberpunk 2077',
                                  'active-tab = "profile:0123456789abcdef0123456789abcdef/Crimson Desert'), encoding='utf-8')
    stroma = Live(exe, WORK / 'data')
    try:
        time.sleep(2)
        mods = List(stroma)
        mods.install('Alpha Add-on')
        mods.picture('1-missing')
        flags = mods.flags('Alpha Add-on')
        check('an add-on without its mod is marked', any('Alpha Base' in f for f in flags), flags)
        check('its version is the one in its file', mods.version('Alpha Add-on') == '1.0', mods.version('Alpha Add-on'))
        mods.install('Alpha Base')
        check('its mod is put above it', mods.names() == ['Alpha Base', 'Alpha Add-on'], mods.names())
        mods.until(lambda: not any('Alpha Base' in f for f in mods.flags('Alpha Add-on')), 'the mark is gone')
        mods.install('Beta First')
        check('a new mod goes where its author wants it', mods.names()[:1] == ['Beta First'], mods.names())

        # off and on again, by the menu
        stroma.page.click(*stroma.page.centre('[role=treeitem][data-name="Alpha Base"] [role=checkbox]'), settle=0.6)
        flags = mods.flags('Alpha Add-on')
        check('its mod off: marked', any('Alpha Base' in f for f in flags), flags)
        shown = mods.menu('Alpha Add-on')
        mods.picture('2-menu')
        check('the menu offers Switch On', 'Switch On Alpha Base' in shown, shown)
        mods.pick('Switch On Alpha Base')
        check('and that puts it right', not any('Alpha Base' in f for f in mods.flags('Alpha Add-on')), mods.flags('Alpha Add-on'))

        # moved by key, put back by the menu, and undone
        stroma.page.click(*stroma.page.centre('[role=treeitem][data-name="Beta First"]'))
        stroma.page.keys('alt+down', settle=0.6)
        check('Alt+Down moves it below', mods.names()[:1] == ['Alpha Base'], mods.names())
        flags = mods.flags('Beta First')
        check('the other order is marked', any('above' in f for f in flags), flags)
        shown = mods.menu('Beta First')
        mods.picture('3-order')
        check('the menu offers Move Above', 'Move Above Alpha Base' in shown, shown)
        mods.pick('Move Above Alpha Base')
        check('and that puts it right', mods.names()[:1] == ['Beta First'] and not any('above' in f for f in mods.flags('Beta First')), mods.names())
        stroma.page.keys('ctrl+z', settle=0.6)
        check('Ctrl+Z takes it back', mods.names()[:1] == ['Alpha Base'], mods.names())
        stroma.page.keys('ctrl+y', settle=0.6)

        # two that don't work together, ignored
        mods.install('Gamma Rival')
        flags = mods.flags('Gamma Rival')
        check('two that don\'t work together are marked', any('Beta First' in f for f in flags), flags)
        shown = mods.menu('Gamma Rival')
        check('the menu offers Switch Off', 'Switch Off Beta First' in shown and 'Ignore Requirements' in shown, shown)
        at = shown.index('Ignore Requirements')
        stroma.page.move(*stroma.page.centre('[role^=menuitem]', at), settle=0.8)
        mods.picture('4-ignore')
        check('its submenu names the mod', 'Beta First' in mods.shown(), mods.shown())
        mods.pick('Beta First')
        flags = mods.flags('Gamma Rival')
        check('ignored: no mark', not any('Beta First' in f for f in flags), flags)
        shown = mods.menu('Gamma Rival')
        check('and no Switch Off any more, but still Ignore Requirements', 'Switch Off Beta First' not in shown and 'Ignore Requirements' in shown, shown)
        stroma.page.keys('escape')
        mods.picture('5-end')
    finally:
        print(stroma.close())
    print('GOOD' if not wrong else f'NOT GOOD: {len(wrong)}')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
