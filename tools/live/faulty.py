"""The search for the faulty mod (#116) with the real Skyrim, on test data and a hidden desktop: a made-up mod whose plugin needs
one that isn't there, and another one whose plugin builds on that. Skyrim leaves the first one out and crashes at the second,
so that is the one to be found: without it the game runs.

    python tools/live/faulty.py [Stroma.exe]      # without: the release build in src-tauri/target

Goes through it as a user does: the entry in the Run menu, the card's buttons, the game started for each step, and answered by
whether it ended by itself. Keeps a picture of each step in `testing/runs/faulty`. Checks that the right mod is found, that Turn
Off turns it off in the list, and that the profile's list, saves and settings, and Skyrim's own, are as before.
"""
import json
import shutil
import struct
import sys
import time
from pathlib import Path

from live import DATA, HIDDEN, ROOT, RUNS, Live, compared, fingerprint, mute, on_hidden_desktop, picture, running, windows

EXE = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / 'src-tauri/target/release/Stroma.exe'
WORK, USER = RUNS / 'faulty', DATA / 'skytools/user'
SETUP = DATA / 'skytools/lib/Skyrim Special Edition'
PROFILE = SETUP / 'Profiles/Default'
LIST = PROFILE / 'Load order.toml'
OWN = [Path.home() / 'Documents/My Games/Skyrim Special Edition', Path.home() / 'AppData/Local/Skyrim Special Edition']
BROKEN, BUILDS_ON = 'Broken Test Mod', 'Builds on the Broken One'
#: A game that runs for this long counts as one without the problem.
RUNS_WELL = 25
wrong = []


