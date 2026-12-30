"""Plays The Witcher 3 by itself on a desktop nobody sees, on the test library's mods (#126).

    python tools/live/tour_witcher.py <folder of saves> [mod,mod,... or all,-mod,...] [Stroma.exe] [stream] [minutes=<how long>]

A helper (`savelab/witcher3_tour`) loads the last save, walks, runs, calls the horse, meets a wolf, changes time and weather, saves
and goes elsewhere. Scripts can't write files: what it says goes through the game's settings, which are the test profile's own. The
game's cloud saves are off there, and the game's folder may not change. Pictures go to `testing/runs/tour-witcher`. With `minutes=` it
goes on for so long, loading its own save again each time. With `stream` it only flies fast over Novigrad and Velen and back, and
counts every pause between two pictures. Ends with 1 when it wasn't whole.
"""
import os
import re
import shutil
import sys
import time
from pathlib import Path

import rough
from live import (HIDDEN, ROOT, RUNS, Live, beside_the_game, compared, fingerprint, keeping_beside, mute, on_hidden_desktop, picture,
                  running, texts, windows)
from savelab import without_cloud

NAME, PROFILE, HELPER, TO = rough.WITCHER, 'Stroma Tour', 'Stroma Tour Helper', RUNS / 'tour-witcher'
#: The scripts are compiled at the start; then as long as nothing new is said the game is stuck.
LONGEST, SILENT, STARTS = 600, 90, 300
#: What the player's own add-ons beside the game's program write at every start.
OF_ITS_ADDONS = re.compile(r'\\(ReShade\.log|\w+(\.prev)?\.log|rt_optimizer_state\.txt)$')


def without_a_controller(settings: Path) -> None:
    """A controller somebody plays another game with reaches this one too, hidden or not: its keys go from the test's copy."""
    for file in settings.rglob('input.settings'):
        lines = file.read_bytes().splitlines(keepends=True)
        file.write_bytes(b''.join(line for line in lines if not line.startswith((b'IK_Pad_', b'IK_PS4_'))))


def told(folders: list[Path]) -> list[str]:
    """What the helper has said so far."""
    for folder in folders:
        for file in folder.rglob('*.settings'):
            try:
                found = re.search(r'(?m)^Said="?([^\n]*?)"?\n', file.read_text(encoding='utf-8', errors='replace'))
            except OSError:  # (the game is writing it)
                continue
            if found and '|' in found[1]:
                return found[1].split('|')
    return []


