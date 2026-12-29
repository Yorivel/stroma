"""What each step of `savelab.py` left in the save, against the first of them (#128). Only reads.

    python tools/live/savelab_read.py "The Witcher 3" base noise1 noise2 with without

The steps are folders in `testing/runs/savelab/<game>`, or paths; from each the newest save is taken. Give the steps without a change
first: what differs between those is noise. Needs the Python package `lz4`.

The Witcher 3: how often each named value and block is stored, the names the save knows, and what our mod noted in it (`facts`).
Skyrim: the changed forms and the running scripts by plugin and script, and the plugins the save names. Laid out as
https://en.uesp.net/wiki/Skyrim_Mod:Save_File_Format says; a save that doesn't add up is refused.
"""
import re
import struct
import sys
from collections import Counter
from pathlib import Path

import lz4.block

from live import RUNS

PATTERNS = {'The Witcher 3': '*.sav', 'Skyrim Special Edition': '*.ess'}


def witcher(path: Path) -> dict[str, Counter]:
    packed = path.read_bytes()
    if packed[:8] != b'SNFHFZLC':
        raise ValueError(f"{path} isn't a save of The Witcher 3")
    chunks, at = struct.unpack_from('<II', packed, 8)
    data = b''
    for chunk in range(chunks):
        stored, size, _ = struct.unpack_from('<III', packed, 16 + 12 * chunk)
        data += lz4.block.decompress(packed[at:at + stored], uncompressed_size=size)
        at += stored
    at = data.index(b'NMMANU') + 6
    count, at, names = struct.unpack_from('<I', data, at)[0], at + 8, []
    for _ in range(count):
        length = data[at]
        names.append(data[at + 1:at + 1 + length].decode('latin-1'))
        at += 1 + length

    def stored(kind: bytes) -> Counter:
        """How often each name comes after `kind`, by its number in the save's names."""
        numbers = (struct.unpack_from('<H', data, found.end())[0] for found in re.finditer(kind, data[:-2]))
        return Counter(names[number - 1] if 0 < number <= len(names) else f'({number})' for number in numbers)

    facts = (fact.decode() for fact in re.findall(rb'stroma_lab_[\w-]+?_had_\d+', data))
    return {'values': stored(b'PORP'), 'blocks': stored(b'BLCK'), 'names': Counter(names), 'facts': Counter(facts)}


def skyrim(path: Path) -> dict[str, Counter]:
    packed = path.read_bytes()
    if packed[:13] != b'TESV_SAVEGAME':
        raise ValueError(f"{path} isn't a save of Skyrim")
    end = 17 + struct.unpack_from('<I', packed, 13)[0]
    width, height, way = struct.unpack_from('<IIH', packed, end - 10)
    at = end + width * height * 4
    size, stored = struct.unpack_from('<II', packed, at)
    if way != 2:
        raise ValueError(f'{path}: compression {way} is not known')
    data = lz4.block.decompress(packed[at + 8:at + 8 + stored], uncompressed_size=size)

    def text(at: int) -> tuple[str, int]:
        length = struct.unpack_from('<H', data, at)[0]
        return data[at + 2:at + 2 + length].decode('latin-1'), at + 2 + length

    plugins, at = {}, 6
    for number in range(data[5]):
        plugins[number], at = text(at)
    light, at = struct.unpack_from('<H', data, at)[0], at + 2
    for number in range(light):
        plugins[0xFE000 | number], at = text(at)
    places = struct.unpack_from('<10I', data, at)
    # (they count from the start of the file as it would be unpacked; the first table comes right after them)
    before = places[2] - (at + 100)
    numbers_at = places[0] - before
    numbers = struct.unpack_from(f'<{struct.unpack_from("<I", data, numbers_at)[0]}I', data, numbers_at + 4)

    def owner(reference: int) -> str:
        kind, value = reference >> 22, reference & 0x3FFFFF
        if kind == 1:
            return 'Skyrim.esm'
        if kind == 2 or not 0 < value <= len(numbers):
            return '(made in play)'
        form = numbers[value - 1]
        return plugins.get(form >> 12 if form >> 24 == 0xFE else form >> 24, '(made in play)')

    changed, at = Counter(), places[4] - before
    for _ in range(places[9]):
        lengths = {0: '<BB', 1: '<HH', 2: '<II'}[data[at + 7] >> 6]
        changed[owner(int.from_bytes(data[at:at + 3], 'big'))] += 1
        at += 9 + struct.calcsize(lengths) + struct.unpack_from(lengths, data, at + 9)[0]
    if at != places[5] - before:
        raise ValueError(f"{path}: its changed forms don't add up")
    scripts = Counter()
    for _ in range(places[8]):
        kind, length = struct.unpack_from('<II', data, at)
        if kind == 1001:
            scripts = _instances(data[at + 8:at + 8 + length])
        at += 8 + length
    return {'plugins': Counter(plugins.values()), 'changed forms': changed, 'running scripts': scripts}


def _instances(data: bytes) -> Counter:
    """How often each script runs on something."""
    def number(at: int) -> int:
        return struct.unpack_from('<I', data, at)[0]

    count, at, texts = number(2), 6, []
    for _ in range(count):
        length = struct.unpack_from('<H', data, at)[0]
        texts.append(data[at + 2:at + 2 + length].decode('latin-1'))
        at += 2 + length
    scripts, at = number(at), at + 4
    for _ in range(scripts):  # (its name, what it extends, and its variables: two names each)
        at += 12 + 8 * number(at + 8)
    count, at = number(at), at + 4
    # (the game writes a name now in one case, now in another)
    return Counter(texts[number(at + 20 * i + 8)].lower() for i in range(count))


READERS = {'The Witcher 3': witcher, 'Skyrim Special Edition': skyrim}


def main() -> int:
    if len(sys.argv) < 4 or sys.argv[1] not in READERS:
        print(__doc__)
        return 2
    game, first, *steps = sys.argv[1:]

    def read(step: str) -> dict[str, Counter]:
        folder = Path(step) if Path(step).is_dir() else RUNS / 'savelab' / game / step
        return READERS[game](max(folder.glob(PATTERNS[game]), key=lambda save: save.stat().st_mtime))

    before = read(first)
    for step in steps:
        now = read(step)
        print(f'== {step} against {first}')
        for what, counts in now.items():
            differ = {name: counts[name] - before[what][name] for name in counts | before[what] if counts[name] != before[what][name]}
            most = sorted(differ.items(), key=lambda one: -abs(one[1]))
            shown = ', '.join(f'{name} {by:+}' + (' (all)' if by < 0 and not counts[name] else '') for name, by in most[:25])
            print(f'   {what}: {shown or "the same"}' + (f' and {len(most) - 25} more' if len(most) > 25 else ''))
    return 0


if __name__ == '__main__':
    sys.exit(main())
