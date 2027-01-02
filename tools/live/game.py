"""A real game started through Stroma on the real setup, on a hidden desktop and in a profile of its own, and put back after.

    python tools/live/game.py "Crimson Desert" CrimsonDesert.exe 60
        --stroma dist/0.60.0/Stroma.exe   another Stroma than the installed one (0.60.0 and older have Steam start the
                                          game, on the user's desktop: such a run is ended at once)
        --copy-of DefaultTest             the profile to start from (else the one in use)
        --on "Some Mod"                   a mod to turn on in the test's profile (again for more)
        --off "Some Mod"                  one to turn off (again for more)
        --files <folder>                  game files (by their game paths) that win over all mods, for this run only (again for more)
        --data <folder>                   Stroma's user data to run with, not the user's: a library in `testing/data`
        --own-saves                       the test's profile gets its own copy of the saves: a loaded game saves there
        --saves-from <folder>             its own saves are what is in that folder instead (an empty one: a new game)
        --own-settings                    and of the settings: what the game writes into them stays in the test
        --setting CrossProgression=false  a line of its own settings with that value (again for more)
        --saves <folder>                  the game's own saves, to keep a copy and watch them
        --times 10                        so many starts, one after the other; each is a line in `testing/runs/starts.jsonl`
        --empty                           the test's profile has no mods on
        --hard                            the game is ended as if it crashed, and started again as soon as Stroma allows it
        --outside                         Stroma is closed and the game's exe started without it, as Steam does (only with --data);
                                          a game with Stroma's line in Steam: that line, and Stroma stays open
        --anyway                          plays though the game's folder has files that aren't the game's, or a mod doesn't
                                          fit the game's version; the user's own answers to those questions stay open
        --at 40=enter --at 60=picture     after so many seconds a key for its window, or a picture of it (again for more,
                                          pictures go to `testing/runs/pictures/<seconds>.png`), or `level`: how loud it is,
                                          or `text`: what a window of Windows' own parts says (an error message), or
                                          `size`: the memory and open handles of the game and of Stroma, or a
                                          click at a place of the picture: `--at 40=1280,700`
        --every 300=size                  the same again and again: a long session

While the game runs, each line added to `testing/runs/steer.txt` is done at once as an `--at` would be (its picture is named
after the second), and `end` ends the run: pages nobody has seen yet take one start, not one for each guess.

Before: the user's settings, the profiles, Game Output and the saves are copied to `testing/backups/<game>`. After: the
test's profile and what the run put into Game Output are gone, files it changed there are as before, and the games name
the installed Stroma again. Ends with 1 when the game didn't run until the end or something else changed.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
import winreg
from pathlib import Path
from typing import NamedTuple

import psutil

from live import (BACKUPS, HIDDEN, INSTALLED, RUNS, USER_DATA, Live, beside_the_game, click, compared, fingerprint, is_note, level, mute,
                  on_hidden_desktop, picture, press, put_back_beside, running, set_aside, texts, user32, windows)

PROFILE = 'Claude Test'


def put_back(output: Path, backup: Path, before: dict[str, str]) -> None:
    """Game Output as it was; what the run wrote is kept in `testing/runs/output`."""
    changes = compared(before, fingerprint(output))
    shutil.rmtree(RUNS / 'output', ignore_errors=True)
    for path in changes['new'] + changes['changed']:
        kept = RUNS / 'output' / Path(path).relative_to(output)
        kept.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, kept)
    for path in changes['new']:
        Path(path).unlink()
    for path in changes['gone'] + changes['changed']:
        Path(path).unlink(missing_ok=True)  # (a link to the newest log: written through, the old text would be in the new one)
        shutil.copy2(backup / Path(path).relative_to(output), path, follow_symlinks=False)
    for kept in (f for f in backup.rglob('*') if f.is_symlink()):
        link = output / kept.relative_to(backup)
        if not link.is_symlink() or os.readlink(link) != os.readlink(kept):
            link.unlink(missing_ok=True)
            shutil.copy2(kept, link, follow_symlinks=False)
    for folder in sorted((f for f in output.rglob('*') if f.is_dir()), reverse=True):
        if not any(folder.iterdir()) and not (backup / folder.relative_to(output)).exists():
            folder.rmdir()
    left = compared(before, fingerprint(output))
    print('Game Output put back:', {what: len(found) for what, found in changes.items()}, 'left:', left)


def change_settings(folder: Path, wanted: list[str]) -> None:
    """Gives lines (`name=value`) of the settings files in `folder` other values; ends the run where there is none."""
    for line in wanted:
        name, changed = line.split('=', 1)[0] + '=', 0
        for file in folder.rglob('*.*'):
            before = file.read_bytes().split(b'\n')
            after = [line.encode() + b'\r' * old.endswith(b'\r') if old.startswith(name.encode()) else old for old in before]
            changed += before != after
            file.write_bytes(b'\n'.join(after))
        if not changed:
            raise SystemExit(f'no setting to change for {line}')
        print('setting:', line)


def installed_again(exe: Path) -> None:
    """The games' notes name the Stroma that ran last: the installed one takes them back, once the other is out of the way."""
    aside = exe.with_name(exe.name + '.aside')
    exe.rename(aside)
    try:
        stroma = Live(INSTALLED)
        time.sleep(8)
        games = stroma.ask('games')
        print('installed Stroma opened:', stroma.close())
        for game in games:
            for note in filter(is_note, Path(game['install'] or 'none').rglob('*.toml')):
                named = [line for line in note.read_text(encoding='utf-8').splitlines() if line.startswith('notice')]
                print(f'  {game["name"]}:', named)
    finally:
        aside.rename(exe)


