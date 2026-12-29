"""Plays Crimson Desert by itself on a desktop nobody sees, with the mods of a profile (#126).

    python tools/live/tour_crimson.py [what `game.py` takes: --stroma <exe>, --copy-of <profile>, --empty, --on <mod>, --files <folder>]

`game.py` starts the game in a test profile with its own copy of the saves and settings, and puts everything back. This script plays
beside it, by keys and clicks as messages: loads the last save, walks, runs, jumps, fights, opens the map and the bag, saves into an
empty slot, loads that save and walks again. It goes by what the game shows (the ring of the small map, the line under the menu's tab),
not by time. Never touched: Cross-Save, which goes online, and Delete.

Pictures go to `testing/runs/tour-crimson`. Ends with 1 when it wasn't whole, or when `game.py` found something else changed.
"""
import shutil
import subprocess
import sys
import time
from pathlib import Path

import psutil
from PIL import Image, ImageChops, ImageStat

from live import ROOT, RUNS, click, hold, join_hidden_desktop, picture, running, size_of, windows

EXE, TO = 'CrimsonDesert.exe', RUNS / 'tour-crimson'
SAVES = Path.home() / 'AppData/Local/Pearl Abyss/CD/save'
#: The places below are for a window of this size, which the game has on the hidden desktop.
SIZE = (1152, 864)
RING, LINE, FREE = (5, 735, 120, 850), (60, 130, 500, 152), (0, 60, 1152, 700)
OTHERS, SAVE, LOAD = (435, 135), (400, 332), (655, 332)
#: The player's first own slot in the list (`slot100`), and how far apart they are.
SLOT, APART = (252, 520), 61
KEYS = {'esc': 0x1B, 'space': 0x20, 'shift': 0x10}
#: How long a load may take, in seconds.
LOADS = 240


class Ended(RuntimeError):
    """The tour can't go on."""


class Tour:
    """The running game, played by its window."""

    def __init__(self, process: psutil.Process, window: int):
        self.process, self.window, self.since, self.most = process, window, time.time(), 0

    def say(self, what: str) -> None:
        print(f'{time.time() - self.since:6.1f} s  {what}', flush=True)

    def look(self, name: str = 'now') -> Image.Image:
        if not self.process.is_running():
            raise Ended('the game ended by itself')
        self.most = max(self.most, self.process.memory_info().private >> 20)
        picture(self.window, TO / f'{name}.png')
        seen = Image.open(TO / f'{name}.png').convert('RGB')
        if seen.size != SIZE:
            raise Ended(f'the window is {seen.size}, not {SIZE}')
        return seen

    def keys(self, what: str, seconds: float = 0.12, wait: float = 1) -> None:
        hold(self.window, [KEYS.get(key) or ord(key.upper()) for key in what.split('+')], seconds)
        time.sleep(wait)

    def click(self, place: tuple[int, int], wait: float = 2) -> None:
        click(self.window, *place)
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


def in_world(seen: Image.Image) -> bool:
    """Whether the small map's coloured ring is there."""
    return sum(max(p) - min(p) > 90 for p in seen.crop(RING).get_flattened_data()) > 120


def in_menu(seen: Image.Image) -> bool:
    """Whether a tab of the menu has its golden line."""
    return sum(r > 190 and 120 < g < 215 and b < 130 and r - b > 80 for r, g, b in seen.crop(LINE).get_flattened_data()) > 40


def at_title(seen: Image.Image) -> bool:
    """The title is black but for its name and the line of keys at the bottom right."""
    light = seen.convert('L').point(lambda value: 255 if value > 90 else 0)
    share = ImageStat.Stat(light).mean[0] / 255
    return share < 0.05 and ImageStat.Stat(light.crop((850, 795, 1100, 820))).mean[0] > 8


def changed(one: Image.Image, other: Image.Image) -> float:
    """How far two pictures differ, 0 to 255, blurred: water and leaves that move count little (3 or so), a walk 14 and more."""
    small = [seen.convert('L').crop(FREE).resize((72, 40), Image.Resampling.BOX) for seen in (one, other)]
    return ImageStat.Stat(ImageChops.difference(*small)).mean[0]


def play(tour: Tour, saves: Path) -> None:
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
        tour.click((SIZE[0] // 2, SIZE[1] // 2), 0.5)
        tour.look(name)
    time.sleep(2)
    for key, name in (('m', '8-map'), ('i', '9-bag')):
        tour.keys(key, wait=3)
        if not in_menu(tour.look(name)):
            raise Ended(f'{name}: not opened')
        tour.keys('esc', wait=2)
        tour.until('the world', in_world, 20)
    tour.say('fought, map and bag opened')

    mine = next(folder for folder in saves.iterdir() if folder.is_dir())
    if all((mine / f'slot{100 + number}').exists() for number in range(3)):
        raise Ended('no empty slot in sight')
    before = {file: file.stat().st_mtime for file in mine.rglob('*.save')}
    tour.keys('esc', wait=2)
    tour.click(OTHERS)
    tour.click(SAVE, 3)
    tour.click(place_of(next(number for number in range(3) if not (mine / f'slot{100 + number}').exists())))
    tour.keys('space', wait=2)
    tour.look('10-saving')
    tour.keys('space', 1.5, 5)
    tour.look('11-saved')
    new = {file.parent.name for file in mine.rglob('*.save') if before.get(file) != file.stat().st_mtime}
    tour.say(f'saved: {sorted(new)}')
    own = [int(name[4:]) - 100 for name in new if name in ('slot100', 'slot101', 'slot102')]
    if not own:
        raise Ended('nothing was saved in a slot of its own')
    tour.keys('esc', wait=2)
    if not in_menu(tour.look()):  # (one step back is the page before, or the world)
        tour.keys('esc', wait=2)
    tour.click(OTHERS)
    tour.click(LOAD, 3)
    tour.click(place_of(own[0]))
    tour.keys('space', wait=2)
    tour.look('12-loading')
    tour.keys('space', 1.5, 5)
    tour.until('the loading screen', lambda seen: not in_world(seen) and not in_menu(seen), 20)
    tour.into_the_world('13-loaded-again')
    tour.moves('14-walked', 'w', 4)


def place_of(slot: int) -> tuple[int, int]:
    return SLOT[0], SLOT[1] + slot * APART


def profile_of(since: float) -> Path | None:
    """The test's profile, once `game.py` has said it (what an earlier run said is still there at first)."""
    log = RUNS / 'game.log'
    if not log.is_file() or log.stat().st_mtime < since:
        return None
    lines = log.read_text(encoding='utf-8', errors='replace').splitlines()
    said = next((line[9:] for line in lines if line.startswith('profile: ')), '')
    return Path(said) if 'Crimson Desert' in said and any(line.startswith('launch') for line in lines) else None


def main() -> int:
    shutil.rmtree(TO, ignore_errors=True)
    TO.mkdir(parents=True)
    command = [sys.executable, Path(__file__).with_name('game.py'), 'Crimson Desert', EXE, '1500', '--own-saves', '--own-settings',
               '--saves', SAVES, '--anyway', *sys.argv[1:]]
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
                    window = next((w for w in windows(process.pid, untitled=True) if size_of(w) == SIZE), None) if process else None
                if window:
                    tour, how = Tour(process, window), 'whole'
                    try:
                        play(tour, profile / 'Saves')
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
