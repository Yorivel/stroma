"""An update of Crimson Desert rehearsed (#110): an older version of the game in a Steam library made up for it, played through
Stroma with a list of mods, then the installed version's files put in as Steam would, and played again. The user's game is only
read, the saves and settings are a profile's own.

    python tools/live/gameupdate.py --root <folder> --library <a Crimson Desert folder in a library> [--profile Default]
        --only old --only new     only these: old, swap, new, outside, back

<root> has the older version in `steamapps/common/Crimson Desert`, fetched with DepotDownloader, and in `depotcache` the lists of both
builds' files: DepotDownloader's `.DepotDownloader/<depot>_<manifest>.manifest` and Steam's own are the same.

old       the older version starts with the mods, without a question
swap      what the installed version has otherwise goes in, the older files to <root>/old; and Steam's note of the build
new       Stroma says what was updated, asks each time until the answer is to play, and makes its files anew
outside   the exe started without Stroma after the update
back      the older version again, for another round
"""
import argparse
import json
import os
import re
import shutil
import sys
import time
import tomllib
from pathlib import Path

from live import DATA, HIDDEN, ROOT, RUNS, Live, compared, fingerprint, mute, on_hidden_desktop, picture, running, windows

NAME, EXE, APP, DEPOT = 'Crimson Desert', 'CrimsonDesert.exe', 3321460, 3321461
WORK, KEPT = DATA / 'gameupdate', RUNS / 'gameupdate'
LIBRARY = WORK / 'lib' / NAME
ID = 'e5f0a1b2c3d44e5f8a9b0c1d2e3f4a5b'
OWN = Path(os.environ['LOCALAPPDATA']) / 'Pearl Abyss/CD/save'
#: A mod made up for the mark an update leaves, and the file of the game it replaces.
MARKED, REPLACED = 'Rehearsal - replaces a file of the game', Path('meta/0.paver')
#: What isn't Steam's in the installed game's folder, or not of the game itself.
NOT_THE_GAMES = {'stromavfs.toml', 'pdh.dll'}
WAYS = {}
wrong = []


def check(what: str, good: bool, shown='') -> bool:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({str(shown)[:500]})', flush=True)
    if not good:
        wrong.append(what)
    return good


def way(test):
    WAYS[test.__name__] = test
    return test


def toml_path(path: Path) -> str:
    return f"'{path}'"


def steam_says(root: Path, installed: Path, build: str) -> None:
    """The library as Steam has it, with the game's build and which list of files is the build's."""
    record = (installed.parents[1] / f'appmanifest_{APP}.acf').read_text(encoding='utf-8')
    new = re.search(rf'"{DEPOT}"\s*\{{\s*"manifest"\s*"(\d+)"', record)[1]
    lists = [path.stem.split('_')[1] for path in (root / 'depotcache').glob(f'{DEPOT}_*.manifest')]
    manifest = new if build == 'new' else next(one for one in lists if one != new)
    apps = root / 'steamapps'
    path = str(root).replace('\\', '\\\\')
    (apps / 'libraryfolders.vdf').write_text(f'"libraryfolders"\n{{\n\t"0"\n\t{{\n\t\t"path"\t\t"{path}"\n\t\t"apps"\n\t\t{{\n\t\t\t"{APP}"\t\t"1"\n\t\t}}\n\t}}\n}}\n')
    (apps / f'appmanifest_{APP}.acf').write_text(
        f'"AppState"\n{{\n\t"appid"\t\t"{APP}"\n\t"name"\t\t"{NAME}"\n\t"StateFlags"\t\t"4"\n\t"installdir"\t\t"{NAME}"\n'
        f'\t"buildid"\t\t"{build}"\n\t"InstalledDepots"\n\t{{\n\t\t"{DEPOT}"\n\t\t{{\n\t\t\t"manifest"\t\t"{manifest}"\n\t\t}}\n\t}}\n}}\n')


