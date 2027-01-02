"""The real Stroma for pictures: a library of real Skyrim mods, and its window on a desktop nobody sees.

`guide_pictures.py` takes the guide's and the README's pictures with it, `page_pictures.py` those of the Nexus Mods page: one list of
mods, so that the three belong together. The mods named below are copied out of a Mod Organizer 2 setup (a public list's, Nordic Souls):
small files as they are, large ones only by name, which is what a conflict goes by. So Stroma itself works out who wins, what a mod lacks
and what doesn't fit the game's version. Their authors and pictures come from Nexus Mods' public API. The first run copies some 6,000
files, later ones keep them. The game isn't started and its folder isn't written to.
"""
import ctypes
import io
import json
import math
import msvcrt
import re
import shutil
import struct
import sys
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path

from PIL import Image, ImageCms

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools' / 'live'))
from live import Live, made_library  # noqa: E402

GAME, STEAM_APP, LIBRARY = 'Skyrim Special Edition', 489830, '5c1e27a7f0d94be0a7d15c3aa2f0e6b1'
ID = f'{LIBRARY}/{GAME}'
SKYLAND, BARRELS = 'Skyland Bits and Bobs - A Clutter Overhaul', "Rally's Barrels"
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
START = 1 << 20  # (of a very large plugin: what it is and what it needs is there)
# The version its mods were last played with: Skyrim's from before its update, so that a launch asks about it.
PLAYED = 'version = "1.6.1170.0"\nbuild = "13253505"\n\n[[files]]\npath = "SkyrimSE.exe"\nsize = 37157144\nwritten = 1\n'

# No notification in the way, and no account's picture.
CLEAN = """(() => { const s = document.createElement('style'); s.textContent = '.notifications-toasts { display: none !important }'; document.head.append(s);
    const plain = () => document.querySelectorAll('img.accounts-avatar').forEach(i => { const c = document.createElement('span'); c.className = 'codicon codicon-account'; i.replaceWith(c); });
    plain(); new MutationObserver(plain).observe(document.body, { subtree: true, childList: true }); })()"""
# What the window hears instead of Stroma's own answer, by the question's name. An account that shows no adult content: none gets into a picture.
ANSWERED = """window.answers = { nexus_adult: () => ({ shown: false, blurred: true }) };
(() => { const asked = window.fetch; window.fetch = async (address, ...more) => {
    const said = await asked(address, ...more), answer = window.answers[String(address).split('/').pop()];
    return answer ? new Response(JSON.stringify(answer(await said.json().catch(() => null))), { headers: said.headers }) : said; }; })()"""


def true_colours(picture: Image.Image) -> Image.Image:
    """A capture of the app in the colours everybody sees. It comes in this screen's own and with its profile, which a WebP doesn't keep:
    Stroma's blue turned dull on the Nexus page."""
    profile = picture.info.get('icc_profile')
    if not profile:
        return picture
    return ImageCms.profileToProfile(picture, ImageCms.ImageCmsProfile(io.BytesIO(profile)), ImageCms.createProfile('sRGB'))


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


def grown(file, size: int) -> None:
    """Gives an open file its size without taking the room for it."""
    ctypes.windll.kernel32.DeviceIoControl(ctypes.c_void_p(msvcrt.get_osfhandle(file.fileno())), 0x900C4, None, 0, None, 0,
                                           ctypes.byref(ctypes.c_ulong()), None)  # (FSCTL_SET_SPARSE)
    file.truncate(size)


def copied(source: Path, target: Path) -> None:
    """A small file as it is, an archive's list of files and the start of a large plugin with nothing behind them, and only the name of any
    other large one."""
    target.parent.mkdir(parents=True, exist_ok=True)
    size, kind = source.stat().st_size, source.suffix.lower()
    if size <= 65536 or (kind in WHOLE and size < 40_000_000):
        shutil.copyfile(source, target)
    elif kind == '.bsa' or kind in WHOLE:
        with source.open('rb') as whole, target.open('wb') as part:
            length = START
            if kind == '.bsa':
                version, start, flags, folders, files, folder_names, file_names = struct.unpack('<4x7I', whole.read(32))
                length = start + folders * (24 if version == 105 else 16) + files * 16 + file_names + (folder_names + folders if flags & 1 else 0)
                whole.seek(0)
            part.write(whole.read(length))
            part.flush()
            grown(part, size)
    else:
        target.touch()


