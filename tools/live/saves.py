"""What each save was made with (#128), with Skyrim, on test data and a hidden desktop: the notes a run leaves, what the Saves &
Settings view says of them, and turning the mods on again there.

    python tools/live/saves.py [Stroma.exe]       # without: the release build in src-tauri/target

A save is "written" by laying a copy of one into the profile's own saves while the game runs: hidden, the game takes no keys.
Then: a mod off, one with another version, one renamed; Stroma ended hard during a run. The start with the mod off copies the
save first: the copy is looked at in the view, copied back from its menu and deleted with the keyboard.
Pictures go to `testing/runs/saves`. Ends with 1 when something is another than expected.
"""
import json
import shutil
import sys
import time
from pathlib import Path

import rough
from live import ROOT, RUNS, beside_the_game, on_hidden_desktop, picture, put_back_beside, running, windows
from rough import EXES, SETUPS, SKYRIM, Session, check, until

GAME = SETUPS[SKYRIM][1] / SKYRIM
PROFILE = GAME / 'Profiles/Default'
SAVES = PROFILE / 'Saves/Saves'
NOTES = GAME / 'Save Notes.toml'
COPIES = GAME / 'Save Copies'
KEPT = RUNS / 'saves'
OFF, OTHER = 'SkyUI', 'Address Library'
ROW = "[...document.querySelectorAll('[role=treeitem]')].find(r => r.innerText.includes({}))"


def write_save(name: str) -> Path:
    """A save as the game would write it now."""
    path = SAVES / f'{name}.ess'
    path.write_bytes(next(iter(sorted((KEPT / 'before/Saves/Saves').glob('*.ess')))).read_bytes())
    return path


