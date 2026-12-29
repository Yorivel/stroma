"""Where the time before a large list's game starts goes (#150): starts it several times through Stroma on a desktop nobody sees, ends
it as soon as its program is there, and prints how long each step took, from Stroma's log.

    python tools/live/launch_steps.py <the list's folder> <profile> [starts] [Stroma.exe] [settle=45]

The library is the one `listimport.py` made from that folder; the profile gets copied and the copy is taken away again. Stroma is
given `settle` seconds first: 0 is somebody who opens it and presses Play at once. These are Stroma's own
times, on a PC in use: for finding what is slow, not for comparing.
"""
import re
import sys
import time
from pathlib import Path

import tour
from listimport import LISTS
from live import HIDDEN, ROOT, Live, on_hidden_desktop, running
from tour_list import gone, settings_of, steam_with

PROFILE = 'Stroma Steps'


def main() -> int:
    given, like = Path(sys.argv[1]).resolve(), sys.argv[2]
    starts = next((int(a) for a in sys.argv[3:] if a.isdigit()), 4)
    exe = next((Path(a) for a in sys.argv[3:] if a.endswith('.exe')), ROOT / 'src-tauri/target/release/Stroma.exe')
    settle = next((int(a[7:]) for a in sys.argv[3:] if a.startswith('settle=')), 45)
    on_hidden_desktop(starts * 90 + 300)
    where = LISTS / given.name
    places, log = where / 'user/User/Games.toml', where / 'user/Logs/stroma.log'
    kept, stroma, good = places.read_bytes(), None, 0
    copy = where / 'lib' / tour.NAME / 'Profiles' / PROFILE
    documents, copies = tour.documents_now()
    gone(copy)
    try:
        steam_with(Path(settings_of((given / 'ModOrganizer.ini').read_text(encoding='utf-8'), 'gamePath')), where / 'steam')
        places.unlink()  # (the import noted the list's own folder there: Steam's made-up one is asked instead)
        stroma = Live(exe, where / 'user', **{HIDDEN: '1', 'STROMA_STEAM': str(where / 'steam')})
        stroma.page._socket().settimeout(600)
        game = next(game for game in stroma.ask('games') if game['name'] == tour.NAME)
        stroma.ask('create_profile', game=game['id'], profile=like, name=PROFILE, copyOf=like)
        time.sleep(settle)
        for start in range(1, starts + 1):
            read, asked = log.stat().st_size, time.time()
            answer = stroma.ask('launch_game', game=game['id'], profile=PROFILE, said={'updated': True, 'anyway': True, 'unfit': True})
            took = time.time() - asked
            while time.time() < asked + 120 and not running('SkyrimSE.exe'):
                time.sleep(0.1)
            began = time.time() - asked
            for process in running('SkyrimSE.exe') + running('skse64_loader.exe'):
                process.kill()
            with log.open('rb') as file:
                file.seek(read)
                said = file.read().decode('utf-8', 'replace')
            print(f'{start}: {answer["kind"]} after {took:.1f} s, its program there after {began:.1f} s', flush=True)
            for line in re.findall(r'(ready to start in .*|Launch Index\.bin made in .*)', said):
                print('    ', line.strip(), flush=True)
                good += line.startswith('ready')
            time.sleep(12)  # (Stroma sees that it has ended, and makes the index for starts from outside)
    finally:
        for process in running('SkyrimSE.exe') + running('skse64_loader.exe'):
            process.kill()
        if stroma:
            print('Stroma:', stroma.close())
        places.write_bytes(kept)
        tour.documents_back(documents, copies)
        gone(copy)
        gone(where / 'steam')
    print('GOOD' if good == starts else 'NOT GOOD')
    return 0 if good == starts else 1


if __name__ == '__main__':
    sys.exit(main())
