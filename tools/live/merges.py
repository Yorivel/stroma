"""Compares Stroma's merges of The Witcher 3's scripts with KDiff3's, which Script Merger uses: for each pair of mods, whether KDiff3
would have asked, whether Stroma tells of a clash, and what of a mod is in neither the result nor what Stroma tells.

    python tools/live/merges.py <the folder real_pairs wrote> [kdiff3.exe] [old=<earlier versions' scripts>]

The pairs come from `cargo test --release -p stroma-witcher3 real_pairs -- --ignored` (its comment says what it needs). With KDiff3 (it is
in Script Merger's download, under Tools) each pair is merged as Script Merger does, on a desktop nobody sees; a window that stays
open is a question to the user. What was merged once is kept beside the pair, so a run that was cut short goes on, and later ones only
compare. With `old`, lines of an earlier version of the game in a mod's copy aren't taken for the mod's own.

What it lists as silent is to be looked at, not counted as faults: a line put together from two mods', or one whose name an update
changed, is in it too.
"""
import collections
import ctypes
import re
import subprocess
import sys
import time
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from ctypes import wintypes as wt
from pathlib import Path

from live import on_hidden_desktop, started

SECONDS = 25  # for one pair: the longest that came to an end by itself took under 10
SETTINGS = ['WhiteSpace3FileMergeDefault=2', 'CreateBakFiles=0', 'LineEndStyle=1', 'ShowInfoDialogs=0',
            'EncodingForA=UTF-8', 'EncodingForB=UTF-8', 'EncodingForC=UTF-8', 'AutoSelectOutEncoding=0',
            'EncodingForOutput=UTF-8']
WORD = re.compile(r'\w+|[^\w\s]')
HEAD = re.compile(r'\b(?:function|event) (\w+) \(')
# (a plain `var` is mostly one of a function's own, which many have)
OF_A_CLASS = r'(?:(?:private|public|protected|saved|final|latent|timer|import|editable) )'
DECLARES = re.compile(rf'^(?:{OF_A_CLASS}*(?:function|event)|{OF_A_CLASS}+var) ')


def has_window(pid: int) -> bool:
    found = []

    @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def each(window, _):
        its = wt.DWORD()
        ctypes.windll.user32.GetWindowThreadProcessId(window, ctypes.byref(its))
        if its.value == pid and ctypes.windll.user32.IsWindowVisible(window):
            found.append(window)
        return True

    ctypes.windll.user32.EnumWindows(each, 0)
    return bool(found)


def by_kdiff(exe: Path, pair: Path) -> None:
    """Merges the pair as Script Merger does, unless it was. Writes how it ended: merged, window (it asks), late or failed."""
    told, out = pair / 'kdiff.txt', pair / 'kdiff.ws'
    if told.exists():
        return
    out.unlink(missing_ok=True)
    command = [exe, *(pair / name for name in ('game.ws', '1.ws', '2.ws')), '-o', out, '--config', pair / 'kdiff.rc', '--auto']
    for setting in SETTINGS:
        command += ['--cs', setting]
    process, since, seen, how = subprocess.Popen(command), time.time(), 0, None
    started(process.pid)
    while process.poll() is None and how is None:
        time.sleep(0.05)
        seen = seen + 1 if has_window(process.pid) else 0
        if seen >= 6:  # (one that needs nobody can show for a moment)
            how = 'window'
        elif time.time() - since > SECONDS:
            how = 'late'
    if how:
        process.kill()
        process.wait()
    told.write_text(how or ('merged' if process.returncode == 0 and out.exists() else f'failed {process.returncode}'))


def lines(path: Path) -> list[str]:
    """The script's lines without comments, and with one space between their words."""
    raw = path.read_bytes()
    text = raw.decode('utf-16' if raw[:2] in (b'\xff\xfe', b'\xfe\xff') else 'utf-8-sig', errors='replace')
    text = re.sub(r'/\*.*?\*/', lambda comment: '\n' * comment[0].count('\n'), text, flags=re.S)
    return [' '.join(WORD.findall(re.sub(r'//.*', '', line))) for line in text.splitlines()]


