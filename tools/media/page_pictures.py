"""Takes the Nexus page's pictures of the app: the real Stroma with real Skyrim mods, on a desktop nobody sees.

    python tools/media/page_pictures.py <Stroma.exe> <the mods folder of a Mod Organizer 2 setup> <Skyrim's folder>

The mods named below are copied out of that folder (a public list's, Nordic Souls) into `testing/runs/page-pictures`: small files as they
are, large ones only by name, which is what a conflict goes by. So Stroma itself works out who wins, and what doesn't fit the game's version.
Their authors and pictures come from Nexus Mods' public API. The first run copies some 5,800 files, later ones keep them. The game isn't started and
its folder isn't written to: the question about its update comes before that. The pictures go into `docs/nexus`: look at each, nothing private
may be in them, then run `nexus_page.py`.
"""
import json
import re
import shutil
import struct
import sys
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools' / 'live'))
from guide_pictures import CLEAN, true_colours  # noqa: E402
from live import RUNS, Live, made_library, on_hidden_desktop  # noqa: E402

GAME, STEAM_APP, LIBRARY = 'Skyrim Special Edition', 489830, '5c1e27a7f0d94be0a7d15c3aa2f0e6b1'
OUT, PICTURES = RUNS / 'page-pictures', ROOT / 'docs' / 'nexus'
BARRELS, SKYLAND = "Rally's Barrels", 'Skyland Bits and Bobs - A Clutter Overhaul'
ORDER = {
    'Core': ['Skyrim Script Extender (SKSE64)', 'Address Library for SKSE Plugins', 'SSE Engine Fixes (skse64 plugin)',
             'Unofficial Skyrim Special Edition Patch - USSEP', 'MCM Helper'],
    'Interface': ['SkyUI', 'moreHUD Inventory Edition', 'TrueHUD - HUD Additions'],
    'Clutter': ['Static Mesh Improvement Mod', 'Ruins Clutter Improved SE', SKYLAND, BARRELS, "Rally's SMIM Chests"],
    'Light & Weather': ['Lux Orbis', 'Lux', 'Obsidian Weathers and Seasons', 'Embers XD - CS'],
    'Combat': ['Precision', 'True Directional Movement - Modernized Third Person Gameplay'],
    'New Lands & Friends': ['Beyond Skyrim - Bruma SE', 'Wyrmstooth', 'INIGO'],
}
WHOLE = {'.dll', '.exe', '.esp', '.esm', '.esl', '.ini', '.toml', '.json'}  # (Stroma reads what is in these)
# The version its mods were last played with: Skyrim's from before its update, so that a launch asks about it.
PLAYED = 'version = "1.6.1170.0"\nbuild = "13253505"\n\n[[files]]\npath = "SkyrimSE.exe"\nsize = 37157144\nwritten = 1\n'


def fetched(address: str, question: bytes | None = None) -> bytes:
    asked = urllib.request.Request(address, question, {'Content-Type': 'application/json', 'User-Agent': 'stroma-page-pictures/1.0'})
    with urllib.request.urlopen(asked, timeout=40) as answer:
        return answer.read()


def about(pages: list[int]) -> dict[int, dict]:
    """The author and the picture of each mod page. One question for all: several numbers in one filter find nothing."""
    parts = ' '.join(f'page{page}: mods(filter: {{gameId: [{{value: "1704"}}], modId: [{{value: "{page}"}}]}}, count: 1) '
                     '{ nodes { modId author pictureUrl } }' for page in pages)
    found = json.loads(fetched('https://api.nexusmods.com/v2/graphql', json.dumps({'query': f'{{ {parts} }}'}).encode()))
    if not found.get('data'):
        raise SystemExit(f'Nexus Mods told nothing about the mods: {json.dumps(found)[:300]}')
    return {mod['modId']: mod for part in found['data'].values() for mod in part['nodes']}


def placed(file: Path) -> Path:
    """Where a file of a Mod Organizer 2 mod is in Stroma: beside the game's program from Root Builder's `Root`, or in `Data`."""
    return Path(*file.parts[1:]) if file.parts[0].lower() == 'root' and len(file.parts) > 1 else Path('Data') / file