def make_data(library: Path, profile: str, game: Path) -> None:
    """A library with a copy of the mods and one profile of them, and user data that knows no other."""
    if WORK.exists():
        return
    shutil.copytree(library / 'Mods', LIBRARY / 'Mods')
    (LIBRARY / 'Profiles/Default').mkdir(parents=True)
    shutil.copyfile(library / 'Profiles' / profile / 'Load order.toml', LIBRARY / 'Profiles/Default/Load order.toml')
    for name in ('Game Output', 'Generated', 'Downloads'):
        (LIBRARY / name).mkdir()
    (LIBRARY / 'Game.toml').write_text(f'store = "steam"\napp-id = {APP}\nprofile = "Default"\n', encoding='utf-8')
    user = WORK / 'user/User'
    user.mkdir(parents=True)
    like = (DATA / 'w3ndata/User/Libraries.toml').read_text(encoding='utf-8')
    volume = next(line for line in like.splitlines() if line.startswith('volume'))
    lib = LIBRARY.parent
    (user / 'Libraries.toml').write_text(
        f"[[library]]\nid = \"{ID}\"\n{volume}\npath = {toml_path(lib.relative_to(lib.anchor))}\nlast-found = {toml_path(lib)}\n", encoding='utf-8')
    for file in (DATA / 'w3nlib').iterdir():  # (what says that a folder is a library)
        if file.is_file():
            text = file.read_text(encoding='utf-8')
            (lib / file.name).write_text(text.replace('0123456789abcdef0123456789abcdef', ID), encoding='utf-8')
    (user / 'Games.toml').write_text(f'[games."{ID}/{NAME}"]\ninstall = {toml_path(game)}\n', encoding='utf-8')
    (user / 'State.toml').write_text(
        f'explained = ["launch"]\ntabs = ["home", "profile:{ID}/{NAME}|Default"]\n'
        f'active-tab = "profile:{ID}/{NAME}|Default"\nlast-version = "0.65.0"\n', encoding='utf-8')


