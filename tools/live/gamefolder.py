"""Mods in a game's own folder, in Stroma's own window: shown, in conflicts, moved to Stroma by menu and by drag, and back.

    python tools/live/gamefolder.py [Stroma.exe]      # without: the release build

The game is a made-up Hogwarts Legacy in `testing/runs/gamefolder`, in a made-up Steam (`STROMA_STEAM`), so no real game or library
is touched. Keeps pictures there. Ends with 1 when something is another than expected.
"""
import json
import shutil
import struct
import sys
import time
from pathlib import Path

import win32gui

from live import ROOT, RUNS, Live, on_hidden_desktop, picture, running, user32, windows

WORK = RUNS / 'gamefolder'
GAME = WORK / 'steam' / 'steamapps' / 'common' / 'Hogwarts Legacy'
PAKS, PLUGINS = GAME / 'Phoenix/Content/Paks', GAME / 'Phoenix/Mods'
ID = '0f1e2d3c4b5a69788796a5b4c3d2e1f0'
FIRST = 100  # (the id of a question's first button: desktop.rs)
HEADING = "In the Game's Folder"
wrong = []


def check(what: str, good: bool, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f': {shown}')
    if not good:
        wrong.append(what)


def pak(*files: str, version: int = 1) -> bytes:
    """A packed mod with these files, of which only the list is right (the oldest form: nothing in it is ever read)."""
    text = lambda t: struct.pack('<i', len(t) + 1) + t.encode() + b'\0'  # noqa: E731
    listed = text('../../../') + struct.pack('<I', len(files))
    listed += b''.join(text(f) + bytes(24 + 4) + bytes([version]) + bytes(19 + 5) for f in files)
    return listed + struct.pack('<IIQQ', 0x5A6F12E1, 3, 0, len(listed)) + bytes(20)


