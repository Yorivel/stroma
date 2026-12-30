"""Makes the Skyrim helper of `savelab.py`: compiles its script with the game's own Papyrus compiler (it comes with the Creation
Kit's files in the game's folder) and writes the plugin with the quest that runs it. Also a made-up mod, `THINGS`, with what
other mods have: an item, a ring to wear, a quest with stages, a room, and a script that remembers a number. The helper writes to the
game's script log what is there of them.
"""
import re
import shutil
import struct
import subprocess
import tempfile
import zipfile
from pathlib import Path

import frames

SCRIPT = Path(__file__).parent / 'savelab/skyrim' / 'StromaSaveLab.psc'
#: The quest's number in the plugin, the item's and the chest's (which is the helper's, so that it is there in every step).
QUEST, ITEM, CHEST = 0x800, 0x801, 0x802
#: The made-up mod's ring, its room and the marker in it that the player is taken to.
RING, ROOM, SPOT = 0x803, 0x804, 0x805
#: The quest's stages: where it begins and where the player gets to.
STAGES = (0, 30)
#: The made-up mod, and its script, which is its plugin's name too.
THINGS, KEEPER = 'Stroma Lab Things', 'StromaLabThings'
#: The one that plays the game by itself, for `tour.py`.
TOUR = 'StromaTour'
#: The game writes this one beside the saves when its settings say so.
LOG = Path.home() / 'Documents/My Games/Skyrim Special Edition/Logs/Script/Papyrus.0.log'
#: The game's Creation that asks about Survival Mode once a save is loaded: scripts stand still until somebody answers.
ASKS = 'ccqdrsse001-survivalmode.esl'


def _text(text: str) -> bytes:
    return struct.pack('<H', len(text)) + text.encode()


def _field(kind: bytes, data: bytes) -> bytes:
    return kind + struct.pack('<H', len(data)) + data


def _record(kind: bytes, flags: int, number: int, data: bytes) -> bytes:
    return kind + struct.pack('<IIIIHH', len(data), flags, number, 0, 44, 0) + data


def _header(objects: int) -> bytes:
    """A light plugin's own record: how many others it has, up to which number."""
    data = [_field(b'HEDR', struct.pack('<fII', 1.7, objects, SPOT + 1)), _field(b'CNAM', b'Stroma tests\0')]
    if objects:
        data += [_field(b'MAST', b'Skyrim.esm\0'), _field(b'DATA', struct.pack('<Q', 0))]
    return _record(b'TES4', 0x200, 0, b''.join(data))


def _group(label: bytes | int, record: bytes, kind: int = 0) -> bytes:
    label = label if isinstance(label, bytes) else struct.pack('<I', label)
    return b'GRUP' + struct.pack('<I4sIII', 24 + len(record), label, kind, 0, 0) + record