def steam_has(app: int) -> Path | None:
    """The folder Steam has the game in, as Stroma finds it."""
    root = os.environ.get('STROMA_STEAM')
    if not root:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\Valve\Steam') as key:
            root = winreg.QueryValueEx(key, 'SteamPath')[0]
    listed = (Path(root) / 'steamapps/libraryfolders.vdf').read_text(encoding='utf-8')
    for library in re.findall(r'"path"\s+"(.*)"', listed):
        note = Path(library.replace('\\\\', '\\')) / 'steamapps' / f'appmanifest_{app}.acf'
        if note.is_file():
            return note.parent / 'common' / re.search(r'"installdir"\s+"(.*)"', note.read_text(encoding='utf-8'))[1]
    return None


def put_answer_back(data: Path, backup: Path, app: int) -> None:
    """What the user said to files in the game's folder that aren't the game's, as it was before the run."""
    now, was = (folder / 'User' / 'Verified' / f'{app}.toml' for folder in (data, backup))
    if was.exists():
        shutil.copy2(was, now)
    elif now.exists():  # (which files are as Steam installed them stays: else each run reads the whole game again)
        text = now.read_text(encoding='utf-8')
        now.write_text(re.sub(r'(?ms)^\[accepted\].*?(?=^\[|\Z)', '', text), encoding='utf-8')
    print('answer about the folder put back')


KEYS = {'enter': 0x0D, 'esc': 0x1B, 'space': 0x20, 'tab': 0x09, 'left': 0x25, 'up': 0x26, 'right': 0x27, 'down': 0x28}

#: A click, by its place in the picture: `1280,700`.
PLACE = re.compile(r'(\d+),(\d+)')

#: What to do now, written while the game runs.
STEER = RUNS / 'steer.txt'


def known(what: str) -> bool:
    return what in (*KEYS, 'level', 'size', 'picture', 'text') or len(what) == 1 or bool(PLACE.fullmatch(what))