class Rehearsal:
    def __init__(self, exe: Path, root: Path, installed: Path):
        self.exe, self.root, self.installed = exe, root, installed
        self.game = root / 'steamapps/common' / NAME
        self.stroma = self.suspect = None

    def open(self) -> None:
        self.stroma = Live(self.exe, WORK / 'user', **{HIDDEN: '1', 'STROMA_STEAM': str(self.root)})
        self.stroma.page._socket().settimeout(900)
        found = [game for game in self.stroma.ask('games') if game['name'] == NAME]
        check('Stroma has the game', len(found) == 1, found)
        self.id = found[0]['id']

    def close(self) -> None:
        for process in running(EXE):
            if Path(process.exe()).is_relative_to(self.root):
                process.kill()
        time.sleep(3)
        if self.stroma:
            print('Stroma:', self.stroma.close())
        self.stroma = None

    def own_folders(self) -> None:
        for kind in ('saves', 'settings'):
            if not (LIBRARY / 'Profiles/Default' / kind.capitalize()).exists():
                self.stroma.ask('set_own_folders', game=self.id, profile='Default', name='Default', kind=kind, on=True, start='copy', off=None)

    def launch(self, **said) -> dict:
        answer = {'updated': False, 'anyway': True, 'unfit': True} | said
        since = time.time()
        got = self.stroma.ask('launch_game', game=self.id, profile='Default', said=answer)
        print(f'launch ({time.time() - since:.0f} s): {json.dumps(got, ensure_ascii=False)[:3000]}', flush=True)
        return got

    def watch(self, name: str, seconds: int = 75) -> bool:
        """The game that was started, until it has shown something for a while."""
        end = time.time() + 60
        while not running(EXE) and time.time() < end:
            time.sleep(0.5)
        if not check(f'{name}: the game runs', len(running(EXE)) == 1):
            return False
        pid = running(EXE)[0].pid
        mute(pid)
        for at in range(seconds // 25):
            time.sleep(25)
            if not check(f'{name}: it still runs after {25 * (at + 1)} s', bool(running(EXE))):
                return False
            shown = windows(pid, untitled=True)
            print('     picture:', picture(shown[0], KEPT / f'{name}-{at + 1}.png') if shown else 'no window', flush=True)
        if self.stroma:
            print('     Stroma says:', json.dumps(self.stroma.ask('running_games'), ensure_ascii=False)[:900])
        for process in running(EXE):
            process.kill()
        time.sleep(4)
        shutil.copyfile(LIBRARY / 'Generated/Session.log', KEPT / f'{name}.log')
        return True

    def made(self) -> dict[str, str]:
        return fingerprint(LIBRARY / 'Generated/Launch Files') | fingerprint(LIBRARY / 'Generated/Files')


@way
def old(it: Rehearsal) -> None:
    # (a round before this one ended with the installed version: going back to the older one would be an update too)
    for known in (LIBRARY / 'Generated/Game Version.toml', LIBRARY / 'Update notes.toml', LIBRARY / 'Generated/Packed Files.toml', WORK / f'user/User/Builds/{APP}.toml'):
        known.unlink(missing_ok=True)
    # (never turned on: the game wouldn't start with it, and a mod that is off gets the mark too)
    (LIBRARY / 'Mods' / MARKED / REPLACED).parent.mkdir(parents=True, exist_ok=True)
    (LIBRARY / 'Mods' / MARKED / REPLACED).write_text('made up')
    it.open()
    it.own_folders()
    got = it.launch()
    if check('the older version starts without a question', got.get('kind') == 'started', got.get('kind')):
        it.watch('old')
    (KEPT / 'old.made').write_text(json.dumps(it.made()))
    (KEPT / 'old.view').write_text(json.dumps(it.stroma.ask('game_view', game=it.id, profile='Default'), indent=1))
    marks = LIBRARY / 'Update notes.toml'
    packed = tomllib.loads((LIBRARY / 'Generated/Packed Files.toml').read_text(encoding='utf-8'))['files']
    check("the game's own copies of packed files are noted", len(packed) > 0)
    shutil.copyfile(LIBRARY / 'Generated/Packed Files.toml', KEPT / 'packed-old.toml')
    print('     noted:', len(packed), 'packed files, of', len({name for own in packed.values() for name in own['mods']}), 'mods')
    check('no mod is marked before the update', not marks.exists() or MARKED not in marks.read_text(encoding='utf-8'))
    it.close()


@way
def longer(it: Rehearsal) -> None:
    """Whatever version is there, watched until it must be in its menu: with the mods, then with all of them off. With a
    `--suspect`: without that mod, then with only that one."""
    it.open()
    it.own_folders()
    mods = [mod.name for mod in (LIBRARY / 'Mods').iterdir()]
    rounds = {'without': ([it.suspect], []), 'only': (mods, [it.suspect])} if it.suspect else {'longer': ([], []), 'bare': (mods, [])}
    for name, (off, on) in rounds.items():
        for names, enabled in ((off, False), (on, True)):
            if names:
                it.stroma.ask('set_mod_enabled', game=it.id, profile='Default', names=names, enabled=enabled)
        got = it.launch(updated=True)
        if check(f'{name}: it starts', got.get('kind') == 'started', got.get('kind')):
            it.watch(name, 100)
    it.close()


@way
def swap(it: Rehearsal) -> None:
    kept, moved = it.root / 'old', []
    for new in it.installed.rglob('*'):
        rel = new.relative_to(it.installed)
        if not new.is_file() or rel.name.lower() in NOT_THE_GAMES or rel.suffix.lower() == '.asi' or 'logs' in str(rel):
            continue
        there = it.game / rel
        if there.is_file() and there.stat().st_size == new.stat().st_size and same(there, new):
            continue
        if there.is_file():
            (kept / rel).parent.mkdir(parents=True, exist_ok=True)
            there.replace(kept / rel)
        there.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(new, there)
        moved.append(str(rel))
    gone = [file.relative_to(it.game) for file in it.game.rglob('*') if file.is_file()]
    gone = [rel for rel in gone if not (it.installed / rel).exists() and rel.name.lower() not in NOT_THE_GAMES]
    for rel in gone:
        (kept / rel).parent.mkdir(parents=True, exist_ok=True)
        (it.game / rel).replace(kept / rel)
        moved.append(str(rel))
    (it.root / 'swapped.json').write_text(json.dumps(moved))
    steam_says(it.root, it.installed, 'new')
    print(len(moved), 'files are the installed version\'s:', moved[:12], len(gone), 'of them gone:', [str(rel) for rel in gone[:8]])


def same(one: Path, other: Path) -> bool:
    with one.open('rb') as a, other.open('rb') as b:
        while True:
            left, right = a.read(1 << 24), b.read(1 << 24)
            if left != right:
                return False
            if not left:
                return True


@way
def new(it: Rehearsal) -> None:
    before = json.loads((KEPT / 'old.made').read_text())
    it.open()
    (KEPT / 'new.view').write_text(json.dumps(it.stroma.ask('game_view', game=it.id, profile='Default'), indent=1))
    marks = LIBRARY / 'Update notes.toml'
    end = time.time() + 60
    while time.time() < end and not marks.exists():
        time.sleep(1)
    print('     marked:', marks.read_text(encoding='utf-8').split('[mods', 1)[-1][:600] if marks.exists() else 'none')
    check('the mod with a file the update changed is marked', marks.exists() and MARKED in marks.read_text(encoding='utf-8'))
    packed = tomllib.loads((KEPT / 'packed-old.toml').read_text(encoding='utf-8'))['files']
    noted = tomllib.loads(marks.read_text(encoding='utf-8')) if marks.exists() else {}
    named = [path for path in packed if json.dumps(path)[1:-1] in json.dumps(noted)]
    check('mods with a packed file the update changed are marked', bool(named), len(packed))
    print('     packed files the update changed:', len(named), 'of', len(packed), named[:12])
    for _ in range(2):
        got = it.launch(unfit=False)
        check('it asks about the update, and starts nothing', got.get('kind') == 'updated' and not running(EXE), got.get('kind'))
    page = it.stroma.page
    page.js("dispatchEvent(new KeyboardEvent('keydown', {key: 'F5', code: 'F5', ctrlKey: true, bubbles: true}))")
    time.sleep(8)
    print('     picture:', picture(windows(it.stroma.process.pid)[0], KEPT / 'question.png'))
    print('     it asks:', json.dumps(page.js("[...document.querySelectorAll('[role=dialog], [role=alertdialog]')].map(e => e.innerText)"), ensure_ascii=False)[:2500])
    page.js("[...document.querySelectorAll('[role=dialog] button, [role=alertdialog] button')].find(b => /Cancel|Not Now/.test(b.innerText))?.click()")
    got = it.launch(updated=True)
    if check('it starts once the answer is to play', got.get('kind') == 'started', got.get('kind')):
        it.watch('new')
    now = it.made()
    print('files made:', len(before), 'for the older version,', len(now), 'now;', sum(now.get(file) == made for file, made in before.items()), 'the same')
    got = it.launch()
    check('the next start asks no more', got.get('kind') == 'started', got.get('kind'))
    it.watch('again', 25)
    it.close()


@way
def outside(it: Rehearsal) -> None:
    from game import play_outside
    it.open()
    it.stroma.ask('set_mods_outside', game=it.id, on=True)
    print('Stroma:', it.stroma.close())
    it.stroma = None
    ran = play_outside(it.game / 'bin64' / EXE, APP, 75, [(40, 'picture'), (70, 'picture')])
    check('it plays without Stroma', ran.good, ran)
    it.open()
    it.stroma.ask('set_mods_outside', game=it.id, on=False)
    it.close()


@way
def back(it: Rehearsal) -> None:
    swapped = it.root / 'swapped.json'
    if not swapped.exists():  # (a second time would delete what has no older copy any more)
        return print('     the older version is there already')
    for rel in json.loads(swapped.read_text()):
        (it.game / rel).unlink(missing_ok=True)
        if (it.root / 'old' / rel).is_file():
            (it.root / 'old' / rel).replace(it.game / rel)
    swapped.unlink()
    steam_says(it.root, it.installed, 'old')


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--stroma', type=lambda path: Path(path).resolve(), default=ROOT / 'src-tauri/target/release/Stroma.exe')
    parser.add_argument('--root', type=lambda path: Path(path).resolve(), required=True)
    parser.add_argument('--installed', type=Path, required=True, help="the installed game's folder: only read")
    parser.add_argument('--library', type=Path, required=True, help='only read')
    parser.add_argument('--profile', default='Default')
    parser.add_argument('--only', action='append', choices=list(WAYS))
    parser.add_argument('--suspect', help='a mod, for --only longer')
    args = parser.parse_args()
    on_hidden_desktop(2400)
    KEPT.mkdir(parents=True, exist_ok=True)
    it = Rehearsal(args.stroma, args.root, args.installed)
    it.suspect = args.suspect
    if not (args.root / 'steamapps/libraryfolders.vdf').exists():
        steam_says(args.root, args.installed, 'old')
    make_data(args.library, args.profile, it.game)
    if not (KEPT / 'saves').exists():
        shutil.copytree(OWN, KEPT / 'saves')
    before = fingerprint(OWN)
    try:
        for name in args.only or ('old', 'swap', 'new', 'outside'):
            print(f'== {name}', flush=True)
            WAYS[name](it)
    finally:
        it.close()
    changes = compared(before, fingerprint(OWN))
    check("the user's saves and settings are as before", not any(changes.values()), changes)
    print('GOOD' if not wrong else f'NOT GOOD: {wrong}')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
