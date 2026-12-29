"""The Cyberpunk 2077 side of `savelab.py`: a test library with the frameworks its mods need, the helper (Lua, for Cyber Engine
Tweaks), and a made-up mod, `THINGS`, with what other mods have: an item (TweakXL) and a script that remembers a number
(redscript). The helper writes what is there of both to its `report.txt`, which lands in the library's `Game Output`.

Not tried to its end yet. When the game shows its user agreement the helper loads nothing past it: accepting is the player's to do.
"""
import shutil
from pathlib import Path

from live import DATA, made_library

NAME, APP, EXE = 'Cyberpunk 2077', 1091500, 'Cyberpunk2077.exe'
WHERE = DATA / 'cplab'
#: On in every step.
FRAMEWORKS = ['Cyber Engine Tweaks', 'RED4ext', 'redscript', 'TweakXL']
THINGS = 'Stroma Lab Things'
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
    for name, to in (('StromaLabKeeper.reds', 'r6/scripts/StromaLab'), ('StromaLabThings.yaml', 'r6/tweaks/StromaLab')):
        (mod / to).mkdir(parents=True, exist_ok=True)
        shutil.copyfile(OWN / 'things' / name, mod / to / name)


def reports(setup: Path) -> list[Path]:
    return [path for path in (setup / 'Game Output', setup / 'Mods') for path in path.rglob('stroma_lab/report.txt')]


def said(setup: Path) -> list[str]:
    return [line for path in reports(setup) for line in path.read_text(encoding='utf-8').splitlines()]