def masters(plugin: Path) -> list[str]:
    """The plugins that one needs, in small letters."""
    with plugin.open('rb') as file:
        header = file.read(24)
        fields, at, found = file.read(struct.unpack_from('<I', header, 4)[0]), 0, []
    while at < len(fields):
        kind, length = struct.unpack_from('<4sH', fields, at)
        if kind == b'MAST':
            found.append(fields[at + 6:at + 5 + length].decode('cp1252').lower())
        at += 6 + length
    return found


def plugins_of(setup: Path, names: list[str], mods: Path, game: Path) -> str:
    """The profile's lines about Skyrim's plugins, in the order the setup in Mod Organizer 2 has them. Patches for mods that aren't among
    `names` go: an installer would have left them out."""
    there = {file.name.lower(): file for name in names for file in (setup / 'Mods' / name / 'Data').glob('*.es[mlp]')}
    own = {file.name.lower() for file in (game / 'Data').glob('*.es[mlp]')}
    while gone := [name for name, file in there.items() if not set(masters(file)) <= own | there.keys()]:
        for name in gone:
            there.pop(name).unlink()
    order = next((mods.parent / 'profiles').glob('*/loadorder.txt')).read_text(encoding='utf-8').lower().splitlines()
    place = {name: at for at, name in enumerate(order)}
    return ''.join(f'\n[[plugin]]\nname = "{there[name].name}"\nenabled = true\n' for name in sorted(there, key=lambda name: place.get(name, len(place))))


def noted(folder: Path, page: int, version: str, known: dict, day: int, **more: str) -> None:
    """Writes what Stroma keeps of a mod. `known`: what its page says (`about`). `day`: in the order they were installed."""
    if not (folder / 'Mod picture.jpg').is_file():
        (folder / 'Mod picture.jpg').write_bytes(fetched(known['pictureUrl']))
    (folder / 'Mod.toml').write_text(
        f'version = "{version}"\nauthor = {json.dumps(known["author"], ensure_ascii=False)}\nnexus-id = {page}\n'
        f'picture = "Mod picture.jpg"\ninstalled = {installed(day):%Y-%m-%dT%H:%M:%SZ}\n'
        + ''.join(f'{key} = "{value}"\n' for key, value in more.items()), encoding='utf-8', newline='\n')


