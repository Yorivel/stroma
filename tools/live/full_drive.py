"""What happens on a full drive (#126): nothing is lost or half written, it is said, and all works again once there is room.

    python tools/live/full_drive.py <an empty folder on a small drive that may be filled> [Stroma.exe]

Copies `testing/data/update` there, with a made-up game folder, and does with not a byte left what a user would: mods on, off, moved,
renamed, noted, deleted, installed, updated, new profiles, settings. Each of these is either done, or refused with a reason, the list and
every file then being as before. Refuses a drive of more than 64 GB. Pictures go to `testing/runs/full-drive`.
Ends with 1 when something is another than expected.
"""
import ctypes
import json
import msvcrt
import os
import re
import shutil
import sys
import time
import tomllib
import zipfile
from pathlib import Path

from live import DATA, HIDDEN, ROOT, RUNS, Live, on_hidden_desktop
from update import moved_here

GAME = '0123456789abcdef0123456789abcdef/Cyberpunk 2077'
KEPT, MB = RUNS / 'full-drive', 1 << 20
wrong = []


def check(what: str, good: bool, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f': {shown}', flush=True)
    if not good:
        wrong.append(what)


class Drive:
    """The drive that is filled, by one large file and many small ones."""
    def __init__(self, place: Path):
        self.filling = place / 'filling'

    def fill(self, left: int = 0) -> None:
        self.filling.mkdir(exist_ok=True)
        free = shutil.disk_usage(self.filling).free - left
        try:
            out = open(self.filling / f'{time.time_ns()}', 'wb')  # noqa: SIM115 (not even a name fits any more: it is full)
        except OSError:
            return
        with out:
            handle = ctypes.c_void_p(msvcrt.get_osfhandle(out.fileno()))
            while free > 0 and not self._grow(handle, out.tell() + free):  # (a file's length takes the room without writing it)
                free -= 1 << 16
            out.seek(0, 2)
        if left:
            return
        for size in (4096, 1):  # (the last clusters, then what fits into the drive's own table of files)
            for at in range(20000):
                try:
                    (self.filling / f'{size}-{time.time_ns()}-{at}').write_bytes(b'x' * size)
                except OSError:
                    break

    @staticmethod
    def _grow(handle, to: int) -> bool:
        kernel = ctypes.windll.kernel32
        return bool(kernel.SetFilePointerEx(handle, ctypes.c_longlong(to), None, 0) and kernel.SetEndOfFile(handle))

    def empty(self) -> None:
        shutil.rmtree(self.filling, ignore_errors=True)


def files(top: Path) -> dict[str, bytes | int]:
    """Every file of the library and the user data: its content, a large one's size."""
    found = {}
    for file in top.rglob('*'):
        inside = str(file.relative_to(top))
        if file.is_file() and not re.search(r'(^|\\)(Logs|filling|Verified)\\|Stroma\.lock$', inside):
            found[inside] = file.read_bytes() if file.stat().st_size < MB else file.stat().st_size
    return found


