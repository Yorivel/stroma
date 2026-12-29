"""Plays Skyrim with a whole Wabbajack list by itself, through Stroma and through the list's own Mod Organizer 2 (#63, #126).

    python tools/live/tour_list.py <the list's folder> <profile> [runs] [Stroma.exe] [ways="stroma,mo2"]

The library is the one `listimport.py` made from that folder, with the list's own copy of the game (its `gamePath`) as the game.
Both ways get the same tour as in `tour.py`, the same save, and a profile of their own copied from `profile`, with two mods more: the
tour's helper and Start On Save. All of that is taken away again, and what a run wrote into the list's mods, its game and the
documents is named or put back. Pictures and logs go to `testing/runs/tour-list`. A profile with ENB isn't for this: its licence is
the player's to accept.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import time
import winreg
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import savelab_skyrim as skyrim
import tour
from listimport import LISTS, listing
from live import HIDDEN, ROOT, RUNS, Live, compared, on_hidden_desktop, picture, running, windows

PROFILE, TO, STARTS = 'Stroma Tour', RUNS / 'tour-list', 'Start On Save'
#: Start On Save has a DLL per version of the game: this one is for 1.6.1170, which such lists bring.
STARTS_DLL = ROOT / 'testing/data/start-on-save-1170/po3_StartOnSave.dll'
#: Over a thousand plugins take their time; what is stuck is stuck longer.
tour.LONGEST, tour.SILENT = 1500, 300


def nxm() -> str:
    try:
        return winreg.QueryValue(winreg.HKEY_CURRENT_USER, r'Software\Classes\nxm\shell\open\command')
    except OSError:
        return ''


def settings_of(ini: str, key: str) -> str:
    """A value of `ModOrganizer.ini`, as its `@ByteArray` has it."""
    found = re.search(rf'(?m)^{key} ?= ?(?:@ByteArray\((.*)\)|(.*))$', ini)
    return (found[1] or found[2]).replace('\\\\', '\\')


def gone(folder: Path) -> None:
    """Takes a folder of this test away, with what is read-only in it (players keep the game from its settings that way)."""
    def writable(ask, path, _):
        os.chmod(path, 0o666)
        ask(path)
    if folder.exists():
        shutil.rmtree(folder, onexc=writable)


def steam_with(install: Path, steam: Path) -> Path:
    """A made-up Steam folder whose Skyrim is the list's copy, its files as hard links: Stroma takes the game from where Steam has it,
    which is this PC's own. The game's folder there."""
    gone(steam)
    game = steam / 'steamapps/common' / tour.NAME
    for file in install.rglob('*'):
        if file.is_file():
            to = game / file.relative_to(install)
            to.parent.mkdir(parents=True, exist_ok=True)
            os.link(file, to)
    shutil.copy(next((tour.STEAM / 'steamapps').glob('appmanifest_*.acf')), steam / 'steamapps')
    path = str(steam).replace('\\', '\\\\')
    (steam / 'steamapps/libraryfolders.vdf').write_text(f'"libraryfolders"\n{{\n\t"0"\n\t{{\n\t\t"path"\t\t"{path}"\n\t}}\n}}\n', encoding='utf-8')
    return game


def with_log(ini: Path) -> None:
    """Has the game write its scripts' log, and pause for nothing when nobody looks at it."""
    text = ini.read_text(encoding='latin-1')
    for key in ('bEnableLogging', 'bEnableTrace'):
        assert re.search(rf'(?m)^{key}=', text), key
        text = re.sub(rf'(?m)^{key}=.*$', f'{key}=1', text)
    ini.chmod(0o666)
    ini.write_text(text, encoding='latin-1')


