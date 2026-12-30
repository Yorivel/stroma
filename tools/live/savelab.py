"""What a mod leaves in a game's saves (#128): the same save loaded and saved again with other mods, on test data and a hidden
desktop. Each step starts from a copy of that one save, so the steps don't depend on each other.

    python tools/live/savelab.py "The Witcher 3" --step noise1: --step noise2: --step "with:+Some Mod" --from <folder of saves>
        --step <name>:+<mod>,-<mod>        a step: its name, the mods to turn on and off for it ("noise1:": none)
        --step <name>:+<mod>,^<mod>        Skyrim: its plugin before ours, not behind it, so that both get other numbers in the game
        --start <step>                     the steps after it start from what that one saved, not from the first save
        --give <step>                      Skyrim, Cyberpunk 2077: three of the item of the made-up mod "Stroma Lab Things"
                                           (Cyberpunk 2077 has its later versions too: "Stroma Lab Things Added", "... Renamed")
        --go <step>                        Skyrim: the player is in that mod's room when this step saves
        --item <name> --give <step>        The Witcher 3: whether the player has this item in each step, and the step that hands one out
        --seconds 200                      how long a step waits for the game to save

The game loads and saves by itself through a small mod of ours (`savelab/<game>`), as it takes no keys on a hidden desktop. What
each step saved lies in `testing/runs/savelab/<game>/<step>`. Ends with 1 when a step has none.
"""
import argparse
import json
import re
import shutil
import sys
import time
from pathlib import Path

import rough
import savelab_cyberpunk as cyberpunk
import savelab_skyrim as skyrim
from live import HIDDEN, RUNS, ROOT, Live, beside_the_game, mute, on_hidden_desktop, picture, put_back_beside, running, windows

PROFILE = 'Save Lab'
HELPER = 'Stroma Save Lab'
#: Our mod that makes the game load and save by itself, the ending of the game's saves, and mods that are on in every step.
GAMES = {
    'The Witcher 3': ('witcher3', '*.sav', ['Skip Movies']),
    # (Start On Save loads the last save; now and then the game crashes in its own menu over that, so a step is tried again)
    'Skyrim Special Edition': ('skyrim', '*.ess', ['SKSE64', 'Address Library', 'Start On Save']),
    cyberpunk.NAME: ('cyberpunk', '*/sav.dat', cyberpunk.FRAMEWORKS),
}
TRIES = 3
HERE = Path(__file__).parent / 'savelab'
#: What lies beside the saves and isn't one: Cyberpunk 2077 takes the player for a new one without it, and asks for its user
#: agreement again. It holds the player's sign-in: only ever in the test's profile, never shown or kept.
REMEMBERS = ('user.gls',)
#: Where a game's settings say whether it sends saves to an account of the player's: the files, and the line that must be off.
#: (Skyrim has none of its own, and Steam's looks at the folder the profile's saves stand in for, which stays as it is.)
CLOUD = {
    'The Witcher 3': ('*user.settings', rb'(?m)^(CrossProgression=)\w+'),
    cyberpunk.NAME: ('UserSettings.json', rb'("EnableCloudSaves",\s*"type": "bool",\s*"value": )\w+'),
}


def whole(save: Path) -> dict[str, bytes]:
    """A save's content: a file's, or in Cyberpunk 2077 its folder's files."""
    files = [file for file in save.rglob('*') if file.is_file()] if save.is_dir() else [save]
    return {str(file.relative_to(save)): file.read_bytes() for file in files}