class Test:
    def __init__(self, stroma: Live, top: Path, drive: Drive):
        self.stroma, self.top, self.drive = stroma, top, drive

    def ask(self, command: str, **more):
        return self.stroma.ask(command, game=GAME, profile='Default', **more)

    def shown(self) -> list:
        """The list as Stroma has it."""
        return [(e['name'], e['enabled'], e['isSeparator']) for e in self.ask('game_view')['entries']]

    def install(self, archive: Path, replace: str | None = None) -> dict:
        return json.loads(self.stroma.page.js(
            "(async () => { const t = window.__TAURI_INTERNALS__; return JSON.stringify(await t.invoke('install_mods', { game: %s, profile: 'Default',"
            " files: [%s], replace: %s, answers: null, place: null, task: 't' + Date.now(), progress: '__CHANNEL__:' + t.transformCallback(() => {}) })"
            ".catch(e => ({ error: e.message || JSON.stringify(e) }))); })()" % (json.dumps(GAME), json.dumps(str(archive)), json.dumps(replace))))

    def start(self) -> dict:
        """Play. The answer, or the question Stroma asks instead, which is then answered with its last button."""
        page = self.stroma.page
        page.js("window.__play = null; window.__TAURI_INTERNALS__.invoke('launch_game', { game: %s, profile: 'Default', said: "
                "{ updated: true, anyway: true, unfit: true } }).then(a => (window.__play = { kind: a.kind }), e => (window.__play = "
                "{ error: e.message || JSON.stringify(e) })); 1" % json.dumps(GAME))
        for _ in range(20):
            time.sleep(1)
            if answer := page.js('window.__play'):
                return answer
            if asked := page.js("document.querySelector('.monaco-dialog-box')?.innerText"):
                page.capture().save(KEPT / 'play.png')
                print('     Play asks:', repr(asked), flush=True)
                page.js("[...document.querySelectorAll('.monaco-dialog-box .dialog-buttons button')].at(-1).click(); 1")
        page.capture().save(KEPT / 'play.png')
        raise SystemExit('Play neither answers nor asks')

    def whole(self, what: str) -> None:
        """No file of settings is empty or cut short."""
        bad = []
        for file, content in files(self.top).items():
            if file.endswith('.toml') and ('Mods' not in Path(file).parts or file.endswith('mod.toml')):  # (a mod's own may well be empty)
                try:
                    if not tomllib.loads(content.decode('utf-8')) and not content:
                        bad.append(f'{file} is empty')
                except (ValueError, UnicodeDecodeError) as error:
                    bad.append(f'{file}: {error}')
        check(f'{what}: every file can be read', not bad, bad)

    def does(self, what: str, act) -> str:
        """One thing a user does without room for it: done, or refused with a reason and nothing changed. What was said."""
        before, listed = files(self.top), self.shown()
        try:
            answer, said = act(), ''
            if isinstance(answer, dict) and (answer.get('error') or answer.get('failed')):
                said = answer.get('error') or '; '.join(one['reason'] for one in answer['failed'])
        except RuntimeError as error:
            said = str(error)
        after, now = files(self.top), self.shown()
        changed = sorted(name for name in before.keys() | after.keys() if before.get(name) != after.get(name))
        print(f'     {what}: {"refused: " + said if said else "done"}; files changed: {changed[:6]}', flush=True)
        if said:
            check(f'{what}: the list is as before', now == listed, (listed, now))
            check(f'{what}: no file is another', not changed, changed[:6])
            check(f'{what}: it is said that the drive is full', bool(re.search('not enough space|disk is full|drive is full|no room|free up', said, re.I)), said)
        self.whole(what)
        return said


def archive(to: Path, name: str, size: int) -> Path:
    """A mod's download with a file that can't be packed smaller."""
    file = to / f'{name}.zip'
    with zipfile.ZipFile(file, 'w') as out:
        out.writestr(f'archive/pc/mod/{name}.archive', os.urandom(size))
    return file


