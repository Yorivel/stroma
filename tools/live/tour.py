"""Plays Skyrim by itself on a desktop nobody sees, through Stroma and through Mod Organizer 2 in turns (#126, #116).

    python tools/live/tour.py [runs] [Stroma.exe] [ways="stroma,mo2 window"] [stream]     # without: 3 runs each, the release build, `WAYS`

A helper mod (`savelab/skyrim/StromaTour.psc`) loads into the save, runs at several speeds, fights, travels, looks at far places
and uses what the mods add. Skyrim can crash by itself on such a tour, so a crash counts against Stroma only when Mod Organizer 2
doesn't have it: both get the same mods (the same files on the disk), order, plugins, settings and save, on the same copy of the
game. With `stream` it only flies straight across the map and back, through everything and far faster than anybody travels, so that the
land is loaded all the time, and every pause between two pictures counts (`frames.py`). What can't be the same: SKSE's program lies in the game's folder for Mod Organizer 2, as it has to, and comes from its mod
in Stroma. Each manager starts it from its window and as from outside. Needs `testing/data/skytools`, `testing/games/mo2` and a copy of the game, `testing/games/skyrim/steamapps`.
"""
import ctypes
import json
import os
import re
import shutil
import subprocess
import sys
import time
import tomllib
from pathlib import Path

import frames
import savelab_skyrim as skyrim
from live import (DATA, HIDDEN, ROOT, RUNS, TESTING, Live, beside_the_game, compared, fingerprint, mute, on_hidden_desktop, picture,
                  running, set_aside, windows)

NAME = 'Skyrim Special Edition'
STEAM = TESTING / 'games/skyrim'
GAME = STEAM / 'steamapps/common' / NAME
SETUP, MO2, TO = DATA / 'skytools', TESTING / 'games/mo2', RUNS / 'tour'
LIBRARY = SETUP / 'lib' / NAME
MODS, PROFILE = LIBRARY / 'Mods', LIBRARY / 'Profiles/Default'
SAVES = PROFILE / 'Saves/Saves'
DOCUMENTS = Path.home() / 'Documents/My Games' / NAME
LOCAL = Path.home() / 'AppData/Local' / NAME
#: How the game is started: Stroma's Play; the line Stroma puts into Steam's Launch Options, while it is open; what a shortcut of
#: Mod Organizer 2 starts, while that is closed; the same while its window is open, which does it then.
WAYS = ['stroma', 'mo2', 'stroma outside', 'mo2 window']
#: Of the helper: it writes `done` last. As long as nothing new is said the game is stuck.
LONGEST, SILENT = 600, 120
#: What a game started by Steam is told: without it, it starts itself again through Steam, on the user's desktop.
STEAM_SAYS = {'SteamAppId': '489830', 'SteamGameId': '489830'}


def enabled() -> list[str]:
    """The mods that are on, the winning ones last."""
    order = tomllib.loads((PROFILE / 'Load order.toml').read_text(encoding='utf-8'))
    return [one['mod'] for one in order['entry'] if one.get('enabled') and 'mod' in one]


def real_game() -> Path:
    """The folder this PC's own game is in. Nothing here may write to it, also not a tool that remembers it from elsewhere."""
    text = (SETUP / 'user/User/Games.toml').read_text(encoding='utf-8')
    return Path(next(iter(tomllib.loads(text)['games'].values()))['install'])


def user_data() -> Path:
    """Stroma's user data for the same library, with the game's copy as its folder."""
    data = TO / 'user'
    shutil.copytree(SETUP / 'user', data)
    games = data / 'User/Games.toml'
    text, there = re.subn(r"(?m)^install = .*$", lambda _: f"install = '{GAME}'", games.read_text(encoding='utf-8'))
    assert there == 1, games
    games.write_text(text, encoding='utf-8')
    return data


