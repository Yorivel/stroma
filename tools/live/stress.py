"""Many starts of the real games through Stroma, and a table of how they went. Each set is a run of `game.py`, which puts back
what it changes; other live tests can take their turn between two sets.

    python tools/live/stress.py                      every game that is set up here, ten starts each way
        --game "The Witcher 3"                       only this one (again for more)
        --way mods                                   only this way (again for more): mods, empty, hard, outside
        --times 3 --seconds 20                       so many starts, each watched for so long
        --stroma dist/0.66.0/Stroma.exe              another Stroma than the installed one: only a release's own
        --table 2026-12-28                           only the table, of the starts since then

The test's profile has copies of the saves and settings, so a game ended hard can't damage the user's.

The ways: `mods` is the profile in use with all its mods, `empty` one with none, `hard` the mods again, the game ended as if
it crashed and started again at once, `outside` its exe started without Stroma, as Steam or a shortcut does (only the games
with a test library: what it changes is in the library, not in the test's profile). A start is good when the game shows a window, has Stroma's file system in it and runs
until it is ended. Play Vanilla isn't among them: Steam starts the game then, which opens on the user's desktop.
"""
import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

from live import RUNS, TESTING

HOME = Path.home()
SKYRIM = 'Skyrim Special Edition'
DXVK = 'Instant Loading and Performance Boost (Vulkan - DXVK)'
#: Each game: its exe, where it keeps its saves (watched, they may not change), what else its runs need.
GAMES = {
    'Crimson Desert': ('CrimsonDesert.exe', HOME / 'AppData/Local/Pearl Abyss/CD/save', []),
    'Cyberpunk 2077': ('Cyberpunk2077.exe', HOME / 'Saved Games/CD Projekt Red/Cyberpunk 2077', []),
    'Hogwarts Legacy': ('HogwartsLegacy.exe', HOME / 'AppData/Local/Hogwarts Legacy/Saved/SaveGames', ['--anyway']),
    # (its own Direct3D 9 shows no window on a hidden desktop, with or without mods: DXVK stays on)
    'The Witcher - Enhanced Edition': ('witcher.exe', HOME / 'Documents/The Witcher/saves', ['--on', DXVK]),
    'The Witcher 3': ('witcher3.exe', HOME / 'Documents/The Witcher 3', ['--anyway']),
    SKYRIM: ('SkyrimSE.exe', HOME / 'Documents/My Games' / SKYRIM, ['--data', str(TESTING / 'data/skytools/user')]),
}
WAYS = {'mods': [], 'empty': ['--empty'], 'hard': ['--hard'], 'outside': ['--outside']}
#: The user data of a test library, where the game above plays the user's own list.
TEST_DATA = {'Cyberpunk 2077': TESTING / 'data/cplab/user', 'Hogwarts Legacy': TESTING / 'data/hogdata',
             'The Witcher 3': TESTING / 'data/w3ndata'}


def table(since: str) -> bool:
    """Prints how the starts since then went, a line per game and way; whether all were good."""
    starts = [json.loads(line) for line in (RUNS / 'starts.jsonl').read_text(encoding='utf-8').splitlines()]
    sets: dict[tuple[str, str], list[dict]] = {}
    for start in starts:
        if start['at'] >= since:
            sets.setdefault((start['game'], start['way']), []).append(start)
    print('| Game | Way | Good | First window (s) | Handles of Stroma, first and last | What went wrong |\n' + '| --- ' * 6 + '|')
    for (game, way), runs in sets.items():
        window = sorted(run['window'] for run in runs if run['window'] is not None)
        shown = f'{window[0]} to {window[-1]}, half within {window[len(window) // 2]}' if window else ''
        wrong = '; '.join(f"{run['number']}: {run['why']}" for run in runs if not run['good'])
        handles = f"{runs[0]['stroma handles']}, {runs[-1]['stroma handles']}"
        print(f"| {game} | {way} | {sum(run['good'] for run in runs)} of {len(runs)} | {shown} | {handles} | {wrong} |")
    return all(run['good'] for runs in sets.values() for run in runs)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--game', action='append', choices=GAMES)
    parser.add_argument('--way', action='append', choices=WAYS)
    parser.add_argument('--times', type=int, default=10)
    parser.add_argument('--seconds', type=int, default=30)
    parser.add_argument('--stroma')
    parser.add_argument('--table')
    args = parser.parse_args()
    if args.table:
        return 0 if table(args.table) else 1
    began, good = time.strftime('%F %T'), True
    for game in args.game or GAMES:
        exe, saves, more = GAMES[game]
        for way in args.way or WAYS:
            data = ['--data', str(TEST_DATA[game])] if way == 'outside' and game in TEST_DATA else []
            if way == 'outside' and '--data' not in more + data:
                print(f'{game}, {way}: no test library')
                continue
            command = [sys.executable, Path(__file__).with_name('game.py'), game, exe, str(args.seconds), '--times', str(args.times)]
            command += ['--own-saves', '--own-settings'] + WAYS[way] + more + data + (['--saves', saves] if saves.is_dir() else [])
            command += ['--stroma', args.stroma] if args.stroma else []
            log = RUNS / 'stress' / f'{game} {way}.txt'
            log.parent.mkdir(exist_ok=True)
            with log.open('w', encoding='utf-8') as out:
                ended = subprocess.run(command, stdout=out, stderr=subprocess.STDOUT, check=False).returncode
            good &= not ended
            print(f'{game}, {way}:', 'good' if not ended else f'NOT GOOD, see {log}', flush=True)
    return 0 if table(began) and good else 1


if __name__ == '__main__':
    sys.exit(main())
