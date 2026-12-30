"""Plays Crimson Desert by itself on a desktop nobody sees, with the mods of a profile (#126).

    python tools/live/tour_crimson.py [--minutes <how long>] [what `game.py` takes: --stroma <exe>, --copy-of <profile>, --empty, --on <mod>, --files <folder>]

`game.py` starts the game in a test profile with its own copy of the saves and settings, and puts everything back. This script plays
beside it, by keys and clicks as messages: loads the last save, walks, runs, jumps, fights, opens the map and the bag, saves into an
empty slot, loads that save and walks again. With `--minutes` it goes on for so long: it loads that save, walks about, fights and
opens the menus, again and again, and writes down what the game holds each time (`rounds.tsv`). It goes by what the game shows (the ring of the small map, the line under the menu's tab),
not by time. Never touched: Cross-Save, which goes online, and Delete.

Pictures go to `testing/runs/tour-crimson`. Ends with 1 when it wasn't whole, or when `game.py` found something else changed.
"""
import argparse
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import psutil
from PIL import Image, ImageChops, ImageStat

from live import DATA, ROOT, RUNS, click, hold, join_hidden_desktop, picture, running, size_of, windows

EXE, TO = 'CrimsonDesert.exe', RUNS / 'tour-crimson'
SAVES = Path.home() / 'AppData/Local/Pearl Abyss/CD/save'
#: Places are for a window of 2560x1440. The menu gets as wide as the window and stays in its middle, also where that is 4:3 (some mods
#: change the window); the small map and the title's keys stay at the bottom.
WIDE, HIGH = 2560, 1440
SIZES = ((2560, 1440), (1152, 864))
TAB, RING, TITLE = (130, 50, 1110, 100), (10, 1140, 340, 1420), (1890, 1290, 2440, 1335)
OTHERS, SAVE, LOAD = (965, 60), (870, 500), (1660, 500)
#: The first row in the lists of saves, how far apart they are, and in each where its title is and the mark of a save made by hand.
ROW, APART, ROWS, NAMED, MARKED = (560, 353), 137, 7, (180, -16, 345, 16), (165, -50, 250, -22)
KEYS = {'esc': 0x1B, 'space': 0x20, 'shift': 0x10}
#: How long a load may take, in seconds.
LOADS = 240


class Ended(RuntimeError):
    """The tour can't go on."""


class Tour:
    """The running game, played by its window."""

    def __init__(self, process: psutil.Process, window: int):
        self.process, self.window, self.since, self.most, self.last = process, window, time.time(), 0, None

    def say(self, what: str) -> None:
        print(f'{time.time() - self.since:6.1f} s  {what}', flush=True)

    def look(self, name: str = 'now') -> Image.Image:
        if not self.process.is_running():
            raise Ended('the game ended by itself')
        self.most = max(self.most, self.process.memory_info().private >> 20)
        until = time.time() + 60
        while (came := picture(self.window, TO / f'{name}.png')).startswith('none'):  # (busy at its start; an older picture would be a lie)
            if not self.process.is_running():
                raise Ended('the game ended by itself')
            if time.time() > until:
                raise Ended(f'no picture for a minute: {came}')
            time.sleep(1)
        seen = Image.open(TO / f'{name}.png').convert('RGB')
        if seen.size not in SIZES:
            raise Ended(f'the window is {seen.size}, which nobody has looked at yet')
        self.last = seen
        return seen

    def keys(self, what: str, seconds: float = 0.12, wait: float = 1) -> None:
        hold(self.window, [KEYS.get(key) or ord(key.upper()) for key in what.split('+')], seconds)
        time.sleep(wait)

    def click(self, place: tuple[int, int], wait: float = 2) -> None:
        click(self.window, *scaled(self.last, place))
        time.sleep(wait)

    def until(self, what: str, true, seconds: float, times: int = 1) -> None:
        """Waits until `true` holds for so many looks in a row."""
        end, held = time.time() + seconds, 0
        while held < times:
            if time.time() > end:
                self.look(f'missing {what}')
                raise Ended(f'{what}: not within {seconds:.0f} s')
            held = held + 1 if true(self.look()) else 0
            time.sleep(1.5)

    def into_the_world(self, name: str) -> None:
        began = time.time()
        self.until('the world', in_world, LOADS, 4)
        # (the ring is there shortly before the game takes keys)
        for _ in range(20):
            self.keys('esc', wait=2)
            if in_menu(self.look()):
                break
        else:
            raise Ended('the world is there, but the game takes no keys')
        self.keys('esc', wait=2)
        self.until('the world again', in_world, 20)
        self.look(name)
        self.say(f'in the world after {time.time() - began:.0f} s')

    def moves(self, name: str, what: str, seconds: float) -> None:
        """Holds keys, and sees that the picture changed as it only does when somebody moves."""
        end = time.time() + 30
        while (still := self.still()) > 6 and time.time() < end:  # (the world still appears, or he comes to a stop)
            pass
        before = self.look()
        self.keys(what, seconds)
        moved = changed(before, self.look(name))
        self.say(f'{name}: the picture changed by {moved:.0f}, standing still by {still:.0f}')
        if moved < 10:
            raise Ended(f'{name}: nothing moved')

    def still(self) -> float:
        before = self.look()
        time.sleep(1.5)
        return changed(before, self.look())