def copied(source: Path, target: Path) -> None:
    """A small file as it is, an archive's list of files with nothing behind it, and only the name of any other large one."""
    target.parent.mkdir(parents=True, exist_ok=True)
    size, kind = source.stat().st_size, source.suffix.lower()
    if size <= 65536 or (kind in WHOLE and size < 40_000_000):
        shutil.copyfile(source, target)
    elif kind == '.bsa':
        with source.open('rb') as archive, target.open('wb') as listed:
            version, start, flags, folders, files, folder_names, file_names = struct.unpack('<4x7I', archive.read(32))
            length = start + folders * (24 if version == 105 else 16) + files * 16 + file_names
            archive.seek(0)
            listed.write(archive.read(length + (folder_names + folders if flags & 1 else 0)))
            listed.truncate(size)
    else:
        target.touch()


def prepare(mods: Path, game: Path) -> None:
    """Makes the library anew, but for the mods whose files are there already."""
    names, setup, kept = [name for group in ORDER.values() for name in group], OUT / 'lib' / GAME, OUT.with_name(f'{OUT.name}.mods')
    if (setup / 'Mods').is_dir() and not kept.is_dir():  # (it is there when a run was cut short)
        (setup / 'Mods').rename(kept)
    shutil.rmtree(OUT, ignore_errors=True)
    setup = made_library(OUT, GAME, STEAM_APP, game, LIBRARY)
    if kept.is_dir():
        (setup / 'Mods').rmdir()
        kept.rename(setup / 'Mods')
    notes = {name: (mods / name / 'meta.ini').read_text(encoding='utf-8', errors='replace') for name in names}
    pages = {name: int(re.search(r'(?mi)^modid=(\d+)', note)[1]) for name, note in notes.items()}
    missing = [name for name in names if not (setup / 'Mods' / name / 'Mod.toml').is_file()]  # (written last)
    known = about(list(pages.values()))
    with ThreadPoolExecutor(6) as pool:
        list(pool.map(lambda job: copied(*job), [(file, setup / 'Mods' / name / placed(file.relative_to(mods / name))) for name in missing
                                                 for file in (mods / name).rglob('*') if file.is_file() and file.name.lower() != 'meta.ini']))
        list(pool.map(lambda name: (setup / 'Mods' / name / 'Mod picture.jpg').write_bytes(fetched(known[pages[name]]['pictureUrl'])), missing))
    for day, name in enumerate(names):
        version = re.sub(r'(\.0)+$', '', re.search(r'(?mi)^version=[a-z]*(.*)', notes[name])[1].strip())
        (setup / 'Mods' / name / 'Mod.toml').write_text(
            f'version = "{version if "." in version else f"{version}.0"}"\nauthor = {json.dumps(known[pages[name]]["author"], ensure_ascii=False)}\n'
            f'nexus-id = {pages[name]}\npicture = "Mod picture.jpg"\ninstalled = 2026-12-{10 + day // 2:02}T18:00:00Z\n', encoding='utf-8', newline='\n')
    entries = []
    for group, inside in ORDER.items():
        entries += [f'[[entry]]\nseparator = "{group}"\n'] + [f'[[entry]]\nmod = "{name}"\nenabled = true\n' for name in inside]
    (setup / 'Profiles/Default/Load order.toml').write_text('\n'.join(entries), encoding='utf-8', newline='\n')
    (setup / 'Generated/Game Version.toml').write_text(PLAYED, encoding='utf-8', newline='\n')
    state, now = OUT / 'user/User/State.toml', json.loads((ROOT / 'package.json').read_text(encoding='utf-8'))['version']
    text = re.sub('last-version = .*', f'last-version = "{now}"', state.read_text(encoding='utf-8'))
    state.write_text(f'side-bar-visible = false\nside-bar-width = 500\npage-names-offered = ["{LIBRARY}/{GAME}"]\n{text}\n'
                     '[mod-list]\nview = "grid"\n\n[secondary-side-bar]\nvisible = false\nwidth = 430\n', encoding='utf-8')


