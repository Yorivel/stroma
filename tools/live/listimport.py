"""Imports a list that Wabbajack installed (a portable Mod Organizer 2) into a new test library, and compares the two (#63).

    python tools/live/listimport.py <the list's folder> "<game>" <Steam app> <the game's folder> [Stroma.exe]
    python tools/live/listimport.py --again <the list's folder> "<game>"     # only compares what an earlier run imported

Hidden, with the copy made by Stroma's own import. Then both are read from the disk: the same mods with the same files, the
same order, and for each file of the game the same mod that wins, in every profile. Neither the list's folder nor the game's
may change. The library stays in `testing/data/lists/<list>` for what comes after (or in the folder `STROMA_TEST_LISTS` names:
measuring needs an SSD, and long paths a short one). Ends with 1 when something differs.
"""
import json
import os
import shutil
import sys
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from live import DATA, HIDDEN, ROOT, Live, compared, made_library, on_hidden_desktop

LISTS = Path(os.environ.get('STROMA_TEST_LISTS', DATA / 'lists'))
NUMBER = '1157ab1e1157ab1e1157ab1e1157ab1e'
#: Beside a mod's files, not of them: Mod Organizer 2's and Stroma's own notes.
NOTES = {'meta.ini', 'mod.toml'}
#: The folder of the game Mod Organizer 2 puts a mod's files into; in Stroma it is in the mod, as mods can have files beside it.
INTO = {'Skyrim Special Edition': 'data'}


def listing(folder: Path) -> dict[str, tuple[int, int]]:
    """A folder's files, as Windows compares their names: size and time."""
    top = str(folder)
    paths = [os.path.join(at, name) for at, _, names in os.walk(top) for name in names]

    def one(path: str) -> tuple[str, tuple[int, int]]:
        # (each file is asked itself: what its folder says is out of date for a hard link written to elsewhere)
        found = os.stat(path)
        return path[len(top) + 1:].lower(), (found.st_size, int(found.st_mtime))

    # (side by side, as a large list has some 300,000 files)
    with ThreadPoolExecutor(8) as pool:
        return {name: found for name, found in pool.map(one, paths, chunksize=256) if name not in NOTES}


def by_mod(files: dict[str, tuple[int, int]], mods: Path) -> dict[str, dict[str, tuple[int, int]]]:
    """The files of a folder of mods, for each mod in it, without its notes."""
    found = {mod.name.lower(): (mod.name, {}) for mod in mods.iterdir() if mod.is_dir()}
    for path, what in files.items():
        mod, _, file = path.partition(os.sep)
        if file and file not in NOTES:
            found[mod][1][file] = what
    return dict(found.values())


def theirs(profile: Path) -> list[tuple[str, bool]]:
    """Mod Organizer 2's mods with whether each is on, the winning ones last."""
    lines = (profile / 'modlist.txt').read_text(encoding='utf-8').splitlines()
    return [(line[1:], line[0] == '+') for line in reversed(lines) if line[:1] in ('+', '-') and not line.endswith('_separator')]


def ours(profile: Path) -> list[tuple[str, bool]]:
    order = tomllib.loads((profile / 'Load order.toml').read_text(encoding='utf-8'))
    return [(one['mod'], one.get('enabled', False)) for one in order['entry'] if 'mod' in one]


def plugins(profile: Path) -> tuple[list[str], list[str]]:
    """A profile's plugin files in their order, with a `*` where one is on: Mod Organizer 2's in the first place, or Stroma's in
    the second, whichever the folder has."""
    theirs, ours = profile / 'plugins.txt', profile / 'Load order.toml'
    listed = theirs.read_text(encoding='utf-8').splitlines() if theirs.is_file() else []
    kept = tomllib.loads(ours.read_text(encoding='utf-8')).get('plugin', []) if ours.is_file() else []
    return [line.lower() for line in listed if line and line[0] != '#'], [('*' if one.get('enabled') else '') + one['name'].lower() for one in kept]


def winners(order: list[tuple[str, bool]], files: dict[str, dict]) -> dict[str, str]:
    return {file: mod for mod, on in order if on for file in files.get(mod, ())}


def placed(file: str, into: str) -> str:
    """Where a mod's file for Mod Organizer 2 is in Stroma: in the game's folder `into`, or beside the game's program from
    Root Builder's `Root`."""
    top, _, rest = file.partition(os.sep)
    return rest if top == 'root' and rest else file if top == into and rest else into + os.sep + file