def main() -> int:
    first = Path(sys.argv[1]).resolve()
    mods = next((a.split(',') for a in sys.argv[2:] if not a.endswith('.exe') and a != 'stream' and not a.startswith('minutes=')), [])
    streams = 'stream' in sys.argv[2:]
    minutes = next((float(a[8:]) for a in sys.argv[2:] if a.startswith('minutes=')), 0)
    longest, rounds = LONGEST + minutes * 60, 0
    exe = next((Path(a).resolve() for a in sys.argv[2:] if a.endswith('.exe')), ROOT / 'src-tauri/target/release/Stroma.exe')
    data, library = rough.SETUPS[NAME]
    install = rough.installs()[list(rough.SETUPS).index(NAME)]
    on_hidden_desktop(round(longest) + 300, **keeping_beside(install))
    setup, documents = library / NAME, Path.home() / 'Documents' / NAME
    helper, profile = setup / 'Mods' / HELPER, setup / 'Profiles' / PROFILE
    shutil.rmtree(TO, ignore_errors=True)
    TO.mkdir(parents=True)
    for left in (helper, profile):  # (from a run that was cut short)
        shutil.rmtree(left, ignore_errors=True)
    shutil.copytree(os.environ.get('STROMA_TOUR_HELPER') or Path(__file__).parent / 'savelab/witcher3_tour', helper)
    if streams or minutes:
        script = next(helper.rglob('stromaTour.ws'))
        text = script.read_text(encoding='utf-8')
        off = 'return false;' if streams else 'return 0 > 1;'
        assert text.count(off) == 1
        script.write_text(text.replace(off, 'return true;'), encoding='utf-8')
    before, own = fingerprint(install), fingerprint(documents)
    mine = {str(file) for file in beside_the_game(install)}
    log = data / 'Logs/stroma.log'
    read, off = log.stat().st_size if log.is_file() else 0, []
    stroma = Live(exe, data, **{HIDDEN: '1'})
    stroma.page._socket().settimeout(300)
    game = next(game for game in stroma.ask('games') if game['name'] == NAME)
    how, said, most, new, waited = 'not started', [], 0, [], 0

    def ask(command: str, **more):
        return stroma.ask(command, game=game['id'], profile=PROFILE, **more)

    try:
        stroma.ask('create_profile', game=game['id'], profile=game['profile'], name=PROFILE, copyOf=None)
        for kind in ('saves', 'settings'):
            ask('set_own_folders', name=PROFILE, kind=kind, on=True, start='copy', off=None)
        saves = next(folder for folder in (profile / 'Saves').iterdir() if folder.is_dir())
        shutil.rmtree(saves)
        shutil.copytree(first, saves)
        without_cloud(profile / 'Settings', NAME)
        without_a_controller(profile / 'Settings')
        every = [mod.name for mod in (setup / 'Mods').iterdir()]
        if 'all' in mods:
            mods = [name for name in every if f'-{name}' not in mods]
        ask('set_mod_enabled', names=every, enabled=False)
        ask('set_mod_enabled', names=[HELPER, *mods], enabled=True)
        old, since = {save.name for save in saves.iterdir()}, time.time()
        last = since
        answer = ask('launch_game', said={'updated': True, 'anyway': True, 'unfit': True})
        if answer['kind'] != 'started':
            raise RuntimeError(f'not started: {str(answer)[:600]}')
        while time.time() < since + longest:
            time.sleep(0.4)
            process = next(iter(running(rough.EXES[NAME])), None)
            if not process:
                if how != 'not started':
                    how = 'ended by itself'
                    break
                if time.time() > since + 90:
                    break
                continue
            how = 'too long'
            try:
                mute(process.pid)
                most = max(most, process.memory_info().private >> 20)
            except Exception:  # noqa: BLE001 (no sound yet, or just ended)
                pass
            lines = told([profile / 'Settings'])
            if lines and lines[:len(said)] != said:  # (the next round's text, which begins anew)
                said = lines[:1]
            for line in lines[len(said):]:
                last = time.time()
                print(f'{last - since:6.1f} s  {line}', flush=True)
                if line == 'round done':
                    rounds += 1
                    print(f'round {rounds}: {(last - since) / 60:.1f} min, {process.memory_info().private >> 20} MB, {process.num_handles()} handles, '
                          f'{process.num_threads()} threads', flush=True)
                if line.startswith('look ') and rounds < 2:
                    for window in windows(process.pid, untitled=True)[:1]:
                        picture(window, TO / f'{line[5:]}.png')
            said = lines or said
            errors = [] if said else [line for window in windows(process.pid, untitled=True) for line in texts(window).splitlines()
                                      if line.startswith('Error [')]
            if errors:
                how = "stopped at scripts that don't compile"
                print('\n'.join(errors[:20]), flush=True)
                break
            if not said and time.time() - since > 30 * (waited + 1):
                waited += 1
                for number, window in enumerate(windows(process.pid, untitled=True)):
                    picture(window, TO / f'waiting-{waited * 30}-{number}.png')
            given = setup / 'Generated/Launch mods.settings'  # (the game writes there which mods it switched off)
            try:
                refused = re.search(r'(?i)\[modStromaTour\]\s+(Priority=\d+\s+)?Enabled=(0|false)', given.read_text(encoding='utf-8', errors='replace'))
            except OSError:
                refused = None
            if refused and not said:
                how = 'the game switched the helper off, its script does not compile with these mods'
                break
            if said and (said[-1] == 'done' or said[-1] == 'round done' and last - since > minutes * 60):
                how = 'whole'
                break
            if time.time() - last > (SILENT if len(said) > 1 else STARTS):
                how = 'stuck'
                for number, window in enumerate(windows(process.pid, untitled=True)):
                    picture(window, TO / f'stuck-{number}.png')
                break
        new = [save.name for save in saves.glob('*.sav') if save.name not in old]
        print(f'{how} after {time.time() - since:.0f} s, most {most} MB, saved: {new}')
    finally:
        for process in running(rough.EXES[NAME]):
            process.kill()
        time.sleep(3)
        print('Stroma:', stroma.close())
        with log.open('rb') as file:
            file.seek(read)
            off = re.findall(r'the game switched mods off: (.*)', file.read().decode('utf-8', 'replace'))
        if (profile / 'Settings').is_dir():
            shutil.copytree(profile / 'Settings', TO / 'Settings')
        for left in (profile, helper):
            shutil.rmtree(left, ignore_errors=True)
    counts = documents / 'customUserData.json'  # (the game's own count of deaths, never in the profile)
    if str(counts) not in own and counts.is_file():
        counts.unlink()
        print('removed: the count of deaths the game began in the documents')
    # (the DLL and the note beside the game's program are put back after this, by `keeping_beside`)
    ours = {str(file) for file in beside_the_game(install)} | mine
    changes = compared(before, fingerprint(install))
    touched = {kind: [file for file in files if file not in ours and not OF_ITS_ADDONS.search(file)] for kind, files in changes.items()}
    touched = {kind: files[:5] for kind, files in touched.items() if files}
    print("the game's folder is as before" if not touched else f"the game's folder CHANGED: {touched}")
    others = {kind: files[:5] for kind, files in compared(own, fingerprint(documents)).items() if files}
    print("the player's own folder is as before" if not others else f"the player's own folder CHANGED: {others}")
    if off:  # (it plays on without those whose scripts don't fit)
        print('the game switched mods OFF:', off)
    fine = how == 'whole' and (new or streams) and not touched and not others and not off
    print('GOOD' if fine else 'NOT GOOD')
    return 0 if fine else 1


if __name__ == '__main__':
    sys.exit(main())
