"""Takes the Nexus page's pictures of the app: the real Stroma with real Skyrim mods, on a desktop nobody sees.

    python tools/media/page_pictures.py <Stroma.exe> <the mods folder of a Mod Organizer 2 setup> <Skyrim's folder>

The mods are `real_app.py`'s. The game isn't started: the question about its update comes before that. The pictures go into `docs/nexus`: look
at each, nothing private may be in them, then run `nexus_page.py`.
"""
import sys
import time
from pathlib import Path

from real_app import BARRELS, GAME, ROOT, SKYLAND, Window, library, listed, named
from live import RUNS, Live, on_hidden_desktop

OUT, PICTURES = RUNS / 'page-pictures', ROOT / 'docs' / 'nexus'
SIDE, MENU = '[data-part=sidebar] [role=treeitem]', '[role=menu] [role^=menuitem]'
SHOWN = (0, 0, 1020, 470)  # (as much of the window as the page shows)


def pictures(window: Window) -> None:
    window.sized(1020, 600)
    window.started()
    window.opened(explained=['launch', 'conflict-order'], side_bar_width=500, mod_list={'view': 'grid'}, secondary_side_bar={'visible': False, 'width': 430})
    window.settled()
    window.on_top(listed('Clutter'), 6)
    window.saved(PICTURES / 'app-before.webp', *SHOWN)
    window.click(listed(SKYLAND))
    window.saved(PICTURES / 'app-after.webp', *SHOWN)

    window.page.js("document.querySelector('.list-view-button').focus()")
    window.page.keys('Space', 0.4)
    window.click(named('View as List with Icons', MENU))
    window.click(listed(BARRELS), right=True, settle=0.5)
    window.click(named('Show Conflicts', MENU), settle=1.5)
    window.click(named('barrel01.nif', SIDE))
    window.on_top(named(BARRELS, f'{SIDE}[aria-level="1"]'))
    window.on_top(listed('Clutter'), 6)
    window.saved(PICTURES / 'app-conflicts.webp', *SHOWN)

    window.click(named('Toggle Primary Side Bar', 'button[aria-label]'))
    window.twice(listed(SKYLAND))
    window.click(window.tab_of_page('Nexus Mods'), settle=5)
    window.on_top(listed('Clutter'), 6)
    window.saved(PICTURES / 'app-page.webp', *SHOWN)

    window.sized(1106, 480)
    window.click(named(f'Launch {GAME}', 'main button[aria-label]'))
    window.until("[...document.querySelectorAll('h2')].some(e => e.innerText.endsWith('Was Updated'))")
    time.sleep(3)  # (which of them have a file for the new version is asked of Nexus Mods)
    window.saved(PICTURES / 'updated.webp', *window.box("document.querySelector('.onboarding-a-card')"))
    window.click(named('Not Now', 'button'))


def main() -> None:
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    program, mods, game = map(Path, sys.argv[1:])
    on_hidden_desktop(120, before=lambda: library(OUT, mods, game))
    stroma = Live(program, OUT / 'user')
    try:
        pictures(Window(stroma, OUT))
    finally:
        print(stroma.close())


if __name__ == '__main__':
    main()
