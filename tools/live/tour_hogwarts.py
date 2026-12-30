"""Flies through Hogwarts Legacy by itself on a desktop nobody sees, with the test library's mods (#126).

    python tools/live/tour_hogwarts.py <folder of saves> <save, as HL-01-00> [--minutes <how long>] [what `game.py` takes: --stroma <exe>, --empty, --on <mod>]

`game.py` starts the game in a test profile with a copy of those saves and settings of its own, and puts everything back. A helper
(`savelab/hogwarts/tour`, a script for UE4SS, which the profile needs) loads the save and flies over the valley and back, as fast as the
game can hardly load; every pause between two pictures counts. With `--minutes` it goes on for so long, each time over other land. It can't
walk: the hidden game takes neither keys nor a script's steps for that.

Pictures and what the helper said go to `testing/runs/tour-hogwarts`. Ends with 1 when it wasn't whole, or when `game.py` found something else changed.
"""
import argparse
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

from live import DATA, ROOT, RUNS, hold, join_hidden_desktop, picture, profile_of, running, windows

NAME, EXE, TO, FILES = 'Hogwarts Legacy', 'HogwartsLegacy.exe', RUNS / 'tour-hogwarts', DATA / 'hogwarts-tour'
MOD = Path('Phoenix/Binaries/Win64/ue4ss/Mods/StromaTour')
SAVES = Path.home() / 'AppData/Local/Phoenix/Saved/SaveGames'
KEYS = {'f': ord('F'), 'space': 0x20}
#: How long until the world is there, and how long the helper may be silent then.
STARTS, SILENT = 420, 120


def helper(save: str, minutes: float, what: str = 'fly') -> Path:
    """The helper for this run, as files of a mod."""
    shutil.rmtree(FILES, ignore_errors=True)
    (FILES / MOD / 'Scripts').mkdir(parents=True)
    script = (Path(__file__).parent / 'savelab/hogwarts/tour/main.lua').read_text(encoding='utf-8')
    values = {'REPORT': (TO / 'report.txt').as_posix(), 'SAVE': save, 'CHARACTER': str(int(save.split('-')[1])), 'MINUTES': str(minutes), 'WHAT': what}
    for name, value in values.items():
        script = script.replace(f'@{name}@', value)
    (FILES / MOD / 'Scripts/main.lua').write_text(script, encoding='utf-8')
    (FILES / MOD / 'enabled.txt').touch()
    return FILES


def play(run: subprocess.Popen) -> str:
    """Follows the helper until it is done. How it went."""
    report, said, since, rounds, most, joined = TO / 'report.txt', [], time.time(), 0, 0, False
    last = since
    while run.poll() is None:
        time.sleep(0.4)
        process = next((one for one in running(EXE) if one.memory_info().rss > 300 << 20), None)  # (its starter has the same name)
        if not process:
            if said:
                return 'ended by itself'
            continue
        if not joined:
            join_hidden_desktop()
            joined, last = True, time.time()  # (it may have waited long for its turn)
        most = max(most, process.memory_info().private >> 20)
        lines = report.read_text(encoding='utf-8', errors='replace').splitlines() if report.is_file() else []
        for line in lines[len(said):]:
            last = time.time()
            window = next(iter(windows(process.pid, untitled=True)), None)
            if line.startswith('key ') and window:
                hold(window, [KEYS[line[4:]]], 0.12)
                continue
            print(f'{last - since:6.1f} s  {line}', flush=True)
            if line == 'round done':
                rounds += 1
                print(f'round {rounds}: {(last - since) / 60:.1f} min, {process.memory_info().private >> 20} MB, {process.num_handles()} handles, '
                      f'{process.num_threads()} threads', flush=True)
            if line.startswith('look ') and rounds < 2 and window:
                picture(window, TO / f'{line[5:]}.png')
        said = lines
        if any(line.startswith('FAILED') for line in said):
            return 'the flight failed'
        if said and said[-1] == 'done':
            print(f'most {most} MB')
            return 'whole'
        if time.time() - last > (SILENT if 'in the world' in said else STARTS):
            for number, window in enumerate(windows(process.pid, untitled=True)):
                picture(window, TO / f'stuck-{number}.png')
            return 'stuck'
    return 'the game did not start'


def main() -> int:
    parser = argparse.ArgumentParser(add_help=False)
    parser.add_argument('saves', type=Path)
    parser.add_argument('save')
    parser.add_argument('--minutes', type=float, default=0)
    parser.add_argument('--what', choices=['fly', 'save'], default='fly')
    parser.add_argument('--keep', type=Path)
    asked, others = parser.parse_known_args()
    if not re.fullmatch(r'HL-\d\d-\d\d', asked.save):
        sys.exit(f'{asked.save}: a save is called as HL-01-00')
    shutil.rmtree(TO, ignore_errors=True)
    TO.mkdir(parents=True)
    command = [sys.executable, Path(__file__).with_name('game.py'), NAME, EXE, str(1200 + round(asked.minutes * 60)), '--saves-from', asked.saves.resolve(),
               '--own-settings', '--saves', SAVES, '--anyway', '--files', helper(asked.save, asked.minutes, asked.what), *others]
    how, since = 'the game did not start', time.time()
    with (TO / 'game.txt').open('w', encoding='utf-8') as out:
        run = subprocess.Popen(command, cwd=ROOT, stdout=out, stderr=subprocess.STDOUT)
        try:
            how = play(run)
            if asked.keep and how == 'whole':
                shutil.copytree(profile_of(NAME, since) / 'Saves', asked.keep)
        finally:
            with (RUNS / 'steer.txt').open('a', encoding='utf-8') as steer:
                steer.write('end\n')
            run.wait()
    ended = (TO / 'game.txt').read_text(encoding='utf-8', errors='replace').splitlines()
    print('\n'.join(line[:300] for line in ended if line.startswith(('launch', 'ran until', 'ENDED', 'profiles and'))))
    print(f"the flight: {how}; what was left behind: {'as before' if not run.returncode else 'NOT GOOD, see game.txt'}")
    return 0 if how == 'whole' and not run.returncode else 1


if __name__ == '__main__':
    sys.exit(main())
