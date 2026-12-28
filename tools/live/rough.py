"""Rough handling (#126): what a user or a crash does at a bad moment, with Skyrim and The Witcher 3, on test data and a hidden
desktop. After each: only what was asked for is running, the profiles are as before, and the next start works.

    python tools/live/rough.py [Stroma.exe]       # without: the release build in src-tauri/target
        --only twice --only killed                # only these: twice, two, killed, preparing, switched

twice       Play pressed twice at once: the game runs once, and the second says why it doesn't
two         both games at once, each with its own mods, ended one after the other
killed      Stroma ended hard while a game runs: the next Stroma knows the game, and what it does when that ends is as ever
preparing   Stroma ended hard while it makes the mods ready, at several moments: the next start plays them all
switched    a mod turned off and Play pressed in the same moment: the game gets the list as it is then
"""
import argparse
import json
import shutil
import sys
import time
from pathlib import Path

from live import DATA, HIDDEN, ROOT, RUNS, Live, compared, fingerprint, mute, on_hidden_desktop, running, windows

SKYRIM, WITCHER = 'Skyrim Special Edition', 'The Witcher 3'
EXES = {SKYRIM: 'SkyrimSE.exe', WITCHER: 'witcher3.exe'}
#: Their test setups: the user data and the library of each.
SETUPS = {SKYRIM: (DATA / 'skytools/user', DATA / 'skytools/lib'), WITCHER: (DATA / 'w3ndata', DATA / 'w3nlib')}
HOME = Path.home()
OWN = [HOME / 'Documents/My Games' / SKYRIM, HOME / 'AppData/Local' / SKYRIM, HOME / 'Documents' / WITCHER]
#: The user data with both libraries, made anew for each run.
BOTH = DATA / 'rough'
KEPT = RUNS / 'rough'
WAYS = {}
wrong = []


def check(what: str, good: bool, shown='') -> bool:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({str(shown)[:300]})', flush=True)
    if not good:
        wrong.append(what)
    return good


def until(what, seconds: float = 60):
    """What `what` answers, once it is something."""
    end = time.time() + seconds
    while not (found := what()) and time.time() < end:
        time.sleep(0.2)
    return found


def beside_the_games() -> dict[Path, bytes]:
    """Stroma's note in each game's folder, and the DLL beside it: which mods the game gets when it is started without Stroma."""
    found = {}
    for data, _ in SETUPS.values():
        games = (data / 'User/Games.toml').read_text(encoding='utf-8')
        install = Path(next(line for line in games.splitlines() if line.startswith('install')).split("'")[1])
        for note in install.rglob('StromaVFS.toml'):
            found |= {file: file.read_bytes() for file in (note, *note.parent.glob('*.dll')) if file.stat().st_size < 1 << 24}
    return found


def make_data() -> None:
    shutil.rmtree(BOTH, ignore_errors=True)
    shutil.copytree(SETUPS[SKYRIM][0] / 'User', BOTH / 'User')
    for name in ('Libraries.toml', 'Games.toml'):
        more = (SETUPS[WITCHER][0] / 'User' / name).read_text(encoding='utf-8').splitlines()
        first = next(at for at, line in enumerate(more) if line.startswith('['))
        with (BOTH / 'User' / name).open('a', encoding='utf-8') as file:
            file.write('\n' + '\n'.join(more[first:]) + '\n')


class Session:
    """A Stroma with both games, and what is done with it."""

    def __init__(self, exe: Path):
        self.exe = exe
        self.open()

    def open(self) -> None:
        self.stroma = Live(self.exe, BOTH, **{HIDDEN: '1'})
        self.stroma.page._socket().settimeout(300)
        self.games = {game['name']: game for game in self.stroma.ask('games')}

    def kill(self) -> None:
        """As a crash ends it: its windows go with it."""
        self.stroma.process.kill()
        self.stroma.process.wait(20)
        time.sleep(3)  # (its page's processes let the port go)

    def launch(self, name: str, slot: str) -> None:
        """Asks for it without waiting; the answer comes to `answer`."""
        said = {'updated': True, 'anyway': True, 'unfit': True}
        ask = json.dumps({'game': self.games[name]['id'], 'profile': 'Default', 'said': said})
        self.stroma.page.js(f"(window.asked ??= {{}}, delete asked[{json.dumps(slot)}], window.__TAURI_INTERNALS__.invoke('launch_game', {ask})"
                            f".then(v => asked[{json.dumps(slot)}] = v, e => asked[{json.dumps(slot)}] = {{refused: e.message || e}}), true)")

    def answer(self, slot: str, seconds: float = 200) -> dict:
        return until(lambda: self.stroma.page.js(f'window.asked?.[{json.dumps(slot)}] ?? null'), seconds) or {}

    def play(self, name: str) -> bool:
        """Starts it as usual; whether it plays with its mods."""
        self.launch(name, 'play')
        answer = self.answer('play')
        return check(f'{name} starts', answer.get('kind') == 'started', answer) and self.plays(name)

    def plays(self, name: str) -> bool:
        process = until(lambda: running(EXES[name]), 40)
        if not check(f'{name} runs once', len(process or []) == 1, process):
            return False
        mute(process[0].pid)
        shown = until(lambda: windows(process[0].pid, untitled=True), 90)
        inside = [Path(part.path).name.lower() for part in process[0].memory_maps()] if process[0].is_running() else []
        return check(f'{name} shows a window, with Stroma in it', bool(shown) and 'stromavfs.dll' in inside, (shown, len(inside)))

    def known(self) -> set[str]:
        """The games Stroma calls running."""
        ids = {game['id']: name for name, game in self.games.items()}
        return {ids.get(one['game'], one['game']) for one in self.stroma.ask('running_games')}

    def end(self, name: str) -> None:
        for process in running(EXES[name]):
            process.kill()
        check(f'Stroma sees that {name} has ended', bool(until(lambda: name not in self.known(), 60)), self.known())