def put_into_mo2(plugins: Path) -> None:
    """The same list as a profile of Mod Organizer 2, whose mods are links to Stroma's folders."""
    mods, profile, overwrite = TO / 'mo2/mods', TO / 'mo2/profiles/Tour', TO / 'mo2/overwrite'
    for folder in (mods, profile, overwrite):
        folder.mkdir(parents=True)
    folders = {name: MODS / name / 'Data' for name in enabled()}
    # (what tools and the game wrote wins over every mod in Stroma: without it this is another list)
    folders['Game Output'] = LIBRARY / 'Game Output/Data'
    folders = {name: folder for name, folder in folders.items() if folder.is_dir()}
    names = list(folders)
    for name, folder in folders.items():
        subprocess.run(['cmd', '/c', 'mklink', '/J', str(mods / name), str(folder)], check=True, capture_output=True)
    (profile / 'modlist.txt').write_text('# made by tour.py\n' + ''.join(f'+{name}\n' for name in reversed(names)), encoding='utf-8')
    shutil.copy(plugins, profile / 'plugins.txt')
    names = [line.lstrip('*') for line in plugins.read_text(encoding='cp1252').splitlines() if line and line[0] != '#']
    (profile / 'loadorder.txt').write_text('\n'.join(names) + '\n', encoding='utf-8')
    (profile / 'settings.ini').write_text('[General]\nLocalSaves=true\nLocalSettings=true\nAutomaticArchiveInvalidation=false\n')
    for name in ('Skyrim.ini', 'SkyrimPrefs.ini', 'SkyrimCustom.ini'):
        shutil.copy(next((PROFILE / 'Settings').rglob(name)), profile / name.lower())
    (profile / 'saves').mkdir()
    ini, slashes = MO2 / 'ModOrganizer.ini', lambda path: str(path).replace('\\', '/')
    text = ini.read_text(encoding='utf-8')
    game = str(GAME).replace('\\', '\\\\')
    for key, value in {'gamePath': f'@ByteArray({game})', 'selected_profile': '@ByteArray(Tour)', 'mod_directory': slashes(mods),
                       'profiles_directory': slashes(profile.parent), 'overwrite_directory': slashes(overwrite)}.items():
        text = re.sub(rf'(?m)^{key}=.*$', lambda _: f'{key}={value}', text)
    start = text.index('[customExecutables]')
    end = text.find('\n[', start + 1)
    program = (f'[customExecutables]\nsize=1\n1\\title=Tour\n1\\arguments=\n1\\binary={slashes(GAME / "skse64_loader.exe")}\n1\\hide=false\n'
               f'1\\ownicon=false\n1\\toolbar=false\n1\\steamAppID=\n1\\workingDirectory={slashes(GAME)}\n')
    ini.write_text(text[:start] + program + (text[end:] if end > 0 else ''), encoding='utf-8')


def ended_by(pid: int):
    """Remembers the process, for its exit code once it is over."""
    kernel = ctypes.WinDLL('kernel32')
    kernel.OpenProcess.restype = ctypes.c_void_p
    handle, code = kernel.OpenProcess(0x1000, False, pid), ctypes.c_ulong()

    def ask() -> str:
        kernel.GetExitCodeProcess(ctypes.c_void_p(handle), ctypes.byref(code))
        return f'0x{code.value:08x}'
    return ask


def deeds(said: list[str]) -> dict:
    """What the tour did that shows which animations it had: how far it ran at each speed, and whether the wolf was hurt."""
    far = {found[1]: int(found[2]) for line in said if (found := re.match(r'(.+): (\d+) units in \d', line)) and not line.startswith('key ')}
    wolf = next((re.search(r'wolf from ([-\d.]+) to ([-\d.]+)', line) for line in said if line.startswith('fight:')), None)
    return far | {'wolf hurt': bool(wolf) and float(wolf[2]) < float(wolf[1])}