def act(process: psutil.Process, at: int, what: str) -> None:
    """Presses the key `what` in the program's window, or takes a picture of it."""
    if what == 'level':
        print(f'{at} s: level', level(process.pid))
        return
    if what == 'size':
        for one in [process, *running('Stroma.exe')]:
            print(f'{at} s: size {one.name()}: {one.memory_info().private >> 20} MB, {one.num_handles()} handles', flush=True)
        return
    for number, window in enumerate(windows(process.pid, untitled=True)):
        if user32.IsHungAppWindow(window):  # (a picture of it would never come)
            print(f'{at} s: the game does not answer (it may be loading)')
            continue
        if what == 'picture':
            print(f'{at} s: picture', picture(window, RUNS / 'pictures' / f'{at}{"-" + str(number + 1) if number else ""}.png'))
        elif what == 'text':
            print(f'{at} s: text\n{texts(window)}')
        elif place := PLACE.fullmatch(what):
            click(window, int(place[1]), int(place[2]))
            print(f'{at} s: click at {what}')
        else:
            press(window, KEYS.get(what) or ord(what.upper()))
            print(f'{at} s: {what}')


class Run(NamedTuple):
    """How one start of a game went."""
    good: bool
    #: What went wrong, in words; empty when it is good.
    why: str = ''
    #: Seconds from the start of its process to its first window.
    window: float | None = None


def play(stroma: Live, game: dict, name: str, seconds: int, acts: list[tuple[int, str]],
         anyway: bool = False, play_anyway: bool = False, hard: bool = False) -> Run:
    """Launches it and watches it."""
    ask = {'game': game['id'], 'profile': PROFILE, 'said': {'updated': False, 'anyway': anyway, 'unfit': anyway}}
    stroma.page._socket().settimeout(900)  # (the first launch of a game reads all of its files)
    since = time.time()
    answer = stroma.ask('launch_game', **ask)
    print(f'launch ({time.time() - since:.1f} s):', json.dumps(answer)[:600])
    for kind, said in (('notVanilla', 'anyway'), ('unfit', 'unfit')) if play_anyway else ():
        if answer['kind'] == kind and not answer.get('inTheWay'):  # (else a file is moved out)
            ask['said'][said] = True
            answer = stroma.ask('launch_game', **ask)
            print('launch again:', json.dumps(answer)[:600])
    if answer['kind'] != 'started':
        return Run(False, f'Stroma asked: {answer["kind"]}')
    try:
        run = watch(name, seconds, acts)
        print('Stroma says:', json.dumps(stroma.ask('running_games'))[:600])
    finally:  # (a game left running holds its files, and nothing could be put back)
        end_game(name, hard)
    return run


def play_often(stroma: Live | None, game: dict, args: argparse.Namespace, acts: list[tuple[int, str]]) -> Run:
    """Launches it `--times` times (without Stroma: its exe); each start is written down, and the first that went wrong is
    the answer."""
    way = ('empty' if args.empty else 'mods') + ' hard' * args.hard + ' outside' * args.outside
    # (a game that Steam starts through Stroma's line comes back to this one, open or not)
    line = [args.stroma, '--launch'] if args.outside and stroma else []
    core, runs = stroma and psutil.Process(stroma.process.pid), []
    exe = next(Path(game['install']).rglob(args.exe)) if args.outside else None
    for number in range(1, args.times + 1):
        since, size = time.time(), {'stroma MB': 0, 'stroma handles': 0}
        if core and not line:
            run = play_once(stroma, game, args, acts.copy())
        else:
            run = play_outside([*line, exe], game['appId'], args.data, args.seconds, acts.copy(), args.hard)
        if core:
            run = until_known(stroma, run)
            size = {'stroma MB': core.memory_info().rss >> 20, 'stroma handles': core.num_handles()}
        told = {'game': args.game, 'way': way, 'number': number, 'at': time.strftime('%F %T'), **run._asdict(),
                'took': round(time.time() - since, 1), **size}
        with (RUNS / 'starts.jsonl').open('a', encoding='utf-8') as log:
            log.write(json.dumps(told) + '\n')
        print('start:', json.dumps(told), flush=True)
        runs.append(run)
    return next((run for run in runs if not run.good), runs[0])


