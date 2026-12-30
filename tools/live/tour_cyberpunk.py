"""Plays Cyberpunk 2077 by itself on a desktop nobody sees, with a list that `listimport.py` brought in (#126, #63).

    python tools/live/tour_cyberpunk.py <the list's name in testing/data/lists> <profile> <folder of saves> [Stroma.exe] [stream]
        [minutes=<how long> [loads]] [only=<mod>,<mod>]

A helper (`savelab/cyberpunk/tour`) loads the save, moves at several speeds, meets somebody, travels through the city, changes
time and weather and saves. Then the frameworks' own logs say whether the list's mods came in: scripts compiled, plugins,
tweaks and archives loaded. A profile of its own, with copies of the saves and settings and the game's cloud saves off; the
game's folder may not change. With `minutes=` it goes on for so long, loading its own save again each time; `only=` leaves all
other mods of the list off, to see whether a crash is theirs. With `loads` it only loads the save for those minutes, some four
times a minute: for faults that come once in many loads. With `stream` it only flies fast over the whole city and back, and
every pause between two pictures counts (timed by the helper, summed up by `frames.py`). Pictures and logs go to
`testing/runs/tour-cyberpunk`. Ends with 1 when it wasn't whole.
"""
import ctypes
import re
import shutil
import sys
import threading
import time
import tomllib
from collections import deque
from pathlib import Path

import psutil

import frames
import savelab_cyberpunk as cyberpunk
from listimport import LISTS, listing
from live import HIDDEN, ROOT, RUNS, Live, beside_the_game, compared, ended_by, keeping_beside, mute, on_hidden_desktop, picture, running, windows
from savelab import REMEMBERS, without_cloud

PROFILE, HELPER, TO = 'Stroma Tour', 'Stroma Tour Helper', RUNS / 'tour-cyberpunk'
MOD = Path('bin/x64/plugins/cyber_engine_tweaks/mods/stroma_tour')
#: The start with many scripts takes long; then as long as nothing new is said the game is stuck.
LONGEST, SILENT, STARTS = 600, 90, 300
LEAST_LEFT = 12 * 1024  # MB


class MemoryStatus(ctypes.Structure):
    """What `GlobalMemoryStatusEx` fills in."""
    _fields_ = [('length', ctypes.c_uint32), ('load', ctypes.c_uint32)] + [
        (name, ctypes.c_uint64) for name in ('physical', 'physical_left', 'commit', 'commit_left', 'virtual', 'virtual_left', 'extended_left')
    ]


def left_to_give() -> int:
    """How many MB Windows can still give to programs, its page file included."""
    status = MemoryStatus(length=ctypes.sizeof(MemoryStatus))
    if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
        raise ctypes.WinError()
    return status.commit_left >> 20


def watch_memory(process, since: float) -> None:
    """Says when the game takes more than 2 GB within a second, and how much that became: one that ends by itself may have asked
    for too much. Ends the game before the PC runs out of memory: other programs would go down with it."""
    last, top, began = deque(maxlen=20), 0, 0.0
    while True:
        try:
            now = process.memory_info().private >> 20
        except psutil.Error:
            now = 0
        if now and (left := left_to_give()) < LEAST_LEFT:
            print(f'{time.time() - since:6.1f} s  MEMORY: ended by the test, the game has {now} MB and Windows only {left} MB left', flush=True)
            process.kill()
            return
        if top:
            top = max(top, now)
            if now < last[0] + 1024 or time.time() - since > began + 10:
                print(f'{began:6.1f} s  MEMORY from {last[0]} to {top} MB, over after {time.time() - since - began:.1f} s', flush=True)
                top = 0
                last.clear()
        elif last and now > last[0] + 2048:
            top, began = now, time.time() - since
            print(f'{began:6.1f} s  MEMORY jumps from {last[0]} MB', flush=True)
        if not now:
            return
        if not top:
            last.append(now)
        time.sleep(0.05)