def main() -> int:
    top = Path(sys.argv[1]).resolve()
    exe = next((Path(a).resolve() for a in sys.argv[2:] if a.endswith('.exe')), ROOT / 'src-tauri/target/release/Stroma.exe')
    if shutil.disk_usage(top).total > 64 << 30 or [one for one in top.iterdir() if one.name not in ('user', 'lib', 'steam', 'filling')]:
        sys.exit(f'{top} has to be empty, on a small drive that may be filled')
    on_hidden_desktop(900)
    shutil.rmtree(KEPT, ignore_errors=True)
    KEPT.mkdir(parents=True)
    drive = Drive(top)
    drive.empty()
    for folder in ('user', 'lib', 'steam'):
        shutil.rmtree(top / folder, ignore_errors=True)
    shutil.copytree(DATA / 'update/data', top / 'user')
    shutil.copytree(DATA / 'update/lib', top / 'lib')
    moved_here(top / 'user/User/Libraries.toml', top / 'lib')
    # (a made-up Steam: Stroma starts the game Steam names, and a real one is never to be found here)
    apps = top / 'steam/steamapps'
    install = apps / 'common/Cyberpunk 2077'
    (install / 'bin/x64').mkdir(parents=True)
    shutil.copy(Path(os.environ['SYSTEMROOT']) / 'System32/where.exe', install / 'bin/x64/Cyberpunk2077.exe')  # (it ends at once)
    (apps / 'libraryfolders.vdf').write_text('"libraryfolders" { "0" { "path" "%s" "apps" { "1091500" "1" } } }' % str(top / 'steam').replace('\\', '\\\\'))
    (apps / 'appmanifest_1091500.acf').write_text('"AppState" { "appid" "1091500" "name" "Cyberpunk 2077" "installdir" "Cyberpunk 2077" "buildid" "1" }')
    games = top / 'user/User/Games.toml'
    games.write_text(re.sub(r"(?m)^install = .*$", lambda _: f"install = '{install}'", games.read_text(encoding='utf-8')), encoding='utf-8')
    small, large = archive(KEPT, 'Small', 20_000), archive(KEPT, 'Large', 60 * MB)
    stroma = Live(exe, top / 'user', **{HIDDEN: '1', 'STROMA_STEAM': str(top / 'steam')})
    try:
        test = Test(stroma, top, drive)
        first = [name for name, _, separator in test.shown() if not separator]
        print('     mods:', len(first), first[:6])
        one, two = first[0], first[1]
        check('a mod is installed', not test.install(archive(KEPT, 'Updated', 10_000)).get('failed'))
        drive.fill()
        found = next(game['install'] for game in stroma.ask('games') if game['id'] == GAME)
        if Path(found or '') != install:
            raise SystemExit(f'the game is not the made-up one: {found}')
        check('the drive is full', shutil.disk_usage(top).free < 8192, shutil.disk_usage(top).free)
        on = {name: enabled for name, enabled, _ in test.shown()}
        entry = lambda name: {'name': name, 'separator': False}  # noqa: E731
        for what, act in {
            'a mod off or on': lambda: test.ask('set_mod_enabled', names=[one], enabled=not on[one]),
            'a mod moved': lambda: test.ask('move_entries', entries=[entry(one)], above=None),
            'the list saved': lambda: test.ask('save_mod_list'),
            'a separator': lambda: test.ask('add_separator', label='Full', above=None),
            'notes': lambda: test.ask('set_mod_notes', name=two, notes='A note. ' * 2000),
            'a mod renamed': lambda: test.ask('rename_mod', old=two, new='Renamed on a Full Drive'),
            'a new mod': lambda: test.ask('new_mod', name='New on a Full Drive', above=None),
            'a new profile': lambda: test.ask('create_profile', name='Full', copyOf='Default'),
            'a small mod installed': lambda: test.install(small),
            'a large mod installed': lambda: test.install(large),
            'a mod updated': lambda: test.install(archive(KEPT, 'Updated', 2 * MB), 'Updated'),
            'a start': lambda: test.start(),
            'a setting': lambda: stroma.ask('set_setting', key='color-theme', value='dark-plus'),
        }.items():
            test.does(what, act)
            drive.fill()  # (what was let go of on the way)
        stroma.page.capture().save(KEPT / 'full.png')
        drive.empty()
        drive.fill(30 * MB)
        test.does('a large mod installed, room for half', lambda: test.install(large))
        test.does('a mod updated, room for half', lambda: test.install(archive(KEPT, 'Updated', 40 * MB), 'Updated'))
        drive.empty()
        listed = test.shown()
        print('     closed:', stroma.close())
        drive.fill()
        stroma = test.stroma = Live(exe, top / 'user', **{HIDDEN: '1', 'STROMA_STEAM': str(top / 'steam')})
        check('it opens on a full drive, with the same list', test.shown() == listed, test.shown())
        time.sleep(2)
        stroma.page.capture().save(KEPT / 'opened.png')
        test.whole('opened')
        # (the bin has no room for it: Stroma asks whether to delete it for good, which makes room)
        try:
            test.ask('delete_mods', names=['Updated'])
            check('a mod deleted: the bin refuses it', False)
        except RuntimeError as error:
            said = str(error).split(': ', 1)[1].strip('"').replace('\\\\', '\\')
            print('     a mod deleted:', said)
            check('a mod deleted: it is said that the drive is full', 'the drive is full' in said, said)
            page = stroma.page
            page.js("window.__sure = 'waits'; window.__TAURI_INTERNALS__.invoke('delete_for_good', { message: %s, saves: false })"
                    ".then(a => (window.__sure = String(a)), e => (window.__sure = String(e.message || e))); 1" % json.dumps(said))
            time.sleep(1.5)
            page.capture().save(KEPT / 'for-good.png')
            print('     asked:', repr(page.js("document.querySelector('.monaco-dialog-box')?.innerText")))
            page.js("document.querySelector('.monaco-dialog-box .dialog-buttons button')?.click(); 1")
            time.sleep(1)
            check('a mod deleted: yes, for good', page.js('window.__sure') == 'true', page.js('window.__sure'))
            test.ask('delete_mods', names=['Updated'])
        check('a mod deleted: its folder is gone', not (top / 'lib/Cyberpunk 2077/Mods/Updated').exists())
        check('a mod deleted: the list still shows', bool(test.shown()))
        test.whole('a mod deleted')
        drive.empty()
        if 'Updated' in [name for name, *_ in test.shown()]:
            test.ask('delete_mods', names=['Updated'])
        check('with room again: the row of the deleted mod goes', 'Updated' not in [name for name, *_ in test.shown()], test.shown())
        check('with room again: a mod is installed', 'Large' in [name for name, *_ in (test.install(large), test.shown())[1]], test.shown())
        check('with room again: the list can be changed', bool(test.ask('set_mod_enabled', names=['Large'], enabled=False)))
        test.whole('at the end')
    finally:
        print('Stroma:', stroma.close())
        drive.empty()
    log = max((top / 'user/Logs').glob('*.log'), key=os.path.getmtime)
    shutil.copy(log, KEPT)
    print('WRONG:' if wrong else 'GOOD', wrong or '')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
