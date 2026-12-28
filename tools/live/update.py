"""Before a release: a published Stroma updates itself to the new release files, on test data, and nothing is lost.

    python tools/live/update.py 0.59.1 0.60.0      # both from dist/

Works on a copy of `testing/data/update` (`data`: user data, `lib`: a library), served from this PC. Ends with 1 when
anything of the library, the settings or what Stroma shows is another than before.
"""
import ctypes
import hashlib
import http.server
import json
import shutil
import sys
import threading
import time

from live import DATA, ROOT, RUNS, Live, compared, fingerprint, on_hidden_desktop, running

PORT = 8766


def serve(new) -> None:
    """The release's files as GitHub gives them."""
    manifest = json.loads((new / 'latest.json').read_text(encoding='utf-8'))
    name = manifest['url'].rsplit('/', 1)[-1]
    manifest['url'] = f'http://127.0.0.1:{PORT}/{name}'
    files = {'/latest.json': json.dumps(manifest).encode(), f'/{name}': (new / name).read_bytes()}

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            content = files[self.path]
            self.send_response(200)
            self.send_header('Content-Length', str(len(content)))
            self.end_headers()
            self.wfile.write(content)

        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(('127.0.0.1', PORT), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()


def moved_here(file, library) -> None:
    """The user data's list of libraries names the copy, and nothing else: a test never touches a real one."""
    drive = library.drive + '\\'
    volume = ctypes.create_unicode_buffer(99)
    ctypes.windll.kernel32.GetVolumeNameForVolumeMountPointW(drive, volume, 99)
    lines = file.read_text(encoding='utf-8').splitlines()
    if sum(line.startswith('[[library]]') for line in lines) != 1:
        sys.exit(f'{file} has to name one library')
    values = {'volume': volume.value, 'path': str(library)[len(drive):], 'last-found': str(library)}
    out = [next((f"{key} = '{value}'" for key, value in values.items() if line.startswith(f'{key} =')), line)
           for line in lines]
    file.write_text('\n'.join(out) + '\n', encoding='utf-8')


def view(stroma: Live) -> dict:
    """What it shows: every game with each profile, the settings and the keys."""
    shown = {'settings': stroma.ask('settings')['values'], 'keys': stroma.ask('keybindings')}
    for game in stroma.ask('games'):
        first = stroma.ask('game_view', game=game['id'], profile=game['profile'])
        for profile in first['profiles']:
            of_it = stroma.ask('game_view', game=game['id'], profile=profile['name'])
            shown[f'{game["name"]}, {profile["name"]}'] = of_it
        shown[f'{game["name"]}, tools'] = stroma.ask('tools', game=game['id'])
    return shown


def differences(was, now, at='') -> tuple[set[str], set[str]]:
    """Where the two differ (`entries[].priority`): what is another or gone, and the fields only the new version has."""
    other, fresh = set(), set()
    if isinstance(was, dict) and isinstance(now, dict):
        for name in was | now:
            if name not in was:
                fresh.add(f'{at}.{name}: {json.dumps(now[name])[:60]}')
            elif name not in now:
                other.add(f'{at}.{name} is gone')
            else:
                deeper = differences(was[name], now[name], f'{at}.{name}')
                other, fresh = other | deeper[0], fresh | deeper[1]
    elif isinstance(was, list) and isinstance(now, list) and len(was) == len(now):
        for one, another in zip(was, now):
            deeper = differences(one, another, f'{at}[]')
            other, fresh = other | deeper[0], fresh | deeper[1]
    elif was != now:
        other.add(f'{at}: {json.dumps(was)[:80]} -> {json.dumps(now)[:80]}')
    return other, fresh


def main() -> int:
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    old, new = (ROOT / 'dist' / version for version in sys.argv[1:])
    on_hidden_desktop(110)
    if running('Stroma.exe'):
        sys.exit('Stroma runs already: close it first')
    work = RUNS / 'update'
    shutil.rmtree(work, ignore_errors=True)
    shutil.copytree(DATA / 'update', work)
    moved_here(work / 'data' / 'User' / 'Libraries.toml', work / 'lib')
    (work / 'app').mkdir()
    shutil.copy2(old / 'Stroma.exe', work / 'app')
    serve(new)
    stroma = Live(work / 'app' / 'Stroma.exe', work / 'data', STROMA_UPDATE_URL=f'http://127.0.0.1:{PORT}/latest.json')
    try:
        time.sleep(4)
        before = view(stroma)
        end = time.time() + 30
        while (state := stroma.ask('update_state')['state'])['state'] != 'ready':
            if time.time() > end:
                sys.exit(f'no update: {state}')
            time.sleep(0.3)
        files = fingerprint(work / 'lib', but=('Generated',))
        print('update ready:', state)
        first = {p.pid for p in running('Stroma.exe')}
        stroma.page.js("window.__TAURI_INTERNALS__.invoke('restart_to_update');1")
        while not (now := {p.pid for p in running('Stroma.exe')}) or now & first:
            time.sleep(0.3)
        stroma.page = stroma.window()
        time.sleep(4)
        after = view(stroma)
    finally:
        print(stroma.close())
    hashes = [hashlib.sha256(path.read_bytes()).hexdigest() for path in (work / 'app' / 'Stroma.exe', new / 'Stroma.exe')]
    print('it is the new one:', hashes[0] == hashes[1])
    views, fresh = differences(before, after)
    changes = compared(files, fingerprint(work / 'lib', but=('Generated',)))
    print('shown otherwise:', sorted(views) or 'nothing')
    print('fields of the new version (look at them):', sorted({one.split('.', 2)[-1] for one in fresh}) or 'none')
    print('files:', {what: found[:9] for what, found in changes.items()})
    good = hashes[0] == hashes[1] and not views and not any(changes.values())
    print('GOOD' if good else 'NOT GOOD')
    return 0 if good else 1


if __name__ == '__main__':
    sys.exit(main())