def _room() -> bytes:
    """An empty room with one marker in it, in the groups the game wants around it."""
    room = _record(b'CELL', 0, 0x01000000 | ROOM, b''.join([
        _field(b'EDID', b'StromaLabRoom\0'), _field(b'FULL', b'Stroma Lab Room\0'), _field(b'DATA', struct.pack('<H', 1)),
        _field(b'XCLL', bytes(92)), _field(b'LTMP', bytes(4))]))
    spot = _record(b'REFR', 0x400, 0x01000000 | SPOT, _field(b'NAME', struct.pack('<I', 0x3B)) + _field(b'DATA', bytes(24)))
    inside = _group(0x01000000 | ROOM, _group(0x01000000 | ROOM, spot, 8), 6)
    # (its block and the one in that are the last two digits of its number)
    return _group(b'CELL', _group(ROOM % 10, _group(ROOM // 10 % 10, room + inside, 3), 2))


def plugin(name: str, item: bool, chest: bool = False) -> bytes:
    """A light plugin with one quest that starts with the game and has the script `name`; with an `item` or a `chest` too, or not."""
    script = struct.pack('<HHH', 5, 2, 1) + _text(name) + struct.pack('<BH', 0, 0)
    stages = b''.join(_field(b'INDX', struct.pack('<HBB', stage, 0, 0)) + _field(b'QSDT', b'\0') for stage in STAGES) if item else b''
    quest = _record(b'QUST', 0, 0x01000000 | QUEST, b''.join([
        _field(b'EDID', name.encode() + b'\0'), _field(b'VMAD', script),
        _field(b'DNAM', struct.pack('<HBBII', 0x11, 50, 0, 0, 0)), _field(b'NEXT', b''), stages, _field(b'ANAM', struct.pack('<I', 0))]))
    if chest:
        box = _record(b'CONT', 0, 0x01000000 | CHEST, b''.join([
            _field(b'EDID', b'StromaLabChest\0'), _field(b'OBND', bytes(12)), _field(b'FULL', b'Stroma Lab Chest\0'),
            _field(b'DATA', struct.pack('<Bf', 0, 0))]))
        return _header(4) + _group(b'CONT', box) + _group(b'QUST', quest)
    if not item:
        return _header(2) + _group(b'QUST', quest)
    thing = _record(b'MISC', 0, 0x01000000 | ITEM, b''.join([
        _field(b'EDID', b'StromaLabItem\0'), _field(b'OBND', bytes(12)), _field(b'FULL', b'Stroma Lab Item\0'),
        _field(b'DATA', struct.pack('<If', 1, 0.1))]))
    ring = _record(b'ARMO', 0, 0x01000000 | RING, b''.join([
        _field(b'EDID', b'StromaLabRing\0'), _field(b'OBND', bytes(12)), _field(b'FULL', b'Stroma Lab Ring\0'),
        _field(b'BOD2', struct.pack('<II', 0x40, 2)), _field(b'RNAM', struct.pack('<I', 0x19)), _field(b'DESC', b'\0'),
        _field(b'DATA', struct.pack('<If', 1, 0.1)), _field(b'DNAM', bytes(4))]))
    # (5 records and 8 groups)
    return _header(13) + _group(b'MISC', thing) + _group(b'ARMO', ring) + _room() + _group(b'QUST', quest)


def make(game: Path, mod: Path, script: str) -> None:
    """The helper as a mod in `mod`, with `script` as its script's text."""
    _compile(game, mod, SCRIPT.stem, script)
    (mod / 'Data' / f'{SCRIPT.stem}.esp').write_bytes(plugin(SCRIPT.stem, item=False, chest=True))
    (mod / 'Data' / ASKS).write_bytes(_header(0))


def make_things(game: Path, mod: Path) -> None:
    """The made-up mod, in `mod`."""
    _compile(game, mod, KEEPER, (SCRIPT.parent / f'{KEEPER}.psc').read_text(encoding='utf-8'))
    (mod / 'Data' / f'{KEEPER}.esp').write_bytes(plugin(KEEPER, item=True))


def make_tour(game: Path, mod: Path, skse: Path, streams: bool = False) -> None:
    """The helper of `tour.py`, in `mod`. `skse`: the folder with SKSE's script sources. `streams`: only the fast run across the map."""
    script = (SCRIPT.parent / f'{TOUR}.psc').read_text(encoding='utf-8')
    if streams:
        assert 'bool streams = false' in script
        script = script.replace('bool streams = false', 'bool streams = true')
    _compile(game, mod, TOUR, script, skse)
    plugins = mod / 'Data/SKSE/Plugins'
    plugins.mkdir(parents=True, exist_ok=True)
    shutil.copy(frames.plugin(), plugins)
    (mod / 'Data' / f'{TOUR}.esp').write_bytes(plugin(TOUR, item=False))
    (mod / 'Data' / ASKS).write_bytes(_header(0))


def with_log(settings: Path) -> None:
    """Has the game write its scripts' log, in the profile's copy of its settings."""
    ini = next(settings.rglob('Skyrim.ini'))
    text = ini.read_bytes().decode('latin-1')
    text = re.sub(r'(?m)^(bEnableLogging|bEnableTrace)=\d', r'\1=1', text)
    ini.write_bytes(text.encode('latin-1'))


def said() -> list[str]:
    """What the helper wrote to the log."""
    text = LOG.read_text(encoding='latin-1') if LOG.is_file() else ''
    return re.findall(r'STROMA LAB (.*?)"?\s*$', text, flags=re.M)


def _compile(game: Path, mod: Path, name: str, script: str, skse: Path | None = None) -> None:
    out = mod / 'Data/Scripts'
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as folder:
        with zipfile.ZipFile(game / 'Data/Scripts.zip') as archive:
            archive.extractall(folder, [name for name in archive.namelist() if name.startswith('Source/Scripts/')])
        source = Path(folder) / 'Source/Scripts'
        for own in skse.glob('*.psc') if skse else ():  # (SKSE's have the game's functions too)
            shutil.copy(own, source)
        for own in SCRIPT.parent.glob('*.psc'):  # (one names the other)
            shutil.copy(own, source)
        (source / f'{name}.psc').write_text(script, encoding='utf-8')
        ran = subprocess.run(
            [str(game / 'Papyrus Compiler/PapyrusCompiler.exe'), f'{name}.psc', '-f=TESV_Papyrus_Flags.flg', f'-i={source}', f'-o={out}'],
            cwd=source, capture_output=True, text=True, timeout=120)
    if not (out / f'{name}.pex').exists():
        raise SystemExit(f"the helper's script didn't compile:\n{ran.stdout[-800:]}{ran.stderr[-400:]}")