def telling(path: Path) -> set[str]:
    return {line for line in lines(path) if len(line) > 5}


def functions_of(script: list[str]) -> dict[str, set[str]]:
    """The functions each line is in."""
    within, now = collections.defaultdict(set), ''
    for line in script:
        head = HEAD.search(line)
        now = head[1] if head else now
        within[line].add(now)
    return within


def by_word(some) -> dict[str, set[str]]:
    index = collections.defaultdict(set)
    for line in some:
        for word in set(line.split()):
            index[word].add(line)
    return index


OLD: set[str] = set()


def know(old: set[str]) -> None:
    OLD.update(old)


def look(pair: Path):
    """The pair's name, its script and mods, how KDiff3 and Stroma did, the mods' lines that are silently gone, and what is
    declared more often than anybody has it."""
    scripts = {name: lines(pair / f'{name}.ws') for name in ('game', '1', '2', 'ours')}
    count = {name: collections.Counter(line for line in script if len(line) > 5) for name, script in scripts.items()}
    facts = (pair / 'facts.txt').read_text(encoding='utf-8')
    script, one, other, *rest = facts.split('\n')
    clashes = [line for line in rest if not line.startswith('old ')]
    told = ' '.join(WORD.findall(re.sub(r'\\([nrt"\'])', lambda sign: sign[1] if sign[1] in '"\'' else ' ', facts)))
    named = set(re.findall(r'Some\("(\w+)"\)', facts)) | set(re.findall(r'\w+', ' '.join(x for x in rest if x not in clashes)))
    ours, silent = by_word(count['ours']), []
    for mod in '12':
        within = functions_of(scripts[mod])
        for line in count[mod] - count['game']:
            if count['ours'][line] or line in told or line in OLD or within[line] & named:
                continue
            # (put together with another's: its words are in one line that is mostly like it)
            its = set(line.split())
            alike = collections.Counter(found for word in its for found in ours.get(word, ()))
            if not any(n >= 0.9 * len(its) for _, n in alike.most_common(1)):
                silent.append(f'{(one, other)[int(mod) - 1]}: {line}')
    most = lambda line: max(count['1'][line] + count['2'][line] - count['game'][line], count['game'][line])
    twice = [line for line in count['ours'] if DECLARES.match(line) and count['ours'][line] > max(1, most(line))]
    how = (pair / 'kdiff.txt').read_text() if (pair / 'kdiff.txt').exists() else 'not merged'
    return pair.name, f'{Path(script).name}: {one} + {other}', how, len(clashes), silent, twice


def main() -> int:
    pairs = Path(sys.argv[1]).resolve()
    exe = next((Path(arg) for arg in sys.argv[2:] if arg.endswith('.exe')), None)
    old = next((Path(arg[4:]) for arg in sys.argv[2:] if arg.startswith('old=')), None)
    folders = sorted(folder for folder in pairs.iterdir() if (folder / 'facts.txt').exists())
    if exe and any(not (folder / 'kdiff.txt').exists() for folder in folders):
        on_hidden_desktop(3600)
        with ThreadPoolExecutor(12) as pool:
            list(pool.map(lambda pair: by_kdiff(exe, pair), folders))
    with ProcessPoolExecutor(8) as pool:
        known = set().union(*pool.map(telling, old.rglob('*.ws'), chunksize=50)) if old else set()
    with ProcessPoolExecutor(8, initializer=know, initargs=(known,)) as pool:
        all_of_them = list(pool.map(look, folders, chunksize=5))
    ways = collections.Counter((how, 'a clash' if clashes else 'no clash') for _, _, how, clashes, *_ in all_of_them)
    print(f'{len(all_of_them)} pairs')
    for (how, clash), n in ways.most_common():
        print(f'  {n:5} KDiff3: {how}, Stroma: {clash}')
    for what, at in (('silently gone', 4), ('declared too often', 5)):
        some = [one for one in all_of_them if one[at]]
        print(f'{what}: {len(some)} pairs')
        for one in some[:40]:
            print(f'  {one[0]} {one[1]} ({len(one[at])}): ' + ' | '.join(line[:110] for line in one[at][:3]))
    return 0


if __name__ == '__main__':
    sys.exit(main())
