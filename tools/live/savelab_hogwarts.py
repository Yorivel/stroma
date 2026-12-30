"""What a mod leaves in Hogwarts Legacy's saves (#128). The game keeps the player's things in a database inside each save. So no mod has to be
made for this: the names no game file knows are put into a copy of a save, as a mod that is gone leaves them, and the game loads it and saves.

    python tools/live/savelab_hogwarts.py put <save> <new save>      the made-up things put in (only into a save that isn't packed)
    python tools/live/savelab_hogwarts.py read <save>...             which of them are in each, and what the player has
        --oodle <file>                   oo2ext_7_win64.dll of a game that has it, for the packed saves this game writes now; only read

Between the two: `tour_hogwarts.py <folder of saves> <save> --what save`, which loads the save and has the game write one.
"""
import argparse
import ctypes
import sqlite3
import struct
import sys
import tempfile
from pathlib import Path

DATABASE, PACKED = b'SQLite format 3\0', 0x9E2A83C1
#: The made-up mod's names: something in the bag, something worn, and how many of the first.
THING, ROBE, MANY = 'StromaLabItem', 'StromaLabRobe', 3
FIELD = b'RawDatabaseImage\0'


def _image(save: bytes) -> tuple[int, int]:
    """Where the database's field has its count of bytes, and that count."""
    at = save.index(b'ByteProperty\0', save.index(FIELD)) + len(b'ByteProperty\0') + 1
    return at, struct.unpack_from('<i', save, at)[0]


def database(save: bytes, oodle: Path | None) -> bytes:
    """The database in a save, unpacked."""
    at, size = _image(save)
    data = save[at + 4:at + 4 + size]
    if data.startswith(DATABASE):
        return data
    if struct.unpack_from('<I', data)[0] != PACKED:
        raise SystemExit('neither a database nor a packed one')
    if not oodle:
        raise SystemExit('this save is packed: --oodle')
    unpack = ctypes.WinDLL(str(oodle)).OodleLZ_Decompress
    unpack.restype = ctypes.c_int64
    unpack.argtypes = [ctypes.c_char_p, ctypes.c_int64, ctypes.c_char_p, ctypes.c_int64, *[ctypes.c_int] * 3, ctypes.c_void_p, ctypes.c_int64,
                       *[ctypes.c_void_p] * 3, ctypes.c_int64, ctypes.c_int]
    whole, place = b'', 0
    while place < len(data):
        _, block, _, full = struct.unpack_from('<QQQQ', data, place)
        place, blocks = place + 32, -(-full // block)
        sizes = [struct.unpack_from('<QQ', data, place + 16 * number) for number in range(blocks)]
        place += 16 * blocks
        for small, large in sizes:
            out = ctypes.create_string_buffer(large)
            if unpack(data[place:place + small], small, out, large, 1, 0, 0, None, 0, None, None, None, 0, 3) != large:
                raise SystemExit('a block could not be unpacked')
            whole, place = whole + out.raw, place + small
    return whole[whole.index(DATABASE):]  # (its size comes first)


def put(save: bytes) -> bytes:
    """The save with the made-up things in it: in the bag and in the store of ingredients, and a robe that is worn."""
    at, size = _image(save)
    if not save[at + 4:].startswith(DATABASE):
        raise SystemExit('things go only into a save that is not packed')
    with tempfile.TemporaryDirectory() as folder:
        file = Path(folder) / 'save.db'
        file.write_bytes(save[at + 4:at + 4 + size])
        data = sqlite3.connect(file)
        free = data.execute("SELECT min(SlotNumber) FROM InventoryDynamic WHERE CharacterID = 'Player0' AND HolderID = 'ActorBackpack' AND ItemID IS NULL").fetchone()[0]
        next_one = data.execute("SELECT max(SlotNumber) + 1 FROM InventoryDynamic WHERE CharacterID = 'Player0' AND HolderID = 'ResourceInventory'").fetchone()[0]
        data.execute("UPDATE InventoryDynamic SET ItemID = ?, Count = ? WHERE CharacterID = 'Player0' AND HolderID = 'ActorBackpack' AND SlotNumber = ?", (THING, MANY, free))
        data.execute("INSERT INTO InventoryDynamic (CharacterID, HolderID, SlotNumber, ItemID, Count) VALUES ('Player0', 'ResourceInventory', ?, ?, ?)", (next_one, THING, MANY))
        gear, variation = data.execute("SELECT GearID, GearVariation FROM EquippedGearDynamic WHERE ActorID = 'Player0' AND SlotID = 'OUTFIT'").fetchone()
        for table, column in (('GearItemsDynamic', 'GearID'), ('EquippedGearDynamic', 'GearID'), ('InventoryDynamic', 'ItemID')):
            place = 'GearVariation' if column == 'GearID' else 'Variation'
            data.execute(f'UPDATE {table} SET {column} = ? WHERE {column} = ? AND {place} = ?', (ROBE, gear, variation))
        data.commit()
        data.close()
        image = file.read_bytes()
    # (the field's own size, before its type's name, counts the count too)
    head = save.index(b'ArrayProperty\0', save.index(FIELD)) + len(b'ArrayProperty\0')
    if struct.unpack_from('<q', save, head)[0] != size + 4:
        raise SystemExit("the database's field is built another way than known")
    new = bytearray(save[:at + 4] + image + save[at + 4 + size:])
    struct.pack_into('<q', new, head, len(image) + 4)
    struct.pack_into('<i', new, at, len(image))
    return bytes(new)


def read(save: bytes, oodle: Path | None) -> list[str]:
    """What is in the save of the made-up things, and how much there is altogether."""
    with tempfile.TemporaryDirectory() as folder:
        file = Path(folder) / 'save.db'
        file.write_bytes(database(save, oodle))
        data = sqlite3.connect(file)
        own = "SELECT HolderID, SlotNumber, ItemID, Count FROM InventoryDynamic WHERE CharacterID = 'Player0' AND ItemID "
        found = [f'has {row}' for row in data.execute(own + 'IN (?, ?)', (THING, ROBE))]
        found += [f'gear {row}' for row in data.execute('SELECT GearID, GearVariation FROM GearItemsDynamic WHERE GearID = ?', (ROBE,))]
        found += [f'wears {row}' for row in data.execute("SELECT SlotID, GearID FROM EquippedGearDynamic WHERE ActorID = 'Player0' ORDER BY 1")]
        found.append(f"{len(data.execute(own + 'IS NOT NULL').fetchall())} kinds of things, database {data.execute('PRAGMA integrity_check').fetchone()[0]}")
        data.close()
    return found


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('what', choices=['put', 'read'])
    parser.add_argument('saves', type=Path, nargs='+')
    parser.add_argument('--oodle', type=Path)
    args = parser.parse_args()
    if args.what == 'put':
        if len(args.saves) != 2 or args.saves[1].exists():
            parser.error('put takes a save and the name of a new one')
        args.saves[1].write_bytes(put(args.saves[0].read_bytes()))
        return 0
    for file in args.saves:
        print(file)
        for line in read(file.read_bytes(), args.oodle):
            print('    ', line)
    return 0


if __name__ == '__main__':
    sys.exit(main())
