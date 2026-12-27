"""After a release: the Stroma that is installed here updates itself to it, with its own button, and shows what it did before.

    python tools/live/follow.py 0.61.0
"""
import sys
import time

from live import INSTALLED, Live, on_hidden_desktop, running
from update import differences, view


def main() -> int:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    on_hidden_desktop(200)
    if running('Stroma.exe'):
        sys.exit('Stroma runs already: close it first')
    stroma = Live(INSTALLED)
    try:
        time.sleep(6)
        before = view(stroma)
        end = time.time() + 120
        while (state := stroma.ask('update_state')['state'])['state'] != 'ready':
            if time.time() > end:
                sys.exit(f'no update: {state}')
            time.sleep(1)
        print('update ready:', state)
        if state.get('version') != sys.argv[1]:
            sys.exit('not the version that was meant')
        first = {p.pid for p in running('Stroma.exe')}
        stroma.page.js("window.__TAURI_INTERNALS__.invoke('restart_to_update');1")
        while not (now := {p.pid for p in running('Stroma.exe')}) or now & first:
            time.sleep(0.3)
        stroma.page = stroma.window()
        time.sleep(6)
        state = stroma.ask('update_state')
        views, fresh = differences(before, view(stroma))
    finally:
        print(stroma.close())
    print('now:', state)
    print('shown otherwise:', sorted(views)[:20] or 'nothing')
    print('fields of the new version:', sorted({one.split('.', 2)[-1] for one in fresh})[:20] or 'none')
    return 1 if views else 0


if __name__ == '__main__':
    sys.exit(main())