def scaled(seen: Image.Image, box: tuple[int, ...], bottom: bool = False) -> tuple[int, ...]:
    """Places for 2560x1440 in this window."""
    scale = seen.width / WIDE
    down = seen.height - HIGH * scale
    return tuple(round(at * scale + (down if bottom else down / 2) * (number % 2)) for number, at in enumerate(box))


def share(seen: Image.Image, box: tuple[int, ...], true, bottom: bool = False) -> float:
    """How many of a thousand points in the box are of that kind."""
    points = seen.crop(scaled(seen, box, bottom)).get_flattened_data()
    return 1000 * sum(true(*point) for point in points) / len(points)


def in_world(seen: Image.Image) -> bool:
    """Whether the small map's coloured ring is there."""
    return share(seen, RING, lambda *point: max(point) - min(point) > 90, bottom=True) > 10


def in_menu(seen: Image.Image) -> bool:
    """Whether a tab of the menu has its golden line."""
    return share(seen, TAB, lambda r, g, b: r > 190 and 120 < g < 215 and b < 130 and r - b > 80) > 3


def at_title(seen: Image.Image) -> bool:
    """The title is black but for its name and the keys at the bottom right."""
    def light(r, g, b):
        return min(r, g, b) > 90
    return share(seen, (0, 0, WIDE, HIGH), light) < 60 and share(seen, TITLE, light, bottom=True) > 20


def rows(seen: Image.Image, part: tuple[int, ...]) -> set[int]:
    """The rows in the list of saves that have something golden there: a title (`NAMED`), or the mark of one made by hand (`MARKED`)."""
    left, top, right, low = part
    places = ((left, ROW[1] + row * APART + top, right, ROW[1] + row * APART + low) for row in range(ROWS))
    return {row for row, box in enumerate(places) if share(seen, box, lambda r, g, b: r > 120 and r - b > 45 and g > 70) > 30}


def place_of(row: int) -> tuple[int, int]:
    return ROW[0], ROW[1] + row * APART