def did_the_same(results: list[dict]) -> bool:
    """Whether these runs are of the same game: the ways ran as far (within a fifth) and all fought or none did."""
    whole = [deeds(result['said']) for result in results if result['how'] == 'whole']
    every = {what: [one.get(what, 0) for one in whole] for what in (whole[0] if whole else ())}
    return all(min(values) >= 0.8 * max(values) for values in every.values())


def documents_now() -> tuple[dict, dict]:
    """The game's folder in the documents: what is in it, and its small files' contents."""
    documents = fingerprint(DOCUMENTS)
    return documents, {file: Path(file).read_bytes() for file in documents if os.path.getsize(file) < 1 << 22}


def documents_back(documents: dict, copies: dict) -> None:
    """Makes the game's folder in the documents as `documents_now` found it."""
    differ = compared(documents, fingerprint(DOCUMENTS))
    for file in differ['new']:
        Path(file).unlink()
    for file in differ['changed'] + differ['gone']:
        if file in copies:
            Path(file).write_bytes(copies[file])
    print('put back in the documents:', {what: len(files) for what, files in differ.items()})


def tour(where: Path, asked: float, only_start: bool = False) -> dict:
    """Follows the game to the end of the tour, with pictures of the steps that ask for one. `asked`: when its start was asked for.
    The manager's part (until the game's process is there) and the game's own (from there to the loaded save) are told apart.
    `only_start`: ended as soon as the game's process is there."""
    where.mkdir(parents=True)
    since, heard, last, code, most = time.time(), 0, time.time(), None, 0
    how, loaded, began, used, when = 'not started', None, None, {}, []
    frames.WRITTEN.unlink(missing_ok=True)
    while time.time() - since < LONGEST:
        game = next(iter(running('SkyrimSE.exe')), None)
        if not game:
            if code:
                how = f'ended by itself, {code()}'
                break
            if time.time() - since > 120:
                break
            time.sleep(0.3)
            continue
        if (parent := game.parent()) and parent.name().lower() == 'steam.exe':
            game.kill()
            how = "started by Steam, on the user's desktop: ended"
            break
        if not code:
            code, how, began = ended_by(game.pid), 'too long', game.create_time()
            if only_start:
                how = 'started'
                break
        try:
            mute(game.pid)
            most = max(most, game.memory_info().private >> 20)
            files, times = game.io_counters(), game.cpu_times()
            used = {'reads': files.read_count, 'read MB': files.read_bytes >> 20, 'processor s': round(times.user + times.system)}
        except Exception:  # noqa: BLE001 (no sound yet, or just ended)
            pass
        said = skyrim.said() if skyrim.LOG.is_file() and skyrim.LOG.stat().st_mtime > since else []
        for line in said[heard:]:
            loaded = loaded or skyrim.LOG.stat().st_mtime - began
            last = time.time()
            when.append((last, line))
            if line.lower().startswith('look '):
                time.sleep(1.5)
                for window in windows(game.pid, untitled=True)[:1]:
                    picture(window, where / f'{line[5:]}.png')
        heard = max(heard, len(said))
        if said and said[-1].lower() == 'done':  # (the game's scripts know no upper and lower case)
            how = 'whole'
            break
        flying = said and any(line.lower().startswith('stream ') and line.lower().endswith('begins') for line in said[-40:])
        if time.time() - last > (60 if flying else SILENT + (120 if not heard else 0)):  # (it says every second where it is)
            how = 'stuck'
            for window in windows(game.pid, untitled=True)[:1]:
                picture(window, where / 'stuck.png')
            break
        time.sleep(0.4)
    said = skyrim.said() if heard else []
    for game in running('SkyrimSE.exe'):
        game.kill()
        game.wait(20)
    if skyrim.LOG.is_file() and heard:
        shutil.copy(skyrim.LOG, where / 'Papyrus.log')
    (where / 'said.txt').write_text('\n'.join(said), encoding='utf-8')
    if frames.WRITTEN.is_file():
        shutil.copy(frames.WRITTEN, where)
    return {'how': how, **frames.streamed(when), 'manager s': round(began - asked, 1) if began else None, 'to the save s': round(loaded, 1) if loaded else None,
            'seconds': round(time.time() - since), 'most MB': most, **used, 'said': said}