def compare(given: Path, setup: Path, listed: dict, copied: dict) -> list[str]:
    """What isn't the same in the list, with all its files `listed`, and in the library, with those `copied` into its mods."""
    wrong, inside, into = [], 'mods' + os.sep, INTO.get(setup.name)
    mods = by_mod({path[len(inside):]: what for path, what in listed.items() if path.startswith(inside)}, given / 'mods')
    if into:
        mods = {mod: {placed(file, into): what for file, what in files.items()} for mod, files in mods.items()}
    copies = by_mod(copied, setup / 'Mods')
    for profile in sorted((given / 'profiles').iterdir()):
        their, our = theirs(profile), ours(setup / 'Profiles' / profile.name)
        # (mods only the list's other profiles have come after them, turned off)
        our, others = our[:len(their)], our[len(their):]
        if their != our or any(on for _, on in others):
            wrong.append(f'{profile.name}: another order or switch')
            print([pair for pair in zip(their, our) if pair[0] != pair[1]][:5], others[:5])
        before, after = plugins(profile)[0], plugins(setup / 'Profiles' / profile.name)[1]
        if before != after:
            wrong.append(f'{profile.name}: other plugins')
        print(f"{profile.name}: {len(before)} plugins, {'the same' if before == after else f'OTHERS: {len(after)}'}")
        first, second = winners(their, mods), winners(our, copies)
        differ = {file for file in first.keys() | second.keys() if first.get(file) != second.get(file)}
        contested = sum(len(files) for mod, files in mods.items() if (mod, True) in their) - len(first)
        print(f'{profile.name}: {len(their)} mods, {sum(on for _, on in their)} on, {len(first)} files for the game, '
              f'{contested} overwritten, {len(differ)} with another winner', sorted(differ)[:5])
        if differ:
            wrong.append(f'{profile.name}: other winners')
    listed = {mod for profile in (given / 'profiles').iterdir() for mod, _ in theirs(profile)}
    other = [mod for mod in listed if mods.get(mod) != copies.get(mod)]
    left = sorted(mod for mod in mods.keys() - listed if not mod.endswith('_separator'))
    print('mods whose files differ:', other[:8], '| folders in no profile, so left out:', left)
    wrong += ['files of mods differ'] if other else []
    return wrong


def main() -> int:
    if sys.argv[1] == '--again':
        given, name = Path(sys.argv[2]).resolve(), sys.argv[3]
        setup = LISTS / given.name / 'lib' / name
        with ThreadPoolExecutor(2) as pool:
            wrong = compare(given, setup, *pool.map(listing, (given, setup / 'Mods')))
        print('GOOD' if not wrong else f'NOT GOOD: {wrong}')
        return 1 if wrong else 0
    given, name, app, install = Path(sys.argv[1]).resolve(), sys.argv[2], int(sys.argv[3]), Path(sys.argv[4]).resolve()
    exe = Path(sys.argv[5]).resolve() if len(sys.argv) > 5 else ROOT / 'src-tauri/target/release/Stroma.exe'
    on_hidden_desktop(3600)
    where = LISTS / given.name
    shutil.rmtree(where, ignore_errors=True)
    setup = made_library(where, name, app, install, NUMBER)
    # (the game is large: names, sizes and times are enough to see that nobody wrote to it)
    with ThreadPoolExecutor(2) as pool:
        game_before, list_before = pool.map(listing, (install, given))
    stroma = Live(exe, where / 'user', **{HIDDEN: '1'})
    stroma.page._socket().settimeout(3000)
    try:
        game = next(game for game in stroma.ask('games') if game['name'] == name)
        at = {'manager': 'mo2', 'dir': str(given), 'game': name}
        since = time.time()
        plan = stroma.ask('plan_import', game=game['id'], at=at)
        print(f'planned in {time.time() - since:.1f} s:', json.dumps(plan), flush=True)
        since = time.time()
        # (nobody listens to its progress)
        done = stroma.ask('import_setup', game=game['id'], at=at, profiles=[one['name'] for one in plan['profiles']],
                          way='copy', progress='__CHANNEL__:0')
        print(f'imported in {time.time() - since:.1f} s:', flush=True)
        print(json.dumps({key: value if not isinstance(value, list) or len(value) < 9 else f'{len(value)}: {value[:4]}...'
                          for key, value in done.items()}, indent=1), flush=True)
        since = time.time()
        again = stroma.ask('plan_import', game=game['id'], at=at)
        print(f'planned again in {time.time() - since:.1f} s: {again["mods"]} left to copy, {again["already"]} there', flush=True)
    finally:
        print('Stroma:', stroma.close())
    with ThreadPoolExecutor(3) as pool:
        game_after, list_after, copied = pool.map(listing, (install, given, setup / 'Mods'))
    wrong = compare(given, setup, list_after, copied)
    for what, before, after in (("the game's folder", game_before, game_after), ("the list's folder", list_before, list_after)):
        changed = {kind: files[:5] for kind, files in compared(before, after).items() if files}
        print(what, 'is as before' if not changed else f'CHANGED: {changed}')
        wrong += [what] if changed else []
    print('GOOD' if not wrong else f'NOT GOOD: {wrong}')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
