"""The Witcher 3's saves in the Saves & Settings view (#128), on test data and a hidden desktop: the game names a save's mods in
the file beside it, and a save is three files (`.sav`, `.json`, `.png`) that go together. The game isn't started.

    python tools/live/saves_witcher.py <folder with a save's three files> <a mod it was made with> [Stroma.exe]

The mod is one of the test library's (`testing/data/w3nlib`). Pictures go to `testing/runs/saves-witcher`. Ends with 1 when
something is another than expected.
"""
import json
import re
import shutil
import sys
import time
from pathlib import Path

import rough
from live import DATA, HIDDEN, ROOT, RUNS, Live, beside_the_game, on_hidden_desktop, picture, put_back_beside, user32, windows
from rough import check, until

NAME, PROFILE, OTHER = 'The Witcher 3', 'Save View', 'Save View Two'
KEPT = RUNS / 'saves-witcher'
MIDDLE = '(r => (r = r.getBoundingClientRect(), [r.x + Math.min(60, r.width / 2), r.y + r.height / 2]))'
ENTRY = "[...document.querySelectorAll('[role^=menuitem]')].find(e => e.innerText.trim().startsWith({}))"


def main() -> int:
    given, mod = Path(sys.argv[1]).resolve(), sys.argv[2]
    exe = Path(sys.argv[3]).resolve() if len(sys.argv) > 3 else ROOT / 'src-tauri/target/release/Stroma.exe'
    on_hidden_desktop(300)
    state = DATA / 'w3ndata/User/State.toml'
    was = state.read_text(encoding='utf-8')
    save = max(given.glob('*.sav'), key=lambda path: path.stat().st_mtime)
    trio = {f'{save.stem}{ending}': save.with_suffix(ending).read_bytes() for ending in ('.sav', '.json', '.png')}
    stroma = Live(exe, DATA / 'w3ndata', **{HIDDEN: '1'})
    game = next(game for game in stroma.ask('games') if game['name'] == NAME)
    setup, beside = Path(game['library']) / NAME, beside_the_game(Path(game['install']))
    page = stroma.page

    def ask(command: str, profile: str = PROFILE, **more):
        return stroma.ask(command, game=game['id'], profile=profile, **more)

    def saves_of(profile: str) -> Path:
        return next(folder for folder in (setup / 'Profiles' / profile / 'Saves').iterdir() if folder.is_dir())

    def there(profile: str) -> dict[str, bytes]:
        return {path.name: path.read_bytes() for path in saves_of(profile).iterdir() if path.is_file()}

    def shot(name: str) -> None:
        print('     picture:', picture(windows(stroma.process.pid)[0], KEPT / f'{name}.png'))

    def click(what: str, right: bool = False) -> bool:
        if not until(lambda: page.js(f'!!{what}'), 8):
            return False
        page.click(*page.js(f'{MIDDLE}({what})'), right=right)
        return True

    try:
        for profile in (PROFILE, OTHER):
            stroma.ask('create_profile', game=game['id'], profile=game['profile'], name=profile, copyOf=None)
            ask('set_own_folders', profile, name=profile, kind='saves', on=True, start='copy', off=None)
            for path in saves_of(profile).iterdir():
                shutil.rmtree(path) if path.is_dir() else path.unlink()
        for name, content in trio.items():
            (saves_of(PROFILE) / name).write_bytes(content)
        others = [name for name in (path.name for path in (setup / 'Mods').iterdir()) if name != mod]
        ask('set_mod_enabled', names=others, enabled=True)
        items = [item for kind in ask('saves_view')['kinds'] if kind['kind'] == 'saves' for item in kind['items']]
        check('the three files are one save', len(items) == 1, json.dumps(items)[:400])
        made = next(iter(ask('saves_made').values()), None)
        check('the mod that is off is named', bool(made) and made['off'] == [mod], made)

        # (Stroma opens with the profile's tab)
        stroma.close()
        tab = f"profile:{game['id']}|"
        state.write_text(re.sub(r'(?m)^active-tab = .*$', lambda _: f"active-tab = '{tab}{PROFILE}'", was.replace(f'{tab}Default"', f'{tab}{PROFILE}"', 1)),
                         encoding='utf-8')
        stroma = Live(exe, DATA / 'w3ndata', **{HIDDEN: '1'})
        page = stroma.page
        until(lambda: page.js("!!document.querySelector('[aria-label^=\"Saves & Settings\"]')"), 20)
        page.js("document.querySelector('[aria-label^=\"Saves & Settings\"]')?.click()")
        row = f"[...document.querySelectorAll('[role=treeitem]')].find(r => r.innerText.includes({json.dumps(save.stem)}))"
        said = until(lambda: page.js(f'(r => r && /1 mod off/.test(r.innerText) ? r.innerText : null)({row})'), 20)
        check('the view says it beside the save', bool(said), page.js('document.body.innerText.slice(0, 900)'))
        note = f"{row}.querySelector('.label-description.name')"
        check('and it can be read', page.js(f'(n => n.clientWidth >= Math.min(n.scrollWidth, 50))({note})'), page.js(f'[{note}.clientWidth, {note}.scrollWidth]'))
        shot('view')

        click(row, right=True)
        check('its menu has Copy To', click(ENTRY.format("'Copy To'")))
        time.sleep(0.5)
        shot('copy')
        check('with the other profile', click(ENTRY.format(json.dumps(OTHER))))
        check('all three files are copied', bool(until(lambda: there(OTHER) == trio, 10)), list(there(OTHER)))

        page.keys('Escape')
        click(row, right=True)
        check('its menu offers to turn the mod on', click(ENTRY.format("'Turn On'")))
        check('which it does', bool(until(lambda: not next(iter(ask('saves_made').values()))['off'], 10)))

        click(row)
        page.keys('Delete')
        # (a second question where the PC's Recycle Bin is off)
        for _ in range(2):
            if until(lambda: page.js("!!document.querySelector('[role=alertdialog]')"), 5):
                shot('delete')
                page.js("[...document.querySelectorAll('[role=alertdialog] .dialog-buttons button')].find(b => /Delete|Move/.test(b.innerText))?.click()")
                time.sleep(1)
        check('all three are deleted', bool(until(lambda: not there(PROFILE), 10)), list(there(PROFILE)))
        check('the copy stays', there(OTHER) == trio)
    finally:
        shot('end')
        # (it asks about the mod list the test changed, and closes once that is answered)
        for window in windows(stroma.process.pid):
            user32.PostMessageW(window, 0x10, 0, 0)
        if until(lambda: page.js("!!document.querySelector('[role=alertdialog]')"), 5):
            page.js("[...document.querySelectorAll('[role=alertdialog] .dialog-buttons button')].find(b => b.innerText.trim() === \"Don't Save\")?.click()")
            time.sleep(2)
        print('Stroma:', stroma.close())
        for profile in (PROFILE, OTHER):
            shutil.rmtree(setup / 'Profiles' / profile, ignore_errors=True)
        state.write_text(was, encoding='utf-8')
        if changed := put_back_beside(beside, Path(game['install'])):
            print("beside the game's program, put back:", changed)
    print('GOOD' if not rough.wrong else f'NOT GOOD: {rough.wrong}')
    return 1 if rough.wrong else 0


if __name__ == '__main__':
    sys.exit(main())