def main() -> int:
    given, like, first = sys.argv[1], sys.argv[2], Path(sys.argv[3]).resolve()
    exe = next((Path(a).resolve() for a in sys.argv[4:] if a.endswith('.exe')), ROOT / 'src-tauri/target/release/Stroma.exe')
    streams = 'stream' in sys.argv[4:]
    loads = 'loads' in sys.argv[4:]
    minutes = next((float(a[8:]) for a in sys.argv[4:] if a.startswith('minutes=')), 0)
    only = next((a[5:].split(',') for a in sys.argv[4:] if a.startswith('only=')), [])
    longest, rounds = LONGEST + minutes * 60, 0
    where = LISTS / given
    setup = where / 'lib' / cyberpunk.NAME
    known = tomllib.loads((where / 'user/User/Games.toml').read_text(encoding='utf-8'))['games']
    install = Path(next(iter(known.values()))['install'])
    on_hidden_desktop(round(longest) + 300, **keeping_beside(install))
    output, helper = setup / 'Game Output', setup / 'Mods' / HELPER
    shutil.rmtree(TO, ignore_errors=True)
    TO.mkdir(parents=True)
    shutil.rmtree(output)  # (what earlier runs left there would win over the list's files)
    output.mkdir()
    (helper / MOD).mkdir(parents=True, exist_ok=True)
    script = (Path(__file__).parent / 'savelab/cyberpunk/tour/init.lua').read_text(encoding='utf-8')
    assert 'local streams = false' in script
    script = script.replace('local only_loads = false', f'local only_loads = {str(loads).lower()}')
    script = script.replace('local goes_on = false', f'local goes_on = {str(minutes > 0).lower()}')
    (helper / MOD / 'init.lua').write_text(script.replace('local streams = false', f'local streams = {str(streams).lower()}'), encoding='utf-8')
    keys = output / MOD.parents[1] / 'bindings.json'
    keys.parent.mkdir(parents=True)
    keys.write_text('{"cet": {"overlay_key": %d}}\n' % (0x79 << 48), encoding='utf-8')
    stroma = Live(exe, where / 'user', **{HIDDEN: '1'})
    stroma.page._socket().settimeout(300)
    game = next(game for game in stroma.ask('games') if game['name'] == cyberpunk.NAME)
    before, how, said, most = listing(install), 'not started', [], 0
    mine = {str(file.relative_to(install)).lower() for file in beside_the_game(install)}
    report = output / MOD / 'report.txt'

    def ask(command: str, **more):
        return stroma.ask(command, game=game['id'], profile=PROFILE, **more)

    try:
        stroma.ask('create_profile', game=game['id'], profile=like, name=PROFILE, copyOf=like)
        for kind in ('saves', 'settings'):
            ask('set_own_folders', name=PROFILE, kind=kind, on=True, start='copy', off=None)
        saves = next(folder for folder in (setup / 'Profiles' / PROFILE / 'Saves').iterdir() if folder.is_dir())
        remembered = {name: (saves / name).read_bytes() for name in REMEMBERS if (saves / name).is_file()}
        shutil.rmtree(saves)
        shutil.copytree(first, saves)
        for name, content in remembered.items():
            (saves / name).write_bytes(content)
        without_cloud(setup / 'Profiles' / PROFILE / 'Settings', cyberpunk.NAME)
        if only:  # (the save is the list's: what it misses then is part of the comparison)
            ask('set_mod_enabled', names=[mod.name for mod in (setup / 'Mods').iterdir() if mod.name not in only], enabled=False)
        ask('set_mod_enabled', names=[HELPER], enabled=True)
        old = {save.name for save in saves.iterdir()}
        since = last = time.time()
        answer = ask('launch_game', said={'updated': True, 'anyway': True, 'unfit': True})
        if answer['kind'] != 'started':
            raise RuntimeError(f'not started: {str(answer)[:600]}')
        ran = None  # (its exit code, once it runs)
        while time.time() < since + longest:
            time.sleep(0.4)
            process = next(iter(running(cyberpunk.EXE)), None)
            if not process:
                if ran:
                    how = f'ended by itself, {ran()}'
                    break
                if time.time() > since + 90:
                    break
                continue
            if not ran:
                threading.Thread(target=watch_memory, args=(process, since), daemon=True).start()
            ran, how = ran or ended_by(process.pid), 'too long'
            try:
                mute(process.pid)
                most = max(most, process.memory_info().private >> 20)
            except Exception:  # noqa: BLE001 (no sound yet, or just ended)
                pass
            lines = report.read_text(encoding='utf-8').splitlines() if report.is_file() else []
            for line in lines[len(said):]:
                last = time.time()
                print(f'{last - since:6.1f} s  {line}', flush=True)
                if line == 'round done':
                    rounds += 1
                    print(f'round {rounds}: {(last - since) / 60:.1f} min, {process.memory_info().private >> 20} MB, {process.num_handles()} handles, '
                          f'{process.num_threads()} threads', flush=True)
                if line.startswith('look ') and rounds < 2:
                    time.sleep(1.5)
                    for window in windows(process.pid, untitled=True)[:1]:
                        picture(window, TO / f'{line[5:]}.png')
            said = lines
            # (Cyber Engine Tweaks writes the helper's own faults there; it plays no further after one)
            fault = output / MOD / 'stroma_tour.log'
            if fault.is_file() and 'traceback' in (wrong := fault.read_text(encoding='utf-8', errors='replace')):
                how = f'the helper failed: {wrong.strip()[:300]}'
                break
            if said and (said[-1] == 'done' or said[-1] == 'round done' and last - since > minutes * 60 or cyberpunk.AGREEMENT in said):
                how = 'whole' if said[-1].endswith('done') else 'waits for the user agreement'
                break
            if time.time() - last > (SILENT if len(said) > 1 else STARTS):
                how = 'stuck'
                for number, window in enumerate(windows(process.pid, untitled=True)):
                    picture(window, TO / f'stuck-{number}.png')
                break
        new = [save.name for save in saves.iterdir() if save.name not in old]
        print(f'{how} after {time.time() - since:.0f} s, most {most} MB, saved: {new}')
    finally:
        for process in running(cyberpunk.EXE):
            process.kill()
        time.sleep(3)
        print('Stroma:', stroma.close())
        shutil.rmtree(setup / 'Profiles' / PROFILE, ignore_errors=True)
        shutil.rmtree(helper, ignore_errors=True)
    for way in ('there', 'back') if streams else ():
        pictures = output / MOD / f'pictures-{way}.txt'
        if pictures.is_file():
            shutil.copy(pictures, TO)
            came = [float(at) for at in pictures.read_text(encoding='utf-8').split()]
            print(f'{way}: {frames.between(came, came[0], came[-1])}')
    logs = [path for path in output.rglob('*.log') if path.is_file() and path.stat().st_size]
    for path in logs:
        text = path.read_text(encoding='utf-8', errors='replace')
        shutil.copy(path, TO / f'{path.parent.name} {path.name}')
        bad = [line.strip() for line in text.splitlines() if re.search('error|critical|fatal', line, re.I)]
        print(f'{path.relative_to(output)}: {len(text.splitlines())} lines, {len(bad)} with an error', bad[:3])
    # (the DLL and the note beside the game's program are put back after this, by `keeping_beside`)
    ours = {str(file.relative_to(install)).lower() for file in beside_the_game(install)} | mine
    touched = {kind: [file for file in files if file not in ours] for kind, files in compared(before, listing(install)).items()}
    touched = {kind: files[:5] for kind, files in touched.items() if files}
    print("the game's folder is as before" if not touched else f"the game's folder CHANGED: {touched}")
    failed = [line for line in said if line.startswith('FAILED')]
    fine = how == 'whole' and (new or streams or loads) and not touched and not failed
    print('GOOD' if fine else 'NOT GOOD')
    return 0 if fine else 1


if __name__ == '__main__':
    sys.exit(main())