def put(path: Path, content: bytes | str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(content if isinstance(content, bytes) else content.encode())


def make() -> None:
    """The game with a mod of its browser (one that is off, one with a newer version), some put there by hand, and a mod to install."""
    apps = WORK / 'steam' / 'steamapps'
    put(apps / 'libraryfolders.vdf', '"libraryfolders" { "0" { "path" "%s" "apps" { "990080" "1" } } }'
        % str(WORK / 'steam').replace('\\', '\\\\'))
    put(apps / 'appmanifest_990080.acf', '"AppState" { "appid" "990080" "name" "Hogwarts Legacy" "installdir" "Hogwarts Legacy" "buildid" "1" }')
    put(GAME / 'HogwartsLegacy.exe', b'')
    put(GAME / 'Phoenix/Binaries/Win64/HogwartsLegacy.exe', b'')
    put(PAKS / 'pakchunk0-WindowsNoEditor.pak', pak('Phoenix/Content/Own.uasset'))
    listed = []
    for at, (name, title, on, newer) in enumerate([('BroomRed', 'Red Broom', True, True), ('CatHat', 'Cat Hat', False, False)], 1):
        put(PLUGINS / name / f'{name}.uplugin', json.dumps({'FriendlyName': name, 'Description': f'{title}, for everyone&cf_ugcID={at}'}))
        put(PLUGINS / name / f'Content/Paks/WindowsNoEditor/{name}.pak', pak('Phoenix/Content/Broom.uasset', f'Phoenix/Content/{name}.uasset'))
        listed.append({'dateInstalled': '2025.07.26-02.42.51', 'enabled': on, 'installedFile': {'iD': 1},
                       'latestUpdatedFile': {'iD': 2 if newer else 1},
                       'details': {'iD': at, 'name': title, 'authors': [{'name': 'Ann'}],
                                   'links': {'websiteUrl': f'https://www.curseforge.com/hogwarts-legacy/mods/{name.lower()}'}}})
    put(WORK / 'appdata' / 'Hogwarts Legacy/Mods/UserData/87986/library.json', json.dumps({'installedMods': listed}))
    put(PAKS / '~mods/Robes_P.pak', pak('Phoenix/Content/Robe.uasset', 'Phoenix/Content/Shared.uasset'))
    put(PAKS / '~mods/Spells_P.pak', pak('Phoenix/Content/Spell.uasset'))


class Window:
    def __init__(self, stroma: Live, game: str):
        self.stroma, self.page, self.game = stroma, stroma.page, game

    def view(self) -> dict:
        return self.stroma.ask('game_view', game=self.game, profile='Default')

    def names(self) -> list[str]:
        return [e['name'] for e in self.view()['entries']]

    def there(self) -> list[str]:
        return [m['name'] for m in self.view()['there']]

    def rows(self) -> list[str]:
        return self.page.js("[...document.querySelectorAll('.mod-table [role=treeitem]:not([aria-hidden])')].map(r => r.dataset.name)")

    def row(self, name: str) -> tuple[float, float]:
        return self.page.centre(f'.mod-table [role=treeitem][data-name={json.dumps(name)}] .name')

    def marks(self, name: str) -> list[str]:
        return self.page.js(f"[...document.querySelectorAll('.mod-table [data-name={json.dumps(name)}] [aria-label]')]"
                            ".map(e => e.getAttribute('aria-label'))") or []

    def menu(self, name: str) -> list[str]:
        self.page.click(*self.row(name), right=True)
        return self.shown()

    def shown(self) -> list[str]:
        return self.page.js("[...document.querySelectorAll('[role^=menuitem]')].map(e => e.innerText.trim().split('\\n')[0])")

    def pick(self, label: str) -> None:
        self.page.click(*self.page.centre('[role^=menuitem]', self.shown().index(label)), settle=0.8)

    def notices(self) -> str:
        return self.page.js("[...document.querySelectorAll('.notification-toast, .notifications-toasts')].map(e => e.innerText).join(' ')") or ''

    def picture(self, name: str) -> None:
        self.page.capture().save(WORK / f'{name}.png')

    def dialog(self) -> int:
        """Windows' own question, once it shows."""
        stroma = self.stroma.process.pid
        for _ in range(30):
            for window in windows(stroma, untitled=True):
                if (name := win32gui.GetClassName(window)) == '#32770':
                    return window
            time.sleep(0.1)
        return 0

    def answer(self, yes: bool, name: str) -> bool:
        """Answers the question with its first button, or Cancel; whether there was one. Keeps a picture of it."""
        window = self.dialog()
        if not window:
            return False
        picture(window, WORK / f'{name}.png')
        user32.PostMessageW(window, 0x400 + 102, FIRST if yes else 2, 0)  # (TDM_CLICK_BUTTON)
        time.sleep(1.2)
        return True


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/release/Stroma.exe'
    on_hidden_desktop(110)
    if running('Stroma.exe'):
        sys.exit('Stroma runs already: close it first')
    shutil.rmtree(WORK, ignore_errors=True)
    make()
    mods = WORK / 'library' / 'Hogwarts Legacy' / 'Mods'
    put(mods.parent / 'Game.toml', 'store = "steam"\napp-id = 990080\nprofile = "Default"\nmods-outside-stroma = false\n')
    version = json.loads((ROOT / 'package.json').read_text(encoding='utf-8'))['version']
    put(WORK / 'data/User/State.toml', f'last-version = "{version}"\n')
    # (a library it knows already: and a version that ran before: a first start looks for the user's own on every drive)
    put(WORK / 'library/Library.stromalibrary', f'id = "{ID}"\nformat = 1\n')
    put(WORK / 'data/User/Libraries.toml', f"[[library]]\nid = \"{ID}\"\nlast-found = '{WORK / 'library'}'\n")
    stroma = Live(exe, WORK / 'data', STROMA_STEAM=str(WORK / 'steam'), LOCALAPPDATA=str(WORK / 'appdata'))
    try:
        time.sleep(1.5)
        game = f'{ID}/Hogwarts Legacy'
        known = (WORK / 'data/User/Libraries.toml').read_text(encoding='utf-8')
        check('only the test library is known', known.count('[[library]]') == 1, known)
        put(mods / 'My Robes' / 'Phoenix/Content/Paks/~mods/MyRobes_P.pak', pak('Phoenix/Content/Shared.uasset', version=2))
        put(mods / 'Broomstick' / 'Phoenix/Content/Paks/~mods/Broomstick_P.pak', pak('Phoenix/Content/Broom.uasset', version=2))
        stroma.ask('game_view', game=game, profile='Default')
        stroma.ask('set_mod_enabled', game=game, profile='Default', names=['My Robes', 'Broomstick'], enabled=True)
        stroma.page.js('location.reload()')
        time.sleep(1)
        page = stroma.page = stroma.window()
        window = Window(stroma, game)
        page.js("[...document.querySelectorAll('button, [role=button], [role=listitem], .card')].find(e => /Hogwarts Legacy/.test(e.innerText))?.click()")
        time.sleep(1.5)
        window.picture('1-list')
        rows = window.rows()
        check('the group is on top, its mods under it', rows[:1] == [HEADING] and set(rows[1:5]) == {'Red Broom', 'Cat Hat', 'Robes', 'Spells'}, rows)
        check("the browser's has its sign and its newer version", any('CurseForge' in m and 'Installed' in m for m in window.marks('Red Broom'))
              and any('newer version' in m for m in window.marks('Red Broom')), window.marks('Red Broom'))
        check('one put there by hand has the other sign', any('by hand' in m for m in window.marks('Robes')), window.marks('Robes'))
        check('both are in conflicts', 'Conflicts' in window.marks('Robes') and 'Conflicts' in window.marks('Red Broom'), window.marks('Robes'))
        check('one the game has off is in none', 'Conflicts' not in window.marks('Cat Hat'), window.marks('Cat Hat'))
        for key in ('f2', 'delete', 'space', 'alt+down'):
            page.click(*window.row('Robes'))
            page.keys(key, settle=0.3)
        check('no key changes one', len(window.there()) == 4, window.there())
        check('nor asks to', not page.js("!!document.querySelector('.mod-table .rename-place')"))

        shown = window.menu('Red Broom')
        window.picture('2-menu')
        check('its menu', shown[:2] == ['Open on CurseForge', 'Move to Stroma...'] and 'Show Conflicts' in shown, shown)
        window.pick('Move to Stroma...')
        check('asked, and with Cancel nothing moves', window.answer(False, 'question-1') and 'Red Broom' in window.there())
        window.menu('Red Broom')
        window.pick('Move to Stroma...')
        window.answer(True, 'question-2')
        window.picture('3-moved')
        check('moved: first in the list, on', window.names()[:1] == ['Red Broom'] and window.view()['entries'][0]['enabled'], window.names())
        check('its files left the folder', not (PLUGINS / 'BroomRed').exists()
              and (mods / 'Red Broom/Phoenix/Mods/BroomRed/BroomRed.uplugin').is_file(), 'files')
        check('told, with the way back', 'Move Back' in page.js('document.body.innerText'), window.notices())

        # by drag, between the two others
        start, over = window.row('Robes'), page.box('.mod-table [role=treeitem][data-name="My Robes"]')
        path = [start, (start[0] + 12, start[1] + 12), (over[0] + 200, over[1] + 4), (over[0] + 200, over[1] + 3)]
        page.move(*path[0])
        page.down()
        for at in path[1:]:
            page.move(*at, settle=0.2, buttons=1)
        window.picture('4-drag')
        page.up()
        window.answer(True, 'question-3')
        names = window.names()
        check('dropped where the line was', 'Robes' in names and names.index('Robes') + 1 == names.index('My Robes'), names)

        shown = window.menu('Robes')
        window.picture('5-back')
        check('its menu has the way back', 'Move Back to the Game...' in shown, shown)
        window.pick('Move Back to the Game...')
        window.answer(True, 'question-4')
        check('and it is there again', 'Robes' in window.there() and 'Robes' not in window.names()
              and (PAKS / '~mods/Robes_P.pak').is_file(), window.names())

        # the keyboard alone: the heading folds, all of them move by its menu
        page.click(*window.row(HEADING))
        folded = window.rows()
        page.keys('right', settle=0.3)
        check('the heading folds and opens', 'Spells' not in folded and 'Spells' in window.rows(), folded)
        page.keys('ctrl+left', settle=0.3)
        check('Ctrl+Left folds it too', 'Spells' not in window.rows(), window.rows())
        window.menu(HEADING)
        window.pick('Move All to Stroma...')
        window.answer(True, 'question-5')
        check('all moved, the group is gone', window.there() == [] and HEADING not in window.rows(), window.there())
        off = [e['name'] for e in window.view()['entries'] if not e['enabled']]
        check('the one the game had off is off', off == ['Cat Hat'], off)
        window.picture('6-end')
        said = page.js('document.body.innerText').count('Move Back')
        check('one way back is offered: the last', said == 1, said)
        page.keys('ctrl+s', settle=0.8)
    finally:
        print(stroma.close())
    print('GOOD' if not wrong else f'NOT GOOD: {len(wrong)}')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