def main() -> int:
    runs = next((int(a) for a in sys.argv[1:] if a.isdigit()), 3)
    exe = next((Path(a) for a in sys.argv[1:] if a.endswith('.exe')), ROOT / 'src-tauri/target/release/Stroma.exe')
    ways = next((a[5:].split(',') for a in sys.argv[1:] if a.startswith('ways=')), WAYS)
    if unknown := set(ways) - set(WAYS):
        sys.exit(f'no such way: {unknown}')
    if not ways[0].startswith('stroma'):
        sys.exit('a way of Stroma comes first: Mod Organizer 2 gets the plugin list it makes')
    on_hidden_desktop(runs * len(ways) * (LONGEST + 120) + 300)
    if not (GAME / 'SkyrimSE.exe').is_file():
        sys.exit(f'no copy of the game in {GAME}')
    shutil.rmtree(TO, ignore_errors=True)  # (links to mods are taken away as links: Python doesn't follow junctions)
    TO.mkdir(parents=True)
    ini, order = MO2 / 'ModOrganizer.ini', PROFILE / 'Load order.toml'
    kept = {file: file.read_bytes() for file in (ini, order, *(PROFILE / 'Settings').rglob('*.ini'), *LOCAL.glob('*.txt'))}
    real, untouched = real_game(), fingerprint(real_game())
    (documents, copies), saves = documents_now(), {file.name for file in SAVES.iterdir()}
    helper = MODS / skyrim.TOUR
    loose = [file for file in (MODS / 'SKSE64').iterdir() if file.is_file() and file.suffix in ('.exe', '.dll')]
    crashes = set((PROFILE / 'Settings').rglob('crash-*.log'))
    results: list[tuple[str, dict]] = []
    data = user_data()
    stroma = None

    def fresh() -> None:
        """The same start for each run: only the one save, no log."""
        for file in list(SAVES.iterdir()):
            if file.name not in saves:
                file.unlink() if file.is_file() else shutil.rmtree(file)
        skyrim.LOG.unlink(missing_ok=True)

    try:
        shutil.rmtree(helper, ignore_errors=True)
        skyrim.make_tour(GAME, helper, MODS / 'SKSE64/Data/scripts/Source', 'stream' in sys.argv[1:])
        with open(order, 'a', encoding='utf-8') as out:
            out.write(f'\n[[entry]]\nmod = "{skyrim.TOUR}"\nenabled = true\n\n[[plugin]]\nname = "{skyrim.TOUR}.esp"\nenabled = true\n')
        skyrim.with_log(PROFILE / 'Settings')
        for turn in range(1, runs + 1):
            for way in ways if turn % 2 else reversed(ways):  # (a later one finds more files in Windows' cache)
                fresh()
                if way.startswith('stroma'):
                    stroma = Live(exe, data, **{HIDDEN: '1', 'STROMA_STEAM': str(STEAM)})
                    game = stroma.ask('games')[0]
                    assert game['install'] and os.path.samefile(game['install'], GAME), game
                    said = {'updated': True, 'anyway': True, 'unfit': True}
                    if way == 'stroma outside':
                        stroma.ask('set_mods_outside', game=game['id'], on=True)
                        time.sleep(20)  # (the mods are made ready after the answer)
                        asked = time.time()
                        subprocess.Popen([exe, '--launch', GAME / 'SkyrimSE.exe'], cwd=GAME, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                         env=os.environ | STEAM_SAYS | {'STROMA_USER_DATA': str(data), 'STROMA_STEAM': str(STEAM)})
                    else:
                        asked = time.time()
                        answer = stroma.ask('launch_game', game=game['id'], profile='Default', said=said)
                        if answer['kind'] != 'started':
                            raise RuntimeError(f'not started: {json.dumps(answer)[:600]}')
                    result = tour(TO / f'{turn}-{way}', asked)
                    time.sleep(4)
                    if way == 'stroma outside':
                        stroma.ask('set_mods_outside', game=game['id'], on=False)
                    stroma.close()
                    stroma = None
                    if not (TO / 'plugins.txt').exists():
                        shutil.copy(LIBRARY / 'Generated/Launch Plugins.txt', TO / 'plugins.txt')
                else:
                    if not (TO / 'mo2').exists():
                        put_into_mo2(TO / 'plugins.txt')
                    own = TO / 'mo2/profiles/Tour/saves'
                    shutil.rmtree(own)
                    shutil.copytree(SAVES, own)
                    set_aside(beside_the_game(GAME))  # (this copy is the tests' own: Stroma puts its DLL in again)
                    for file in loose:
                        shutil.copy2(file, GAME)
                    env = {k: v for k, v in os.environ.items() if not k.startswith(('STROMA_', 'PYTHON'))}
                    shortcut = [MO2 / 'ModOrganizer.exe', '-p', 'Tour', 'moshortcut://:Tour']
                    if way == 'mo2 window':
                        manager = subprocess.Popen(shortcut[:-1], cwd=MO2, env=env | STEAM_SAYS)
                        time.sleep(20)
                        for window in windows(manager.pid):
                            picture(window, TO / f'{turn}-mo2 window.png')
                        asked = time.time()
                        subprocess.Popen([shortcut[0], shortcut[-1]], cwd=MO2, env=env | STEAM_SAYS)  # (it hands this to the open one)
                    else:
                        asked = time.time()
                        manager = subprocess.Popen(shortcut, cwd=MO2, env=env | STEAM_SAYS)
                    try:
                        result = tour(TO / f'{turn}-{way}', asked)
                    finally:
                        time.sleep(3)
                        manager.kill()
                        for file in loose:
                            (GAME / file.name).unlink(missing_ok=True)
                # (in a run of Stroma's the documents are the profile's)
                logs = [Path(file) for file in compared(documents, fingerprint(DOCUMENTS))['new'] if 'crash' in Path(file).name.lower()]
                logs += [file for file in (PROFILE / 'Settings').rglob('crash-*.log') if file not in crashes]
                for file in logs:
                    shutil.move(file, TO / f'{turn}-{way}' / file.name)
                result['crash logs'] = [file.name for file in logs]
                results.append((way, result))
                print(f'{turn} {way}:', {key: value for key, value in result.items() if key != 'said'}, flush=True)
                for line in result['said']:
                    if 'plugin ' not in line and not line.startswith('look '):
                        print('    ', line)
    finally:
        for game in running('SkyrimSE.exe'):
            game.kill()
        if stroma:
            print(stroma.close())
        time.sleep(1)
        fresh()
        shutil.rmtree(helper, ignore_errors=True)
        for file, content in kept.items():
            file.write_bytes(content)
        documents_back(documents, copies)
        (TO / 'results.json').write_text(json.dumps(results, indent=1), encoding='utf-8')
    touched = compared(untouched, fingerprint(real))
    print('the real game folder is as before:', not any(touched.values()), {what: files[:5] for what, files in touched.items()})
    lists = {way: {tuple(line for line in result['said'] if 'plugin ' in line) for one, result in results if one == way and result['said']}
             for way in ways}
    same = len(set().union(*lists.values())) == 1
    print('the same plugins in the same order in every run:', same, {way: [len(one) for one in every] for way, every in lists.items()})
    alike = did_the_same([result for _, result in results])
    print('they did the same:', alike, {way: deeds(next(result['said'] for one, result in results if one == way)) for way in ways})
    for way in ways:
        print(way, [result['how'] for one, result in results if one == way])
    return 0 if same and alike and not any(touched.values()) and all(result['how'] == 'whole' for way, result in results if way.startswith('stroma')) else 1


if __name__ == '__main__':
    sys.exit(main())