def changed(one: Image.Image, other: Image.Image) -> float:
    """How far two pictures differ, 0 to 255, blurred: water and leaves that move count little (3 or so), a walk 14 and more."""
    small = [seen.convert('L').crop((0, seen.height // 14, seen.width, seen.height * 4 // 5)).resize((72, 40), Image.Resampling.BOX) for seen in (one, other)]
    return ImageStat.Stat(ImageChops.difference(*small)).mean[0]


def play(tour: Tour, saves: Path) -> set[int]:
    """The tour. The row of the save it made."""
    tour.until('the title', at_title, 180, 2)
    tour.say('at the title')
    tour.keys('e')
    tour.into_the_world('1-loaded')
    tour.moves('2-walked', 'w', 4)
    tour.moves('3-ran', 'shift+w', 4)
    tour.keys('space', wait=0.3)
    tour.look('4-jumped')
    time.sleep(2)
    for name in ('5-drew', '6-struck', '7-struck'):
        tour.click((WIDE // 2, HIGH // 2), 0.5)
        tour.look(name)
    time.sleep(2)
    for key, name in (('m', '8-map'), ('i', '9-bag')):
        tour.keys(key, wait=3)
        if not in_menu(tour.look(name)):
            raise Ended(f'{name}: not opened')
        tour.keys('esc', wait=2)
        tour.until('the world', in_world, 20)
    tour.say('fought, map and bag opened')

    before = {file: file.stat().st_mtime for file in saves.rglob('*.save')}
    tour.keys('esc', wait=2)
    tour.click(OTHERS)
    tour.click(SAVE, 3)
    seen = tour.look('10-to-save')
    free, marked = min(set(range(ROWS)) - rows(seen, NAMED), default=None), rows(seen, MARKED)
    if free is None or not in_menu(seen):
        raise Ended('no empty slot in sight')
    tour.click(place_of(free))
    tour.keys('space', wait=2)
    tour.keys('space', 1.5, 5)
    own = rows(tour.look('11-saved'), MARKED) - marked
    new = {file.parent.name for file in saves.rglob('*.save') if before.get(file) != file.stat().st_mtime}
    tour.say(f'saved: {sorted(new)}')
    if len(own) != 1 or not new:
        raise Ended(f'saved in {sorted(new)}, in the list new: {own}')
    for _ in range(3):  # (one step back at a time: the page before, then the world)
        tour.keys('esc', wait=2)
        if in_world(tour.look()):
            break
    load(tour, own, '12-to-load', '13-loaded-again')
    tour.moves('14-walked', 'w', 4)
    return own


def load(tour: Tour, own: set[int], listed: str, loaded: str) -> None:
    """Loads the save the tour made, from the world."""
    tour.keys('esc', wait=2)
    tour.click(OTHERS)
    tour.click(LOAD, 3)
    if not own <= rows(tour.look(listed), MARKED):
        raise Ended('the new save is not in the list')
    tour.click(place_of(*own))
    tour.keys('space', wait=2)
    tour.keys('space', 1.5, 5)
    tour.until('the loading screen', lambda seen: not in_world(seen) and not in_menu(seen), 20)
    tour.into_the_world(loaded)


def go_on(tour: Tour, own: set[int], minutes: float) -> None:
    """Plays on in rounds that each begin with loading the save, so that none depends on where the one before ended."""
    end, number = time.time() + minutes * 60, 0
    with (TO / 'rounds.tsv').open('w', encoding='utf-8') as table:
        print('round', 'minutes', 'MB', 'handles', 'threads', 'moves', sep='\t', file=table, flush=True)
        while time.time() < end:
            number += 1
            load(tour, own, 'round-to-load', f'round-{number:02}')
            moved = 0
            # (another way each round, so that other parts of the world are loaded)
            side = 'ad'[number % 2]
            for what in ('shift+w', f'shift+w+{side}', 'shift+w', 'w', f'shift+w+{side}', 'shift+w', 'shift+w'):
                before = tour.look()
                tour.keys(what, 6 + number % 5)
                moved += changed(before, tour.look()) >= 10
                tour.keys('space')
            for _ in range(4):
                tour.click((WIDE // 2, HIGH // 2), 0.6)
            tour.look(f'round-{number:02}-after')
            for key in 'mi':
                tour.keys(key, wait=3)
                tour.look()
                tour.keys('esc', wait=2)
            for _ in range(4):  # (a talk, a page or a menu he ran into)
                if in_world(tour.look()):
                    break
                tour.keys('esc', wait=3)
            now = tour.process
            print(number, f'{(time.time() - tour.since) / 60:.1f}', now.memory_info().private >> 20, now.num_handles(), now.num_threads(),
                  moved, sep='\t', file=table, flush=True)
            if not moved:
                raise Ended(f'round {number}: nothing moved')
    tour.say(f'{number} more rounds, each with the save loaded again')


def without_controllers() -> Path:
    """The files that keep a controller somebody plays another game with from this one."""
    files, source = DATA / 'no-controller', Path(__file__).with_name('no_controller.rs')
    plugin = files / 'bin64/StromaNoController.asi'
    if not plugin.exists() or plugin.stat().st_mtime < source.stat().st_mtime:
        plugin.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory() as made:
            subprocess.run(['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-O', source, '-o', Path(made) / plugin.name], check=True)
            shutil.copyfile(Path(made) / plugin.name, plugin)
    return files


def profile_of(since: float) -> Path | None:
    """The test's profile, once `game.py` has said it (what an earlier run said is still there at first)."""
    log = RUNS / 'game.log'
    if not log.is_file() or log.stat().st_mtime < since:
        return None
    lines = log.read_text(encoding='utf-8', errors='replace').splitlines()
    said = next((line[9:] for line in lines if line.startswith('profile: ')), '')
    return Path(said) if 'Crimson Desert' in said and any(line.startswith('launch') for line in lines) else None


def main() -> int:
    parser = argparse.ArgumentParser(add_help=False)
    parser.add_argument('--minutes', type=float, default=0)
    asked, others = parser.parse_known_args()
    shutil.rmtree(TO, ignore_errors=True)
    TO.mkdir(parents=True)
    command = [sys.executable, Path(__file__).with_name('game.py'), 'Crimson Desert', EXE, str(1500 + round(asked.minutes * 60)), '--own-saves', '--own-settings',
               '--saves', SAVES, '--anyway', '--files', without_controllers(), *others]
    how, since = 'the game did not start', time.time()
    with (TO / 'game.txt').open('w', encoding='utf-8') as out:
        run = subprocess.Popen(command, cwd=ROOT, stdout=out, stderr=subprocess.STDOUT)
        try:
            while run.poll() is None and not (profile := profile_of(since)):
                time.sleep(1)
            if run.poll() is None:
                join_hidden_desktop()
                window, until = None, time.time() + 180
                while run.poll() is None and time.time() < until and not window:
                    time.sleep(1)
                    process = next(iter(running(EXE)), None)
                    # (the picture it starts with has a window of its own)
                    window = next((w for w in windows(process.pid, untitled=True) if size_of(w) in SIZES), None) if process else None
                if window:
                    tour, how = Tour(process, window), 'whole'
                    try:
                        own = play(tour, profile / 'Saves')
                        if asked.minutes:
                            go_on(tour, own, asked.minutes)
                    except Ended as why:
                        how = f'broken off: {why}'
                    tour.say(f'{how}, most {tour.most} MB')
        finally:
            with (RUNS / 'steer.txt').open('a', encoding='utf-8') as steer:
                steer.write('end\n')
            run.wait()
    ended = (TO / 'game.txt').read_text(encoding='utf-8', errors='replace').splitlines()
    print('\n'.join(line[:300] for line in ended if line.startswith(('launch', 'Stroma says', 'ran until', 'ENDED', 'profiles and'))))
    print(f"the tour: {how}; what was left behind: {'as before' if not run.returncode else 'NOT GOOD, see game.txt'}")
    return 0 if how == 'whole' and not run.returncode else 1


if __name__ == '__main__':
    sys.exit(main())