def main() -> int:
    exe = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / 'src-tauri/target/release/Stroma.exe'
    on_hidden_desktop(900)
    rough.make_data()
    shutil.rmtree(KEPT, ignore_errors=True)
    shutil.copytree(PROFILE, KEPT / 'before')
    NOTES.unlink(missing_ok=True)
    shutil.rmtree(COPIES, ignore_errors=True)
    install = rough.installs()[0]
    beside = beside_the_game(install)
    session = Session(exe)
    game = session.games[SKYRIM]['id']

    def ask(command: str, **more):
        return session.stroma.ask(command, game=game, profile='Default', **more)

    def made() -> dict:
        return {Path(path).stem: then for path, then in ask('saves_made').items()}

    def shot(name: str) -> None:
        print('     picture:', picture(windows(session.stroma.process.pid)[0], KEPT / f'{name}.png'))

    def menu_of(row: str) -> None:
        """Right-clicks the row."""
        page.click(*page.js(f"(r => (r = r.getBoundingClientRect(), [r.x + 60, r.y + r.height / 2]))({row})"), right=True)

    def click_entry(name: str) -> bool:
        """Clicks the menu's entry `name`, once it shows."""
        entry = f"[...document.querySelectorAll('[role^=menuitem]')].find(e => e.innerText.trim().startsWith({json.dumps(name)}))"
        if not until(lambda: page.js(f'!!{entry}'), 5):
            return False
        page.click(*page.js(f"(r => (r = r.getBoundingClientRect(), [r.x + r.width / 2, r.y + r.height / 2]))({entry})"))
        return True

    def copies() -> None:
        """The copy that the start with a mod off made: in the view, back into the saves, and deleted."""
        there = ask('saves_view')['copies']
        check('that start copied the save made with the mod', [copy['name'] for copy in there] == ['Made One.ess'], there)
        # (the rows after the group's own; the save itself is above it)
        rows = "(all => all.slice(all.findIndex(r => r.innerText.includes('Copies'))))([...document.querySelectorAll('[role=treeitem]')])"
        row = f"{rows}.find(r => r.innerText.includes('Made One'))"
        check('the view has it', bool(until(lambda: page.js(f'!!{row}'), 10)))
        (SAVES / 'Made One.ess').unlink()
        menu_of(row)
        check('its menu has Copy To', click_entry('Copy To'))
        time.sleep(0.5)
        shot('copy')
        check('with the profile it is for', click_entry('Default'))
        same = lambda: (SAVES / 'Made One.ess').is_file() and (SAVES / 'Made One.ess').read_bytes() == Path(there[0]['path']).read_bytes()
        check('the save is back as it was', bool(until(same, 10)))
        page.click(*page.js(f"(r => (r = r.getBoundingClientRect(), [r.x + 60, r.y + r.height / 2]))({row})"))
        page.keys('Delete')
        # (a second question where the PC's Recycle Bin is off)
        for _ in range(2):
            if until(lambda: page.js("!!document.querySelector('[role=alertdialog]')"), 5):
                shot('delete')
                page.js("[...document.querySelectorAll('[role=alertdialog] .dialog-buttons button')].find(b => /Delete|Move/.test(b.innerText))?.click()")
                time.sleep(1)
        check('deleted, its folder and the group are gone', bool(until(lambda: not COPIES.exists() and not page.js(f'!!{row}'), 10)), list(COPIES.rglob('*')))
        check('the save that is played stays', (SAVES / 'Made One.ess').is_file())

    mods = {mod.name for mod in (GAME / 'Mods').iterdir()}
    renamed = None
    info = GAME / 'Mods' / OTHER / 'Mod.toml'
    try:
        check('the mods it needs are there', {OFF, OTHER} <= mods, mods)
        info_before = info.read_bytes()
        session.play(SKYRIM)
        write_save('Made One')
        session.end(SKYRIM)
        time.sleep(3)
        one = made()
        check('only the save of this run has a note', set(one) == {'Made One'}, one)
        check('nothing is different yet', not any(one['Made One'][what] for what in ('off', 'gone', 'changed', 'added', 'reordered')), one)

        ask('set_mod_enabled', names=[OFF], enabled=False)
        text = info_before.decode('utf-8')
        line = next((line for line in text.splitlines() if line.startswith('version =')), None)
        info.write_text(text.replace(line, 'version = "0.0.1"') if line else 'version = "0.0.1"\n' + text, encoding='utf-8')
        other = next(name for name in sorted(mods) if name not in (OFF, OTHER))
        renamed = (other, f'{other} Renamed')
        ask('rename_mod', old=other, new=renamed[1])
        two = made()['Made One']
        check('the mod that is off is named', two['off'] == [OFF], two)
        check('the other version is named', [change['name'] for change in two['changed']] == [OTHER], two)
        check('the renamed one is the same mod', not two['gone'] and not two['added'], two)

        session.launch(SKYRIM, 'cut')
        session.answer('cut')
        session.plays(SKYRIM)
        write_save('Made Two')
        session.kill()
        for process in running(EXES[SKYRIM]):
            process.kill()
        time.sleep(3)
        session.open()
        three = until(lambda: (found := made()) and 'Made Two' in found and found, 20) or made()
        check('a run that ended without Stroma is noted at its next start', set(three) == {'Made One', 'Made Two'}, three)
        check('with its own list', three.get('Made Two', {}).get('off') == [], three)

        page = session.stroma.page
        tab = f"[...document.querySelectorAll('[role=tab]')].find(t => t.innerText.trim() === {json.dumps(SKYRIM)})"
        page.js(f'{tab}?.click()')
        time.sleep(1)
        page.js("[...document.querySelectorAll('[aria-label]')].find(e => e.getAttribute('aria-label').startsWith('Saves & Settings'))?.click()")
        row = ROW.format("'Made One'")
        said = until(lambda: page.js(f"(r => r && /mod off/.test(r.innerText) ? r.innerText : null)({row})"), 20)
        check('the view says it beside the save', bool(said), said or page.js('document.body.innerText.slice(0, 600)'))
        shot('view')
        box = page.js(f"(r => r && (r = r.getBoundingClientRect(), [r.x + 60, r.y + r.height / 2]))({row})")
        if box:
            page.js(f"{row}.dispatchEvent(new MouseEvent('contextmenu', {{bubbles: true, cancelable: true, clientX: {box[0]}, clientY: {box[1]}, button: 2}}))")
            entry = "[...document.querySelectorAll('[role^=menuitem]')].find(e => e.innerText.includes('Turn On'))"
            check('its menu offers to turn it on', bool(until(lambda: page.js(f'!!{entry}'), 5)))
            shot('menu')
            at = page.js(f"(r => (r = r.getBoundingClientRect(), [r.x + r.width / 2, r.y + r.height / 2]))({entry})")
            page.click(*at)
            check('which it does', bool(until(lambda: not made()['Made One']['off'], 10)), made()['Made One'])
        copies()
    finally:
        for process in running(EXES[SKYRIM]):
            process.kill()
        time.sleep(3)
        if renamed and (GAME / 'Mods' / renamed[1]).exists():
            ask('rename_mod', old=renamed[1], new=renamed[0])
        info.write_bytes(info_before)
        if NOTES.exists():
            shutil.copy2(NOTES, KEPT)
        print('Stroma:', session.stroma.close())
        shutil.rmtree(PROFILE)
        shutil.copytree(KEPT / 'before', PROFILE)
        NOTES.unlink(missing_ok=True)
        shutil.rmtree(COPIES, ignore_errors=True)
        if changed := put_back_beside(beside, install):
            print("beside the game's program, put back:", changed)
    print('GOOD' if not rough.wrong else f'NOT GOOD: {rough.wrong}')
    return 1 if rough.wrong else 0


if __name__ == '__main__':
    sys.exit(main())