def check(what: str, good: bool, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({shown})', flush=True)
    if not good:
        wrong.append(what)


def plugin(*masters: str) -> bytes:
    """A plugin file with nothing in it but the masters it needs."""
    def part(kind: bytes, data: bytes) -> bytes:
        return kind + struct.pack('<H', len(data)) + data

    parts = part(b'HEDR', struct.pack('<fII', 1.7, 0, 0x800)) + part(b'CNAM', b'test\0')
    for master in masters:
        parts += part(b'MAST', master.encode() + b'\0') + part(b'DATA', bytes(8))
    return b'TES4' + struct.pack('<IIIIHH', len(parts), 0, 0, 0, 44, 0) + parts


def make() -> None:
    entries = ''
    for name, file, master in ((BROKEN, 'Broken Test.esp', 'Not There.esm'), (BUILDS_ON, 'Builds On.esp', 'Broken Test.esp')):
        folder = SETUP / 'Mods' / name / 'Data'
        folder.mkdir(parents=True)
        (folder / file).write_bytes(plugin('Skyrim.esm', master))
        entries += f'[[entry]]\nmod = "{name}"\nenabled = true\n\n'
    text = LIST.read_text(encoding='utf-8')
    at = text.index('\n[[entry]]') + 1  # (the header names it too)
    LIST.write_text(text[:at] + entries + text[at:], encoding='utf-8')


class Search:
    def __init__(self, stroma: Live):
        self.stroma, self.page, self.pictures = stroma, stroma.page, 0

    def until(self, js: str, seconds: float = 20):
        end = time.time() + seconds
        while time.time() < end:
            if value := self.page.js(js):
                return value
            time.sleep(0.1)
        return None

    def title(self, seconds: float = 60) -> str:
        """What the search's card says, once it shows and isn't reading any more."""
        return self.until("(t => t && !document.querySelector('.fault-search .codicon-loading') ? t : '')"
                          "(document.querySelector('.fault-search h2')?.innerText)", seconds) or ''

    def text(self) -> str:
        return self.page.js("document.querySelector('.onboarding-a-card')?.innerText ?? ''")

    def click(self, label: str) -> bool:
        """Presses the visible button of the card that says so."""
        return bool(self.until(f"(b => b && !b.disabled && (b.click(), true))([...document.querySelectorAll('.onboarding-a-card "
                               f"button')].find(b => b.innerText.trim() === {json.dumps(label)}))", 10))

    def shot(self) -> None:
        self.pictures += 1
        picture(windows(self.stroma.process.pid)[0], WORK / f'{self.pictures}.png')

    def open(self) -> None:
        """Run > Find the Faulty Mod... in the menu bar."""
        for where, name in (('nav.menubar button', 'Run'), ('[role^=menuitem]', 'Find the Faulty Mod')):
            at = self.until(f"(at => at < 0 ? null : [at])([...document.querySelectorAll({json.dumps(where)})]"
                            f".findIndex(e => e.innerText.trim().startsWith({json.dumps(name)})))", 8)
            check(f'the menu has {name}', bool(at))
            if at:
                self.page.click(*self.page.centre(where, at[0]), settle=0.6)

    def play(self) -> bool:
        """Starts the game from the card; whether it ended by itself."""
        self.click('Start the Game') or self.click('Start Again')
        end = time.time() + 180
        while not running('SkyrimSE.exe'):
            if time.time() > end:
                raise SystemExit(f'the game did not start: {self.text()}')
            for label in ('Play Anyway', 'Play'):  # (what the launch asks about on the way)
                self.page.js(f"[...document.querySelectorAll('.onboarding-a-footer button')].find(b => b.innerText.trim() === "
                             f"{json.dumps(label)})?.click()")
            time.sleep(0.5)
        process, since = running('SkyrimSE.exe')[0], time.time()
        while process.is_running() and time.time() < since + RUNS_WELL:
            mute(process.pid)
            time.sleep(1)
        ended = not process.is_running()
        print(f'     the game {"ended by itself" if ended else "ran"} ({time.time() - since:.0f} s)')
        if not ended:
            process.kill()
        return ended


def main() -> int:
    on_hidden_desktop(1500)
    shutil.rmtree(WORK, ignore_errors=True)
    (WORK / 'kept').mkdir(parents=True)
    shutil.copy2(LIST, WORK / 'kept')
    before = {folder: fingerprint(folder) for folder in [*OWN, PROFILE / 'Saves', PROFILE / 'Settings'] if folder.is_dir()}
    make()
    stroma = Live(EXE, USER, **{HIDDEN: '1'})
    try:
        search = Search(stroma)
        listed = LIST.read_bytes()
        search.open()
        check('the card opens', search.title() == 'Find the Faulty Mod', search.title(1))
        search.shot()
        asked = 0
        while search.title() not in ('', "It Isn't One of Your Mods") and not search.title().startswith('It') and asked < 12:
            asked += 1
            print(f'{search.title()}: {search.text()!r}'[:700])
            ended = search.play()
            check('it asks once the game has ended', bool(search.until(
                "document.querySelector('.fault-search h2')?.innerText === 'Was the Problem There?'", 40)), search.text()[:200])
            search.shot()
            search.click("It's Still There" if ended else "It's Gone")
            search.until("document.querySelector('.fault-search h2')?.innerText !== 'Was the Problem There?'", 10)
        check('it finds the mod', search.title(5) == f"It's '{BUILDS_ON}'", search.text()[:300])
        search.shot()
        check('the list is as it was while it searched', LIST.read_bytes() == listed)
        search.click('Turn Off')
        time.sleep(4)
        search.shot()
        view = stroma.ask('game_view', game=stroma.ask('games')[0]['id'], profile='Default')
        off = [entry['name'] for entry in view['entries'] if entry['name'] in (BROKEN, BUILDS_ON) and not entry['enabled']]
        check('Turn Off turns it off in the list', off == [BUILDS_ON], off)
        check('nothing of the search is left',
              not (PROFILE / 'Fault Search.toml').exists() and not (SETUP / 'Generated/Fault Search').exists())
    finally:
        print('Stroma:', stroma.close())
        for process in running('SkyrimSE.exe'):
            process.kill()
        for name in (BROKEN, BUILDS_ON):
            shutil.rmtree(SETUP / 'Mods' / name, ignore_errors=True)
        shutil.copy2(WORK / 'kept' / LIST.name, LIST)
    for folder, was in before.items():
        changes = compared(was, fingerprint(folder))
        check(f'{folder.name} as before', not any(changes.values()), changes)
    print('GOOD' if not wrong else f'NOT GOOD: {wrong}')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