def main() -> int:
    given, like = Path(sys.argv[1]).resolve(), sys.argv[2]
    runs = next((int(a) for a in sys.argv[3:] if a.isdigit()), 1)
    exe = next((Path(a) for a in sys.argv[3:] if a.endswith('.exe')), ROOT / 'src-tauri/target/release/Stroma.exe')
    ways = next((a[5:].split(',') for a in sys.argv[3:] if a.startswith('ways=')), ['stroma', 'mo2'])
    on_hidden_desktop(runs * len(ways) * (tour.LONGEST + 120) + 600)
    where = LISTS / given.name
    setup, theirs, mods = where / 'lib' / tour.NAME, given / 'profiles' / PROFILE, given / 'mods'
    ours, ini, links = setup / 'Profiles' / PROFILE, given / 'ModOrganizer.ini', nxm()
    settings = ini.read_text(encoding='utf-8')
    install = Path(settings_of(settings, 'gamePath'))
    title = next(m[1] for m in re.finditer(r'(?m)^\d+\\title ?= ?(.*)$', settings)
                 if re.search(rf'(?mi)^{m[0].split(chr(92))[0]}\\binary ?= ?.*skse64_loader\.exe$', settings))
    shutil.rmtree(TO, ignore_errors=True)
    TO.mkdir(parents=True)
    made = [ours, theirs, *(folder / name for folder in (setup / 'Mods', mods) for name in (skyrim.TOUR, STARTS))]
    for folder in made:  # (from a run that was cut short)
        gone(folder)
    with ThreadPoolExecutor(3) as pool:
        game_before, list_before, mods_before = pool.map(listing, (install, given, setup / 'Mods'))
    places = where / 'user/User/Games.toml'  # (the import noted the list's own folder there: Steam's made-up one is asked instead)
    kept = {file: file.read_bytes() for file in (ini, places, *tour.LOCAL.glob('*.txt'))}
    catalog = tour.LOCAL / 'ContentCatalog.txt'
    if catalog in kept:  # (on the disk too, for a run that is cut short)
        (RUNS / 'tour-list-catalog.txt').write_bytes(kept[catalog])
    (documents, copies), began = tour.documents_now(), time.time()
    output, results, stroma = setup / 'Game Output', [], None
    try:
        stromas = steam_with(install, where / 'steam')
        places.unlink()
        helper, starts = (setup / 'Mods' / name for name in (skyrim.TOUR, STARTS))
        skyrim.make_tour(tour.GAME, helper, tour.MODS / 'SKSE64/Data/scripts/Source')
        (helper / 'Data' / skyrim.ASKS).unlink()  # (the list's own mods need the real one)
        crashes = next(mods.glob('*/SKSE/Plugins/CrashLogger.ini'), None)
        if crashes:  # (else it opens each crash's log in the program the player has for it)
            text = crashes.read_text(encoding='utf-8-sig').replace('Auto Open Crash Log = true', 'Auto Open Crash Log = false')
            (helper / 'Data/SKSE/Plugins').mkdir(parents=True, exist_ok=True)
            (helper / 'Data/SKSE/Plugins/CrashLogger.ini').write_text(text, encoding='utf-8')
        shutil.copytree(tour.MODS / STARTS, starts)
        shutil.copy(STARTS_DLL, starts / 'Data/SKSE/Plugins')
        for name in (skyrim.TOUR, STARTS):
            shutil.copytree(setup / 'Mods' / name / 'Data', mods / name)

        shutil.copytree(setup / 'Profiles' / like, ours)
        with open(ours / 'Load order.toml', 'a', encoding='utf-8') as out:
            for name in (skyrim.TOUR, STARTS):
                out.write(f'\n[[entry]]\nmod = "{name}"\nenabled = true\n')
            out.write(f'\n[[plugin]]\nname = "{skyrim.TOUR}.esp"\nenabled = true\n')
        with_log(next((ours / 'Settings').rglob('Skyrim.ini')))

        shutil.copytree(given / 'profiles' / like, theirs)
        for name, line, first in (('modlist.txt', f'+{STARTS}\n+{skyrim.TOUR}\n', True), ('plugins.txt', f'*{skyrim.TOUR}.esp\n', False),
                                  ('loadorder.txt', f'{skyrim.TOUR}.esp\n', False)):
            text = (theirs / name).read_text(encoding='utf-8')
            (theirs / name).write_text(line + text if first else text.rstrip('\n') + '\n' + line, encoding='utf-8')
        own = theirs / 'settings.ini'
        own.write_text(re.sub(r'LocalSaves=\w+', 'LocalSaves=true', own.read_text(encoding='utf-8')), encoding='utf-8')
        with_log(theirs / 'Skyrim.ini')

        for turn in range(1, runs + 1):
            for way in ways if turn % 2 else reversed(ways):  # (a later one finds more files in Windows' cache)
                for saves in (ours / 'Saves/Saves', theirs / 'saves'):
                    gone(saves)
                    saves.mkdir(parents=True)
                    shutil.copy(tour.SAVES / 'test.ess', saves)
                skyrim.LOG.unlink(missing_ok=True)
                # (the game's list of Creations: 1.6.1170 ends as it starts when a newer Skyrim on the PC wrote it)
                for file in (catalog, *(ours / 'Settings').rglob(catalog.name)):  # (a profile of Stroma's has its own)
                    file.unlink(missing_ok=True)
                if way == 'stroma':
                    stroma = Live(exe, where / 'user', **{HIDDEN: '1', 'STROMA_STEAM': str(where / 'steam')})
                    stroma.page._socket().settimeout(600)
                    game = next(game for game in stroma.ask('games') if game['name'] == tour.NAME)
                    assert game['install'] and Path(game['install']) == stromas, game['install']
                    asked = time.time()
                    answer = stroma.ask('launch_game', game=game['id'], profile=PROFILE, said={'updated': True, 'anyway': True, 'unfit': True})
                    if answer['kind'] != 'started':
                        raise RuntimeError(f'not started: {json.dumps(answer)[:900]}')
                    result = tour.tour(TO / f'{turn}-{way}', asked)
                    time.sleep(4)
                    print('Stroma:', stroma.close())
                    stroma = None
                else:
                    env = {k: v for k, v in os.environ.items() if not k.startswith(('STROMA_', 'PYTHON'))}
                    asked = time.time()
                    manager = subprocess.Popen([given / 'ModOrganizer.exe', '-p', PROFILE, f'moshortcut://:{title}'], cwd=given,
                                               env=env | tour.STEAM_SAYS)
                    try:
                        result = tour.tour(TO / f'{turn}-{way}', asked)
                        for number, window in enumerate(windows(manager.pid)):
                            picture(window, TO / f'{turn}-{way}' / f'manager-{number}.png')
                        try:  # (it takes Root Builder's files out of the game's folder once the game is over)
                            manager.wait(30)
                        except subprocess.TimeoutExpired:
                            print('Mod Organizer 2 still ran: ended')
                    finally:
                        manager.kill()
                results.append((way, result))
                print(f'{turn} {way}:', {key: value for key, value in result.items() if key != 'said'}, flush=True)
                for line in result['said']:
                    if 'plugin ' not in line and not line.startswith('look '):
                        print('    ', line)
    finally:
        # (the loader waits at its message when the game isn't one it knows, and holds the profile)
        for game in running('SkyrimSE.exe') + running('skse64_loader.exe'):
            game.kill()
        if stroma:
            print('Stroma:', stroma.close())
        time.sleep(1)
        for log in tour.DOCUMENTS.rglob('crash-*.log'):
            if log.stat().st_mtime > began:
                shutil.copy(log, TO)
        for source, name in ((ours, 'stroma-profile'), (theirs, 'mo2-profile')):
            for log in source.rglob('*.log') if source.is_dir() else ():
                if log.stat().st_mtime > began:  # (a profile's settings come with the logs of the player's own games)
                    (TO / name).mkdir(exist_ok=True)
                    shutil.copy(log, TO / name)
        for file, content in kept.items():
            file.write_bytes(content)
        tour.documents_back(documents, copies)
        (TO / 'results.json').write_text(json.dumps(results, indent=1), encoding='utf-8')
        for folder in (*made, where / 'steam'):
            gone(folder)
    if nxm() != links:
        winreg.SetValue(winreg.HKEY_CURRENT_USER, r'Software\Classes\nxm\shell\open\command', winreg.REG_SZ, links)
        print('nxm links had been taken over: given back')
    with ThreadPoolExecutor(3) as pool:
        after = list(pool.map(listing, (install, given, setup / 'Mods')))
    for what, before, now in zip(("the list's game", 'the list', "Stroma's copies of its mods"), (game_before, list_before, mods_before), after):
        # (Stroma's own note in each mod says where it came from; it may write there at any time)
        touched = {kind: [file for file in files if not file.endswith('mod.toml')] for kind, files in compared(before, now).items()}
        print(f'{what}, changed:', {kind: (len(files), files[:6]) for kind, files in touched.items() if files} or 'nothing')
    print("Stroma's Game Output:", len([file for file in output.rglob('*') if file.is_file()]), 'files')
    loaded = {way: {tuple(line for line in result['said'] if 'plugin ' in line) for one, result in results if one == way and result['said']}
              for way in ways}
    same = len(set().union(*loaded.values())) == 1 and all(loaded.values())
    alike = tour.did_the_same([result for _, result in results])
    print('the same plugins in the same order:', same, {way: [len(one) for one in every] for way, every in loaded.items()}, '| did the same:', alike)
    whole = all(result['how'] == 'whole' for way, result in results if way == 'stroma')
    print('GOOD' if same and alike and whole else 'NOT GOOD', [(way, result['how']) for way, result in results])
    return 0 if same and alike and whole else 1


if __name__ == '__main__':
    sys.exit(main())