def way(test):
    WAYS[test.__name__] = test
    return test


@way
def twice(session: Session) -> None:
    session.launch(SKYRIM, 'one')
    session.launch(SKYRIM, 'two')
    answers = [session.answer(slot) for slot in ('one', 'two')]
    check('one starts, the other is refused', sorted('refused' in answer for answer in answers) == [False, True], answers)
    print('     it says:', next((answer['refused'] for answer in answers if 'refused' in answer), None))
    session.plays(SKYRIM)
    session.launch(SKYRIM, 'three')
    answer = session.answer('three')
    check('a third one while it runs is refused too', 'refused' in answer, answer)
    print('     it says:', answer.get('refused'))
    session.end(SKYRIM)


@way
def two(session: Session) -> None:
    if session.play(SKYRIM):
        session.play(WITCHER)
        check('Stroma knows both', session.known() == {SKYRIM, WITCHER}, session.known())
    session.end(SKYRIM)
    check('the other goes on', bool(running(EXES[WITCHER])) and session.known() == {WITCHER}, session.known())
    session.end(WITCHER)


@way
def killed(session: Session) -> None:
    session.play(SKYRIM)
    session.kill()
    check('the game goes on without Stroma', bool(running(EXES[SKYRIM])))
    session.open()
    check('the next Stroma knows that it runs', bool(until(lambda: SKYRIM in session.known(), 15)), session.known())
    session.launch(SKYRIM, 'again')
    check('and starts no second one', 'refused' in session.answer('again') and len(running(EXES[SKYRIM])) == 1)
    session.end(SKYRIM)
    session.play(SKYRIM)
    session.end(SKYRIM)


@way
def preparing(session: Session) -> None:
    for name, moments in ((WITCHER, (0.3, 1, 2.5)), (SKYRIM, (0.3, 1))):
        for moment in moments:
            session.launch(name, 'cut')
            time.sleep(moment)
            session.kill()
            started = running(EXES[name])
            print(f'     {name}: cut off after {moment} s, the game {"had started" if started else "had not started"}')
            for process in started:
                process.kill()
            session.open()
        session.play(name)
        session.end(name)


@way
def switched(session: Session) -> None:
    game, mod = session.games[SKYRIM]['id'], 'SkyUI'
    index = SETUPS[SKYRIM][1] / SKYRIM / 'Generated/Launch Index.bin'
    for on in (False, True):
        ask = json.dumps({'game': game, 'profile': 'Default', 'names': [mod], 'enabled': on})
        session.stroma.page.js(f"(window.__TAURI_INTERNALS__.invoke('set_mod_enabled', {ask}), true)")
        session.launch(SKYRIM, 'switched')
        check(f'it starts with {mod} just turned {"on" if on else "off"}', session.answer('switched').get('kind') == 'started')
        session.plays(SKYRIM)
        held = index.read_bytes()
        has = any(f'Mods\\{mod}'.encode(kind) in held for kind in ('utf-8', 'utf-16-le'))
        check(f'the game {"has" if on else "does not have"} its files', has == on)
        session.end(SKYRIM)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('stroma', nargs='?', type=lambda path: Path(path).resolve(), default=ROOT / 'src-tauri/target/release/Stroma.exe')
    parser.add_argument('--only', action='append', choices=list(WAYS))
    args = parser.parse_args()
    on_hidden_desktop(1800)
    make_data()
    shutil.rmtree(KEPT, ignore_errors=True)
    watched = {name: library / name / 'Profiles' for name, (_, library) in SETUPS.items()}
    for name, folder in watched.items():
        shutil.copytree(folder, KEPT / name)
    before = {folder: fingerprint(folder) for folder in [*OWN, *watched.values()]}
    beside = beside_the_games()
    session = Session(args.stroma)
    try:
        for name in args.only or WAYS:
            print(f'== {name}')
            WAYS[name](session)
    finally:
        for exe in EXES.values():
            for process in running(exe):
                process.kill()
        time.sleep(3)
        try:
            print('Stroma:', session.stroma.close())
        except Exception as error:  # noqa: BLE001 (it is gone: what comes next matters more)
            print('Stroma could not be closed:', error)
    now = beside_the_games()
    check("what is beside the games' programs is as before", now == beside, [str(file) for file in now if now[file] != beside.get(file)])
    for file in now.keys() - beside.keys():
        file.unlink()
    for file, was in beside.items():
        if now.get(file) != was:
            file.write_bytes(was)
    for folder, was in before.items():
        changes = compared(was, fingerprint(folder))
        if folder in watched.values():  # (the game's own settings there are its to change, and an order put back needs no kept one)
            changes = {what: [file for file in files if '\\Settings\\' not in str(file) and 'Load order (saved)' not in str(file)] for what, files in changes.items()}
        check(f'{folder.relative_to(folder.anchor)} as before', not any(changes.values()), changes)
    print('GOOD' if not wrong else f'NOT GOOD: {wrong}')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
