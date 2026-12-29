"""Makes the Skyrim helper of `savelab.py`: compiles its script with the game's own Papyrus compiler (it comes with the Creation
Kit's files in the game's folder) and writes the plugin with the quest that runs it.
"""
import shutil
import struct
import subprocess
import tempfile
import zipfile
from pathlib import Path

SCRIPT = Path(__file__).parent / 'savelab/skyrim' / 'StromaSaveLab.psc'
#: The quest's number in the plugin.
QUEST = 0x800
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
    data = [_field(b'HEDR', struct.pack('<fII', 1.7, objects, QUEST + 1)), _field(b'CNAM', b'Stroma tests\0')]
    if objects:
        data += [_field(b'MAST', b'Skyrim.esm\0'), _field(b'DATA', struct.pack('<Q', 0))]
    return _record(b'TES4', 0x200, 0, b''.join(data))


def plugin() -> bytes:
    """A light plugin with one quest that starts with the game and has the script."""
    script = struct.pack('<HHH', 5, 2, 1) + _text(SCRIPT.stem) + struct.pack('<BH', 0, 0)
    quest = _record(b'QUST', 0, 0x01000000 | QUEST, b''.join([
        _field(b'EDID', SCRIPT.stem.encode() + b'\0'), _field(b'VMAD', script),
        _field(b'DNAM', struct.pack('<HBBII', 0x11, 50, 0, 0, 0)), _field(b'NEXT', b''), _field(b'ANAM', struct.pack('<I', 0))]))
    group = b'GRUP' + struct.pack('<I4sIII', 24 + len(quest), b'QUST', 0, 0, 0) + quest
    return _header(2) + group


def make(game: Path, mod: Path, script: str) -> None:
    """The helper as a mod in `mod`, with `script` as its script's text."""
    out = mod / 'Data/Scripts'
    out.mkdir(parents=True, exist_ok=True)
    (mod / 'Data' / f'{SCRIPT.stem}.esp').write_bytes(plugin())
    (mod / 'Data' / ASKS).write_bytes(_header(0))
    with tempfile.TemporaryDirectory() as folder:
        with zipfile.ZipFile(game / 'Data/Scripts.zip') as archive:
            archive.extractall(folder, [name for name in archive.namelist() if name.startswith('Source/Scripts/')])
        source = Path(folder) / 'Source/Scripts'
        (source / SCRIPT.name).write_text(script, encoding='utf-8')
        ran = subprocess.run(
            [str(game / 'Papyrus Compiler/PapyrusCompiler.exe'), SCRIPT.name, '-f=TESV_Papyrus_Flags.flg', f'-i={source}', f'-o={out}'],
            cwd=source, capture_output=True, text=True, timeout=120)
    if not (out / f'{SCRIPT.stem}.pex').exists():
        raise SystemExit(f"the helper's script didn't compile:\n{ran.stdout[-800:]}{ran.stderr[-400:]}")