def play_once(stroma: Live, game: dict, args: argparse.Namespace, acts: list[tuple[int, str]]) -> Run:
    """Launches it through Stroma."""
    try:
        run = play(stroma, game, args.exe, args.seconds, acts, bool(args.data), args.anyway, args.hard)
    except RuntimeError as error:  # (Stroma refused)
        run = Run(False, str(error))
    return run


def until_known(stroma: Live, run: Run) -> Run:
    """`run`, once Stroma knows that the game ended."""
    until = time.time() + 60
    while stroma.ask('running_games') and time.time() < until:
        time.sleep(0.2)
    if stroma.ask('running_games') and run.good:
        run = run._replace(good=False, why='Stroma still calls it running a minute after its end')
    return run


def play_outside(command: list, app: int, data: Path, seconds: int, acts: list[tuple[int, str]], hard: bool = False) -> Run:
    """Starts what Steam would start (the game's own exe, which comes last, or Stroma's line with it), and watches it."""
    exe = command[-1]
    more = {'SteamAppId': str(app), 'SteamGameId': str(app), 'STROMA_USER_DATA': str(data)}
    subprocess.Popen(command, cwd=exe.parent, env=os.environ | more, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        run = watch(exe.name, seconds, acts)
    finally:
        end_game(exe.name, hard)
    return run


def watch(name: str, seconds: int, acts: list[tuple[int, str]]) -> Run:
    """Watches the game from its start on: it has to run for `seconds`, with Stroma in it."""
    end = time.time() + 30
    while not (found := running(name)):
        if time.time() > end:
            print('the game did not start')
            return Run(False, 'did not start')
        time.sleep(0.3)
    process, since, seen, window = found[0], time.time(), set(), None
    STEER.write_text('', encoding='utf-8')
    steered = 0
    if process.parent() and process.parent().name().lower() == 'steam.exe':
        process.kill()
        print('Steam started the game, which opens it on the user\'s desktop: ended')
        return Run(False, 'started by Steam')
    # (many mods can keep a game from its first window for longer than it is watched)
    while time.time() < since + (seconds if window else max(seconds, 90)) and process.is_running():
        # (Hogwarts Legacy's starter has the game's name)
        process = next((child for child in process.children() if child.name().lower() == name.lower()), process)
        mute(process.pid)
        if window is None and windows(process.pid, untitled=True):
            window = round(time.time() - since, 1)
        while acts and time.time() >= since + acts[0][0]:
            act(process, *acts.pop(0))
        lines = STEER.read_text(encoding='utf-8').split('\n')[:-1]  # (the last one may be half written)
        for what in lines[steered:]:
            if what == 'end':
                break
            if known(what):
                act(process, int(time.time() - since), what)
            else:
                print(f'no such key: {what}')
        steered = len(lines)
        sys.stdout.flush()
        if 'end' in lines:
            break
        try:
            seen |= {Path(m.path).name.lower() for m in process.memory_maps()}
        except psutil.Error:
            pass
        time.sleep(1)
    ran = process.is_running()
    print('ran until the end' if ran else 'ENDED BY ITSELF', '| Stroma in it:', sorted(n for n in seen if 'stroma' in n))
    if not ran:
        return Run(False, f'ended by itself after {time.time() - since:.0f} s', window)
    if not {'stromavfs.dll', 'stromavfs.x86.dll'} & seen:
        print('NOTHING OF STROMA IN IT: the game ran without mods')
        return Run(False, 'ran without mods', window)
    return Run(window is not None, '' if window else 'no window', window)


def end_game(name: str, hard: bool = False) -> None:
    """Closes it by its window, or by force when it doesn't (`hard`: at once, as a crash does)."""
    if hard:
        for process in running(name):
            process.kill()
        return
    for process in running(name):
        for window in windows(process.pid, untitled=True):
            user32.PostMessageW(window, 0x10, 0, 0)
        try:
            process.wait(12)
        except psutil.TimeoutExpired:
            process.kill()
    time.sleep(6)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('game')
    parser.add_argument('exe')
    parser.add_argument('seconds', type=int)
    parser.add_argument('--stroma', type=lambda path: Path(path).resolve(), default=INSTALLED)
    parser.add_argument('--copy-of')
    parser.add_argument('--on', action='append', default=[])
    parser.add_argument('--off', action='append', default=[])
    parser.add_argument('--saves', type=Path)
    parser.add_argument('--own-saves', action='store_true')
    parser.add_argument('--saves-from', type=Path)
    parser.add_argument('--own-settings', action='store_true')
    parser.add_argument('--setting', action='append', default=[])
    parser.add_argument('--files', type=Path, action='append', default=[])
    parser.add_argument('--data', type=lambda path: Path(path).resolve())
    parser.add_argument('--at', action='append', default=[])
    parser.add_argument('--every', action='append', default=[])
    parser.add_argument('--outside', action='store_true')
    parser.add_argument('--anyway', action='store_true')
    parser.add_argument('--times', type=int, default=1)
    parser.add_argument('--empty', action='store_true')
    parser.add_argument('--hard', action='store_true')
    args = parser.parse_args()
    if args.outside and not args.data:
        sys.exit('--outside changes which profile the game plays: only with --data')
    on_hidden_desktop(args.times * (args.seconds + 60) + 900)
    acts = [(int(at), what) for at, _, what in (act.partition('=') for act in args.at)]
    for every, _, what in (act.partition('=') for act in args.every):
        acts += [(at, what) for at in range(int(every), args.seconds, int(every))]
    acts.sort()
    if unknown := {what for _, what in acts if not known(what)}:
        sys.exit(f'no such key: {unknown}. By name: {list(KEYS)}')
    if busy := [name for name in ('Stroma.exe', args.exe) if running(name)]:
        sys.exit(f'runs already: {busy}')

    backup = BACKUPS / args.game
    unfinished = backup / 'not put back'  # there until all is as before: the next run may not overwrite the copies
    if unfinished.exists():
        sys.exit(f'a run was cut short: put back what is in {backup} (Profiles, Game Output), then delete "{unfinished.name}" there')
    shutil.rmtree(backup, ignore_errors=True)
    shutil.copytree((args.data or USER_DATA) / 'User', backup / 'User')
    if args.saves:
        shutil.copytree(args.saves, backup / 'Saves')
    stroma, made, ran = Live(args.stroma, args.data, **{HIDDEN: '1'}), False, False  # (Stroma starts the game itself)
    profiles = output = None
    try:
        game = next(game for game in stroma.ask('games') if game['name'] == args.game)
        # (a launch goes to where Steam has the game, whatever the test library says: `STROMA_STEAM` names another Steam)
        if (steam := steam_has(game['appId'])) and steam != Path(game['install']):
            sys.exit(f"the test library means {game['install']}, but Steam has the game in {steam}")
        setup = Path(game['library']) / game['name']
        profiles, output = setup / 'Profiles', setup / 'Game Output'
        if (profiles / PROFILE).exists():
            sys.exit(f'{profiles / PROFILE} is there already: a run was cut short')
        shutil.copytree(profiles, backup / 'Profiles')
        shutil.copytree(output, backup / 'Game Output', symlinks=True)
        kept = {folder: fingerprint(folder) for folder in filter(None, (profiles, args.saves))}
        written = fingerprint(output)
        beside = beside_the_game(Path(game['install']))
        unfinished.touch()
        source = None if args.empty else args.copy_of or game['profile']
        stroma.ask('create_profile', game=game['id'], profile=game['profile'], name=PROFILE, copyOf=source)
        made = True
        for mods, on in ((args.on, True), (args.off, False)):
            if mods:
                stroma.ask('set_mod_enabled', game=game['id'], profile=PROFILE, names=mods, enabled=on)
        for kind in ['saves'] * bool(args.own_saves or args.saves_from) + ['settings'] * (args.own_settings or bool(args.setting)):
            if not (profiles / PROFILE / kind.capitalize()).exists():  # (the profile it is a copy of may have its own)
                stroma.ask('set_own_folders', game=game['id'], profile=PROFILE, name=PROFILE, kind=kind, on=True,
                           start='empty' if kind == 'saves' and args.saves_from else 'copy', off=None)
        if args.saves_from:  # (laid out as a profile's: `<the folder's name in the game>\...`)
            shutil.copytree(args.saves_from, profiles / PROFILE / 'Saves', dirs_exist_ok=True)
        print('profile:', profiles / PROFILE)
        change_settings(profiles / PROFILE / 'Settings', args.setting)
        for folder, path in ((folder, path) for folder in args.files for path in folder.rglob('*')):
            to = output / path.relative_to(folder)
            if path.is_file() and not to.exists():  # (removed with what the run wrote)
                to.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(path, to)
        if args.outside:
            set_aside(beside)
            stroma.ask('switch_profile', game=game['id'], profile=PROFILE)
            stroma.ask('set_mods_outside', game=game['id'], on=True)
            time.sleep(20)  # (the default profile's mods are made ready after the answer)
            if game['throughSteam']:  # (a Stroma that isn't open would open on the user's desktop)
                stroma.page.js('setTimeout(() => location.reload(), 100) && 1')  # (its window doesn't know of the new main profile)
                time.sleep(5)
                stroma.page = stroma.window()
                ran = play_often(stroma, game, args, acts).good
            else:
                print('Stroma:', stroma.close())
                ran = play_often(None, game, args, acts).good
                stroma = Live(args.stroma, args.data, **{HIDDEN: '1'})
        else:
            ran = play_often(stroma, game, args, acts).good
    finally:
        if made:
            shutil.rmtree(RUNS / 'Settings', ignore_errors=True)
            if (settings := profiles / PROFILE / 'Settings').exists():
                shutil.copytree(settings, RUNS / 'Settings')
            if args.outside:
                stroma.ask('set_mods_outside', game=game['id'], on=False)
                stroma.ask('switch_profile', game=game['id'], profile=game['profile'])
            try:
                stroma.ask('delete_profile', game=game['id'], profile=PROFILE, main=None)
            except Exception as error:  # noqa: BLE001 (no Recycle Bin, or Stroma is gone; it is this run's own)
                print('removed by the test:', str(error)[:120])
        try:
            print('Stroma:', stroma.close())
        except Exception as error:  # noqa: BLE001 (it is gone: what comes next matters more)
            print('Stroma could not be closed:', error)
        if args.anyway and made:
            put_answer_back(args.data or USER_DATA, backup, game['appId'])
        if made:
            shutil.rmtree(profiles / PROFILE, ignore_errors=True)
            put_back(output, backup / 'Game Output', written)
        unfinished.unlink(missing_ok=True)
        if args.stroma != INSTALLED and not args.data:
            installed_again(args.stroma)
    other = {str(folder): compared(before, fingerprint(folder)) for folder, before in kept.items()}
    good = ran and not any(found for changes in other.values() for found in changes.values())
    if changed := put_back_beside(beside, Path(game['install'])):
        print("beside the game's program, put back:", changed)
        good = good and (args.outside or bool(args.data))  # (set aside by the run itself, or the other Stroma's own)
    print('profiles and saves:', other)
    print('GOOD' if good else 'NOT GOOD')
    return 0 if good else 1


if __name__ == '__main__':
    sys.exit(main())