class Window:
    """What the pictures need of the running Stroma. Things are found by a line of JavaScript, and clicked where they are."""

    def __init__(self, stroma: Live):
        self.page = stroma.page

    def sized(self, width: int, height: int) -> None:
        self.page.send('Emulation.setDeviceMetricsOverride', width=width, height=height, deviceScaleFactor=2, mobile=False)
        time.sleep(0.6)

    def until(self, expression: str, seconds: float = 25):
        end = time.time() + seconds
        while not (found := self.page.js(expression)):
            if time.time() > end:
                self.page.capture().save(OUT / 'failed.png')
                raise SystemExit(f'not there ({OUT / "failed.png"}): {expression[:140]}')
            time.sleep(0.1)
        return found

    def box(self, element: str) -> list[float]:
        return self.until(f'(e => {{ const r = e?.getBoundingClientRect(); return r?.width ? [r.x, r.y, r.width, r.height] : null; }})({element})')

    def click(self, element: str, right: bool = False, settle: float = 0.8) -> None:
        self.page.js(f"{element}?.scrollIntoView({{ block: 'nearest' }})")
        x, y, width, height = self.box(element)
        self.page.click(x + min(width / 2, 200), y + height / 2, right=right, settle=settle)

    def twice(self, element: str) -> None:
        self.click(element, settle=0.4)
        x, y, width, height = self.box(element)
        for count in (1, 2):
            for kind in ('mousePressed', 'mouseReleased'):
                self.page.send('Input.dispatchMouseEvent', type=kind, x=x + min(width / 2, 200), y=y + height / 2, button='left',
                               buttons=int(kind == 'mousePressed'), clickCount=count)
        time.sleep(1.5)

    def on_top(self, element: str, room: int = 0) -> None:
        """Scrolls the list an element is in until that is its first row."""
        self.until(f"""(e => {{ if (!e) return false; let list = e; while (list.scrollHeight <= list.clientHeight + 1) list = list.parentElement;
            list.scrollTop += e.getBoundingClientRect().top - list.getBoundingClientRect().top - {room}; return true; }})({element})""")
        time.sleep(0.8)

    def saved(self, name: str, *part: float) -> None:
        self.page.move(700, 3, 0.8)  # (nothing is hovered there)
        true_colours(self.page.capture(*part)).save(PICTURES / f'{name}.webp', quality=90, method=6)
        print('saved', name, flush=True)


def named(text: str, among: str) -> str:
    return f"[...document.querySelectorAll({json.dumps(among)})].find(e => (e.ariaLabel || e.innerText).trim().split('\\n')[0].startsWith({json.dumps(text)}))"


def listed(name: str) -> str:
    return f"[...document.querySelectorAll('main [data-name]')].find(e => e.dataset.name === {json.dumps(name)} && !e.closest('.sticky'))"


def pictures(stroma: Live) -> None:
    window, tall = Window(stroma), 470  # (as much of the window as the page shows)
    window.sized(1020, 600)
    window.until("!!document.querySelector('main [data-name]')", 40)
    if [game['id'] for game in stroma.ask('games')] != [f'{LIBRARY}/{GAME}']:
        raise SystemExit("another library than the pictures' own is open: nothing was clicked")
    window.page.js(CLEAN)
    time.sleep(3)
    window.page.js(f"{named('Got It', 'button, a')}?.click()")

    window.on_top(listed('Clutter'), 6)
    window.saved('app-before', 0, 0, 1020, tall)
    window.click(listed(SKYLAND))
    window.saved('app-after', 0, 0, 1020, tall)

    window.page.js("document.querySelector('.list-view-button').focus()")
    window.page.keys('Space', 0.4)
    window.click(named('View as List with Icons', '[role=menu] [role^=menuitem]'))
    window.click(listed(BARRELS), right=True, settle=0.5)
    window.click(named('Show Conflicts', '[role=menu] [role^=menuitem]'), settle=1.5)
    window.click(named('barrel01.nif', '[data-part=sidebar] [role=treeitem]'))
    window.on_top(named(BARRELS, '[data-part=sidebar] [role=treeitem][aria-level="1"]'))
    window.on_top(listed('Clutter'), 6)
    window.saved('app-conflicts', 0, 0, 1020, tall)

    window.click(named('Toggle Primary Side Bar', 'button[aria-label]'))
    window.twice(listed(SKYLAND))
    window.click("[...document.querySelectorAll('.mod-view .navbar *')].find(e => !e.children.length && e.textContent.trim() === 'Nexus Mods')", settle=5)
    window.on_top(listed('Clutter'), 6)
    window.saved('app-page', 0, 0, 1020, tall)

    window.sized(1106, 480)
    window.click(named(f'Launch {GAME}', 'main button[aria-label]'))
    window.until("[...document.querySelectorAll('h2')].some(e => e.innerText.endsWith('Was Updated'))")
    time.sleep(3)  # (which of them have a file for the new version is asked of Nexus Mods)
    window.saved('updated', *window.box("document.querySelector('.onboarding-a-card')"))
    window.click(named('Not Now', 'button'))


def main() -> None:
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    program, mods, game = map(Path, sys.argv[1:])
    on_hidden_desktop(90, before=lambda: prepare(mods, game))
    stroma = Live(program, OUT / 'user')
    try:
        pictures(stroma)
    finally:
        print(stroma.close())


if __name__ == '__main__':
    main()
