"""The Cyberpunk 2077 side of `savelab.py`: a test library with the frameworks its mods need, the helper (Lua, for Cyber Engine
Tweaks), and a made-up mod, `THINGS`, with what other mods have: an item (TweakXL) and a script that remembers a number
(redscript). The helper writes what is there of both to its `report.txt`, which lands in the library's `Game Output`.

When the game shows its user agreement the helper loads nothing past it: accepting is the player's to do.
"""
import shutil
from pathlib import Path

from live import DATA, made_library

NAME, APP, EXE = 'Cyberpunk 2077', 1091500, 'Cyberpunk2077.exe'
WHERE = DATA / 'cplab'
#: On in every step.
FRAMEWORKS = ['Cyber Engine Tweaks', 'RED4ext', 'redscript', 'TweakXL']
THINGS = 'Stroma Lab Things'
#: Later versions of it, each a mod of its own: what is changed in its files.
UPDATES = {
    # (another item and another number)
    f'{THINGS} Added': [('Items.StromaLabThing:\n', 'Items.StromaLabSecond:\n  $base: Items.GenericJunkItem1\nItems.StromaLabThing:\n'),
                        ('  private persistent let number: Int32;\n', '  private persistent let second: Int32;\n  private persistent let number: Int32;\n'),
                        ('    this.number += 1;\n', '    this.number += 1;\n    this.second += 1;\n')],
    # (the same item and the same number by other names)
    f'{THINGS} Renamed': [('Items.StromaLabThing:', 'Items.StromaLabRenamed:'), ('this.number', 'this.counted'), ('let number:', 'let counted:')],
}
#: What the helper says when the game waits for the player to accept its user agreement.
AGREEMENT = 'the user agreement is open'
OWN = Path(__file__).parent / 'savelab/cyberpunk'
CET_MOD = Path('bin/x64/plugins/cyber_engine_tweaks/mods/stroma_lab')


def make_test_library(like: Path, install: Path) -> None:
    """The frameworks of the game's folder `like` in a library (only read), in a library of their own."""
    setup = made_library(WHERE, NAME, APP, install, '5a7e1ab05a7e1ab05a7e1ab05a7e1ab0')
    for name in FRAMEWORKS:
        shutil.copytree(like / 'Mods' / name, setup / 'Mods' / name)


def make(mod: Path, give: int) -> None:
    (mod / CET_MOD).mkdir(parents=True, exist_ok=True)
    script = (OWN / 'lab/init.lua').read_text(encoding='utf-8').replace('local give = 0', f'local give = {give}')
    (mod / CET_MOD / 'init.lua').write_text(script, encoding='utf-8')
    # (F10: without a key for its window, Cyber Engine Tweaks asks for one over the game; where the game writes it, which counts first)
    keys = mod.parents[1] / 'Game Output' / CET_MOD.parents[1] / 'bindings.json'
    keys.parent.mkdir(parents=True, exist_ok=True)
    keys.write_text('{"cet": {"overlay_key": %d}}\n' % (0x79 << 48), encoding='utf-8')


def make_things(mod: Path) -> None:
    """The made-up mod, and beside it its later versions."""
    for name, to in (('StromaLabKeeper.reds', 'r6/scripts/StromaLab'), ('StromaLabThings.yaml', 'r6/tweaks/StromaLab')):
        (mod / to).mkdir(parents=True, exist_ok=True)
        text = (OWN / 'things' / name).read_text(encoding='utf-8')
        (mod / to / name).write_text(text, encoding='utf-8')
        for version, changes in UPDATES.items():
            file, new = mod.with_name(version) / to / name, text
            for old, now in changes:
                new = new.replace(old, now)
            assert new != text
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(new, encoding='utf-8')


def reports(setup: Path) -> list[Path]:
    return [path for path in (setup / 'Game Output', setup / 'Mods') for path in path.rglob('stroma_lab/report.txt')]


def said(setup: Path) -> list[str]:
    return [line for path in reports(setup) for line in path.read_text(encoding='utf-8').splitlines()]