def installed(day: int) -> datetime:
    return datetime(2026, 12, 10 + day // 2, 18, tzinfo=timezone.utc)


def library(out: Path, mods: Path, game: Path, order: dict[str, list[str]] = ORDER, anew: tuple[str, ...] = (), install: Path | None = None) -> Path:
    """The library with the mods of `order` made anew in `out`, but for what takes long and is there already: the mods' files (not those of
    `anew`, which the pictures change), and the tools Stroma fetches for itself. The game's folder in it. `install`: where Stroma is told
    that the game is, when that isn't `game`."""
    names, setup, kept = [name for group in order.values() for name in group], out / 'lib' / GAME, out.with_name(f'{out.name}.kept')
    for folder in (setup / 'Mods', out / 'user' / 'Tools'):
        if folder.is_dir() and not (kept / folder.name).is_dir():  # (it is there when a run was cut short)
            kept.mkdir(exist_ok=True)
            folder.rename(kept / folder.name)
    shutil.rmtree(out, ignore_errors=True)
    setup = made_library(out, GAME, STEAM_APP, install or game, LIBRARY)
    if kept.is_dir():
        for folder in kept.iterdir():
            to = (setup if folder.name == 'Mods' else out / 'user') / folder.name
            if to.is_dir():
                to.rmdir()
            folder.rename(to)
        kept.rmdir()
    for folder in (setup / 'Mods').iterdir():
        if folder.name not in names or folder.name in anew:
            shutil.rmtree(folder)
    notes = {name: (mods / name / 'meta.ini').read_text(encoding='utf-8', errors='replace') for name in names}
    pages = {name: int(re.search(r'(?mi)^modid=(\d+)', note)[1]) for name, note in notes.items()}
    missing = [name for name in names if not (setup / 'Mods' / name / 'Mod.toml').is_file()]  # (written last)
    known = about(list(pages.values()))
    with ThreadPoolExecutor(6) as pool:
        list(pool.map(lambda job: copied(*job), [(file, setup / 'Mods' / name / placed(file.relative_to(mods / name))) for name in missing
                                                 for file in (mods / name).rglob('*') if file.is_file() and file.name.lower() != 'meta.ini']))
    for day, name in enumerate(names):
        version = re.sub(r'(\.0)+$', '', re.search(r'(?mi)^version=[a-z]*(.*)', notes[name])[1].strip())
        noted(setup / 'Mods' / name, pages[name], version if '.' in version else f'{version}.0', known[pages[name]], day)
    entries = []
    for group, inside in order.items():
        entries += [f'[[entry]]\nseparator = "{group}"\n'] + [f'[[entry]]\nmod = "{name}"\nenabled = true\n' for name in inside]
    (setup / 'Profiles/Default/Load order.toml').write_text('\n'.join(entries) + plugins_of(setup, names, mods, game), encoding='utf-8', newline='\n')
    (setup / 'Generated/Game Version.toml').write_text(PLAYED, encoding='utf-8', newline='\n')
    state, now = out / 'user/User/State.toml', json.loads((ROOT / 'package.json').read_text(encoding='utf-8'))['version']
    text = re.sub('last-version = .*', f'last-version = "{now}"', state.read_text(encoding='utf-8'))
    state.write_text(f'side-bar-visible = false\npage-names-offered = ["{ID}"]\n{text}', encoding='utf-8')
    return setup


class Window:
    """What the pictures need of the running Stroma. Things are found by a line of JavaScript, and clicked where they are."""

    def __init__(self, stroma: Live, out: Path):
        self.stroma, self.page, self.out = stroma, stroma.page, out

    def sized(self, width: int, height: int) -> None:
        self.page.send('Emulation.setDeviceMetricsOverride', width=width, height=height, deviceScaleFactor=2, mobile=False)
        time.sleep(0.6)

    def until(self, expression: str, seconds: float = 25):
        end = time.time() + seconds
        while not (found := self.page.js(expression)):
            if time.time() > end:
                self.page.capture().save(self.out / 'failed.png')
                raise SystemExit(f'not there ({self.out / "failed.png"}): {expression[:140]}')
            time.sleep(0.1)
        return found

    def asked(self, command: str, seconds: float = 120, **args):
        """What Stroma answers to something that takes long: the driver waits 30 seconds for one answer of the page."""
        self.page.js(f'window.said = null; window.__TAURI_INTERNALS__.invoke({json.dumps(command)}, {json.dumps(args)})'
                     '.then(v => window.said = { v: v ?? null }, e => window.said = { e: e.message ?? String(e) }); 0')
        said = self.until('window.said', seconds)
        if 'e' in said:
            raise SystemExit(f'{command}: {said["e"]}')
        return said['v']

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
        """Scrolls the list an element is in until that is its first row. A short list, all of which shows, stays as it is."""
        self.until(f"""(e => {{ if (!e) return false; let list = e.parentElement;
            while (list && (!/auto|scroll/.test(getComputedStyle(list).overflowY) || list.scrollHeight <= list.clientHeight + 1)) list = list.parentElement;
            if (list) list.scrollTop += e.getBoundingClientRect().top - list.getBoundingClientRect().top - {room}; return true; }})({element})""")
        time.sleep(0.8)

    def saved(self, file: Path, *part: float) -> None:
        self.page.move(700, 3, 0.8)  # (nothing is hovered there)
        true_colours(self.page.capture(*part)).save(file, quality=90, method=6)
        print('saved', file.name, flush=True)

    def started(self) -> None:
        """Waits for the mod list, and makes sure that it is the pictures' own."""
        self.until("!!document.querySelector('main [data-name]')", 40)
        if not all(game['id'].startswith(LIBRARY) for game in self.stroma.ask('games')):
            raise SystemExit("another library than the pictures' own is open: nothing was clicked")
        self.page.send('Page.enable')
        self.page.send('Page.addScriptToEvaluateOnNewDocument', source=ANSWERED)  # (from the next `opened` on)

    def settled(self) -> None:
        """Waits until Stroma has worked out who wins and what each mod needs."""
        self.until("[...document.querySelectorAll('main [data-name] .codicon')].some(i => i.className.includes('arrow'))")
        time.sleep(1)

    @staticmethod
    def tab_of_page(name: str) -> str:
        """A tab of the mod's page."""
        return f"[...document.querySelectorAll('.mod-view .navbar *')].find(e => !e.children.length && e.textContent.trim() === {json.dumps(name)})"

    def opened(self, **state) -> None:
        """The window as Stroma opens it when it was left like this: the same start for each picture, whatever the one before did.
        `state`: what differs from how it was at first (State.toml's settings, with _ for -)."""
        if not hasattr(self, 'first'):
            self.first = self.stroma.ask('ui_state')
        ui = json.loads(json.dumps(self.first))
        for name, value in state.items():
            name = name.replace('_', '-')
            ui[name] = {**ui.get(name, {}), **value} if isinstance(value, dict) else value
        for again in range(10):
            time.sleep(again / 2)
            self.stroma.ask('save_ui_state', ui=ui)
            self.page.js("document.querySelector('main').dataset.before = ''; location.reload()")
            self.until("!!document.querySelector('main:not([data-before]) :is([data-name], .home, .first-start)')", 40)
            now = self.stroma.ask('ui_state')
            if all(now[key] == ui[key] for key in ('tabs', 'active-tab', 'side-bar-visible', 'side-bar-view', 'secondary-side-bar')):
                break  # (else the window had saved how it was, just before it closed: on a busy PC that happens more than once)
        else:
            raise SystemExit("the window kept opening as it had been, not as it was told to")
        self.page.js(CLEAN)
        time.sleep(1)


class Film:
    """The window while something is done in it, with the pointer drawn in once it was placed. Each step is taken while everything stands still, so that it
    plays evenly however long the taking took."""

    POINTER = ("(() => { const p = document.createElement('div'); p.id = 'film-pointer'; p.style.cssText = 'display:none;position:fixed;left:0;top:0;z-index:2147483647;pointer-events:none';"
               "p.innerHTML = '<svg width=\"20\" height=\"26\" viewBox=\"-1 -1 20 26\"><path d=\"M1 1v17.6l4.2-4 2.8 6.6 3-1.3-2.8-6.4h5.8z\" fill=\"#fff\" stroke=\"#111\" stroke-width=\"1.2\" stroke-linejoin=\"round\"/></svg>';"
               "document.body.append(p); })()")
    STEP = 40

    def __init__(self, window: Window, *part: float):
        self.window, self.page, self.part = window, window.page, part
        self.frames: list[Image.Image] = []
        self.times: list[int] = []
        self.held = 0
        self.page.js(self.POINTER)

    def taken(self, milliseconds: int) -> None:
        """What shows now, for so long."""
        frame = true_colours(self.page.capture(*self.part))
        if self.frames and frame.tobytes() == self.frames[-1].tobytes():
            self.times[-1] += milliseconds
        else:
            self.frames.append(frame)
            self.times.append(milliseconds)

    def at(self, x: float, y: float) -> None:
        """The pointer is here, without a picture of how it came."""
        self.page.move(x, y, 0, buttons=self.held)
        self.page.js(f"Object.assign(document.getElementById('film-pointer').style, {{ display: '', transform: 'translate({x}px,{y}px)' }})")

    def to(self, x: float, y: float, milliseconds: int = 480) -> None:
        """It moves there, slow at both ends."""
        from_x, from_y, steps = self.page.x, self.page.y, max(1, milliseconds // self.STEP)
        for step in range(1, steps + 1):
            part = (1 - math.cos(math.pi * step / steps)) / 2
            self.at(from_x + (x - from_x) * part, from_y + (y - from_y) * part)
            self.taken(self.STEP)

    def on(self, element: str, milliseconds: int = 480, place: float = 0.5) -> None:
        x, y, width, height = self.window.box(element)
        self.to(x + min(width * place, 220), y + height / 2, milliseconds)

    def keys(self, *keys: str, milliseconds: int = 400) -> None:
        for key in keys:
            self.page.keys(key, 0.35)
        self.taken(milliseconds)

    def press(self, ctrl: bool = False) -> None:
        self.held = 1
        self.page.send('Input.dispatchMouseEvent', type='mousePressed', x=self.page.x, y=self.page.y, button='left', buttons=1, clickCount=1, modifiers=2 * ctrl)

    def let_go(self, ctrl: bool = False) -> None:
        self.held = 0
        self.page.send('Input.dispatchMouseEvent', type='mouseReleased', x=self.page.x, y=self.page.y, button='left', buttons=0, clickCount=1, modifiers=2 * ctrl)

    def click(self, milliseconds: int = 400, ctrl: bool = False) -> None:
        self.press(ctrl)
        self.let_go(ctrl)
        time.sleep(0.25)
        self.taken(milliseconds)

    def saved(self, file: Path) -> None:
        # (kmax 0: no whole picture again every few frames)
        self.frames[0].save(file, save_all=True, append_images=self.frames[1:], duration=self.times, loop=0, quality=86, method=4, kmin=0, kmax=0)
        print(f'saved {file.name}: {len(self.frames)} pictures, {sum(self.times) / 1000:.1f} s, {file.stat().st_size // 1024} KB', flush=True)


def named(text: str, among: str) -> str:
    return f"[...document.querySelectorAll({json.dumps(among)})].find(e => (e.ariaLabel || e.innerText).trim().split('\\n')[0].startsWith({json.dumps(text)}))"


def listed(name: str) -> str:
    return f"[...document.querySelectorAll('main [data-name]')].find(e => e.dataset.name === {json.dumps(name)} && !e.closest('.sticky'))"