def without_cloud(settings: Path, game: str) -> None:
    """Turns the game's own cloud saves off in the profile's copy of its settings: no save of a step may leave this PC."""
    if game not in CLOUD:
        return
    files, switch = CLOUD[game]
    changed = 0
    for path in settings.rglob(files):
        text, count = re.subn(switch, rb'\1false', path.read_bytes())
        path.write_bytes(text)
        changed += count
    if not changed:
        raise SystemExit(f"{game}'s settings have no switch for them: its cloud saves can't be turned off")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('game', choices=list(GAMES))
    parser.add_argument('--step', action='append', default=[])
    parser.add_argument('--start', action='append', default=[])
    parser.add_argument('--from', dest='first', type=Path, required=True)
    parser.add_argument('--item', default='none')
    parser.add_argument('--give', action='append', default=[])
    parser.add_argument('--go', action='append', default=[])
    parser.add_argument('--seconds', type=int, default=200)
    parser.add_argument('--library', type=Path, help='Cyberpunk 2077, the first time: its folder in a library, for the frameworks; only read')
    parser.add_argument('--install', type=Path, help='Cyberpunk 2077, the first time: where the game is')
    parser.add_argument('--stroma', type=lambda path: Path(path).resolve(), default=ROOT / 'src-tauri/target/release/Stroma.exe')
    args = parser.parse_args()
    on_hidden_desktop(len(args.step) * (args.seconds + 60) + 300)
    helper, pattern, always = GAMES[args.game]
    if helper == 'cyberpunk':
        data, library, exe = cyberpunk.WHERE / 'user', cyberpunk.WHERE / 'lib', cyberpunk.EXE
        if not cyberpunk.WHERE.exists():
            cyberpunk.make_test_library(args.library, args.install)
    else:
        (data, library), exe = rough.SETUPS[args.game], rough.EXES[args.game]
    setup, out = library / args.game, RUNS / 'savelab' / args.game
    out.mkdir(parents=True, exist_ok=True)
    shutil.rmtree(setup / 'Mods' / HELPER, ignore_errors=True)
    stroma = Live(args.stroma, data, **{HIDDEN: '1'})
    stroma.page._socket().settimeout(300)
    game = next(game for game in stroma.ask('games') if game['name'] == args.game)
    beside, install = beside_the_game(Path(game['install'])), Path(game['install'])
    first, missing = args.first, []
    # (the scripts' log lies in the user's own folder: what is there is kept aside, and back afterwards)
    logs, logs_kept = skyrim.LOG.parents[1], out / 'logs before'
    if helper == 'skyrim' and logs.exists() and not logs_kept.exists():
        half = out / 'logs before (half)'  # (one cut short isn't taken for the whole)
        shutil.rmtree(half, ignore_errors=True)
        shutil.copytree(logs, half)
        half.rename(logs_kept)
    (setup / 'Mods' / HELPER).mkdir()

    def ask(command: str, **more):
        return stroma.ask(command, game=game['id'], profile=PROFILE, **more)

    def make_helper(name: str) -> None:
        """Our mod for the step `name`: its script says which step it is in."""
        if helper == 'skyrim':
            script = skyrim.SCRIPT.read_text(encoding='utf-8').replace('return 0', f'return {3 * (name in args.give)}')
            script = script.replace('return false', f'return {name in args.go}')
            skyrim.make(install, setup / 'Mods' / HELPER, script)
            return
        if helper == 'cyberpunk':
            cyberpunk.make(setup / 'Mods' / HELPER, 3 * (name in args.give))
            return
        shutil.copytree(HERE / helper, setup / 'Mods' / HELPER, dirs_exist_ok=True)
        for script in (setup / 'Mods' / HELPER).rglob('*.ws'):
            text = script.read_text(encoding='utf-8').replace('"step"', f'"{name}"').replace("'none'", f"'{args.item}'")
            script.write_text(text.replace('return 0;', f'return {int(name in args.give)};'), encoding='utf-8')

    def played(name: str, saves: Path) -> tuple[list[Path], dict]:
        """Starts the game and waits for a save of its own: that, and what Stroma said to the start."""
        before = {save: save.stat().st_mtime for save in saves.glob(pattern)}
        since = time.time()
        answer = ask('launch_game', said={'updated': True, 'anyway': True, 'unfit': True})
        new, shots, ran = [], 0, False
        while time.time() < since + args.seconds and not new and answer['kind'] == 'started':
            time.sleep(1)
            processes = running(exe)
            if ran and not processes:
                print(f'     {name}: the game ended by itself after {time.time() - since:.0f} s', flush=True)
                break
            ran = ran or bool(processes)
            for process in processes:
                mute(process.pid)
                if shots < 3 and time.time() > since + args.seconds - 15 + 5 * shots:
                    shots += 1
                    for window in windows(process.pid, untitled=True):
                        picture(window, out / f'{name}-{shots}.png')
            new = [save for save in saves.glob(pattern) if before.get(save) != save.stat().st_mtime]
        time.sleep(4 if new else 0)  # (its picture and list come after it)
        for process in running(exe):
            process.kill()
        rough.until(lambda: not stroma.ask('running_games'), 60)
        return new, answer

    def put_back() -> bool:
        """What Stroma copied before the starts: said, and the newest one copied to the profile's saves, where it is as it was."""
        copies = ask('saves_view')['copies']
        made = ask('saves_made')
        for copy in copies:
            print('     copy:', copy['name'], copy['size'], made.get(copy['path']), flush=True)
        if not copies:
            return True
        copy = Path(copies[0]['path'])
        ask('save_action', files=[{'kind': 'saves', 'path': str(copy)}], action='copy-to', to=PROFILE)
        same = whole(saves / copy.name) == whole(copy)
        print('     put back:', 'the same' if same else 'ANOTHER', flush=True)
        return same

    try:
        stroma.ask('create_profile', game=game['id'], profile=game['profile'], name=PROFILE, copyOf=None)
        for kind in ('saves', 'settings'):
            ask('set_own_folders', name=PROFILE, kind=kind, on=True, start='copy', off=None)
        saves = next(folder for folder in (setup / 'Profiles' / PROFILE / 'Saves').iterdir() if folder.is_dir())
        remembered = {name: (saves / name).read_bytes() for name in REMEMBERS if (saves / name).is_file()}
        make_helper('')
        if helper == 'skyrim':
            skyrim.make_things(install, setup / 'Mods' / skyrim.THINGS)
        if helper == 'cyberpunk':
            cyberpunk.make_things(setup / 'Mods' / cyberpunk.THINGS)
        mods = [mod.name for mod in (setup / 'Mods').iterdir()]
        for step in args.step:
            name, _, wanted = step.partition(':')
            wanted = [mod.strip() for mod in wanted.split(',') if mod.strip()]
            on = [HELPER, *always] + [mod[1:] for mod in wanted if mod[0] == '+']
            ask('set_mod_enabled', names=mods, enabled=False)
            ask('set_mod_enabled', names=on, enabled=True)
            make_helper(name)
            if helper == 'skyrim':
                for plugin in (mod[1:] for mod in wanted if mod[0] in '+^'):
                    if plugin == skyrim.THINGS:
                        ask('move_plugins', names=[f'{skyrim.KEEPER}.esp'], above=f'{skyrim.SCRIPT.stem}.esp' if f'^{plugin}' in wanted else None)
                ours = [entry['name'] for entry in ask('plugin_files')['plugins'] if entry['name'].startswith('Stroma')]
                print('     plugins:', ours, flush=True)
            since = time.time()
            for _ in range(TRIES):
                shutil.rmtree(saves)
                shutil.copytree(first, saves)
                for file, content in remembered.items():
                    (saves / file).write_bytes(content)
                if helper == 'skyrim':
                    skyrim.with_log(setup / 'Profiles' / PROFILE / 'Settings')
                    skyrim.LOG.unlink(missing_ok=True)
                for report in cyberpunk.reports(setup):
                    report.unlink()
                without_cloud(setup / 'Profiles' / PROFILE / 'Settings', args.game)
                new, answer = played(name, saves)
                if helper == 'cyberpunk' and cyberpunk.AGREEMENT in cyberpunk.said(setup):
                    raise SystemExit('the game shows its user agreement: the player has to accept it first')
                if new or answer['kind'] != 'started':
                    break
            if new:
                shutil.rmtree(out / name, ignore_errors=True)
                shutil.copytree(saves, out / name, ignore=shutil.ignore_patterns(*REMEMBERS))
            else:
                missing.append(name)
            print(name, on[1 + len(always):], f'{time.time() - since:.0f} s:', [save.name for save in new] or f'no save ({json.dumps(answer)[:200]})', flush=True)
            if helper == 'skyrim':
                print('     the game says:', skyrim.said()[:2], flush=True)
            if helper == 'cyberpunk':
                print('     the game says:', cyberpunk.said(setup), flush=True)
            if name in args.start and new:
                first = out / name
        if not put_back():
            missing.append('the copy put back')
    finally:
        for process in running(exe):
            process.kill()
        time.sleep(3)
        print('Stroma:', stroma.close())
        shutil.rmtree(setup / 'Profiles' / PROFILE, ignore_errors=True)
        for mod in (HELPER, skyrim.THINGS, *cyberpunk.UPDATES):
            shutil.rmtree(setup / 'Mods' / mod, ignore_errors=True)
        if helper == 'skyrim':
            shutil.rmtree(logs, ignore_errors=True)
            if logs_kept.exists():
                shutil.copytree(logs_kept, logs, dirs_exist_ok=True)
                shutil.rmtree(logs_kept)
        shutil.rmtree(setup / 'Save Copies', ignore_errors=True)
        if changed := put_back_beside(beside, install):
            print("beside the game's program, put back:", changed)
    print('GOOD' if not missing else f'NOT GOOD, no save in: {missing}')
    return 1 if missing else 0


if __name__ == '__main__':
    sys.exit(main())
