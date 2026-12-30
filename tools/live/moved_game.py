"""A game that Steam moved to another drive, its old folder left behind with some files (#152): Stroma has to go along.

    python tools/live/moved_game.py [Stroma.exe]

With a made-up Steam of two libraries and a made-up game, in `testing/runs/moved-game`. Mods are on for starts outside Stroma, so its DLL is
in the game's folder; then the game is in the other library, and Stroma is started again. Ends with 1 when something is another than expected.
"""
import shutil
import sys
import time
from pathlib import Path

from full_drive import GAME
from live import DATA, HIDDEN, ROOT, RUNS, Live, on_hidden_desktop
from update import moved_here

TOP = RUNS / 'moved-game'
NAME, EXE = 'Cyberpunk 2077', 'bin/x64/Cyberpunk2077.exe'


def install(library: Path) -> Path:
    """The game, in this library of Steam's."""
    game = library / 'steamapps/common' / NAME
    (game / EXE).parent.mkdir(parents=True)
    shutil.copy(sys.executable, game / EXE)  # (never started)
    (library / 'steamapps/appmanifest_1091500.acf').write_text(
        f'"AppState" {{ "appid" "1091500" "name" "{NAME}" "installdir" "{NAME}" "buildid" "1" }}')
    return game


def of_stroma(game: Path) -> list[str]:
    return sorted(file.name for file in (game / EXE).parent.iterdir() if file.name not in (Path(EXE).name, 'left.ini'))


def main() -> int:
    exe = next((Path(a).resolve() for a in sys.argv[1:] if a.endswith('.exe')), ROOT / 'src-tauri/target/release/Stroma.exe')
    on_hidden_desktop(200)
    shutil.rmtree(TOP, ignore_errors=True)
    shutil.copytree(DATA / 'update/data', TOP / 'user')
    shutil.copytree(DATA / 'update/lib', TOP / 'lib')
    moved_here(TOP / 'user/User/Libraries.toml', TOP / 'lib')
    (TOP / 'user/User/Games.toml').unlink()  # (it named a real folder)
    steam, second, wrong = TOP / 'steam', TOP / 'second', []
    old = install(steam)
    (second / 'steamapps').mkdir(parents=True)
    each = ' '.join('"%d" { "path" "%s" }' % (at, str(path).replace('\\', '\\\\')) for at, path in enumerate((steam, second)))
    (steam / 'steamapps/libraryfolders.vdf').write_text(f'"libraryfolders" {{ {each} }}')

    def check(what: str, is_so, should) -> None:
        print('ok   ' if is_so == should else 'WRONG', what, is_so, flush=True)
        if is_so != should:
            wrong.append(what)

    def opened() -> Live:
        stroma = Live(exe, TOP / 'user', **{HIDDEN: '1', 'STROMA_STEAM': str(steam)})
        time.sleep(8)  # (what it looks after at its start)
        return stroma

    def shown(stroma: Live) -> Path:
        return Path(next(game for game in stroma.ask('games') if game['id'] == GAME)['install'])

    stroma = opened()
    try:
        check('the game is where Steam has it:', shown(stroma), old)
        stroma.ask('set_mods_outside', game=GAME, on=True)
        there = of_stroma(old)
        check("Stroma's DLL and note are in it:", len(there), 2)
    finally:
        print('Stroma:', stroma.close())
    new = install(second)
    (steam / 'steamapps/appmanifest_1091500.acf').unlink()
    (old / EXE).unlink()
    (old / EXE).with_name('left.ini').write_text('by a mod')
    stroma = opened()
    try:
        check('moved, it is in the new folder:', shown(stroma), new)
        check("and so are Stroma's files:", of_stroma(new), there)
        check('of which none stays in the old one:', of_stroma(old), [])
        check("what isn't Stroma's stays there:", (old / EXE).with_name('left.ini').is_file(), True)
    finally:
        print('Stroma:', stroma.close())
    print('NOT GOOD' if wrong else 'GOOD')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
