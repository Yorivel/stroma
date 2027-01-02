"""Takes the guide's pictures of a mod's page, a text file, the downloads and the conflicts, in the real Stroma on a desktop nobody sees.

    python tools/media/guide_pictures.py <Stroma.exe> [library's game folder]

The first time, the folder of a Cyberpunk 2077 library is needed: the mods named below are copied out of it into
`testing/data/guide` (not committed), with three made-up ones that overlap. Later runs start from that copy. The pictures go into
`testing/runs/guide`; look at each before it takes its place in `guide/.gitbook/assets` (docs/GUIDE-MEDIA.md).
"""
import io
import json
import re
import shutil
import sys
import time
from pathlib import Path

from PIL import Image, ImageCms

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools' / 'live'))
from live import DATA, RUNS, Live, made_library, on_hidden_desktop  # noqa: E402

GAME, LIBRARY = 'Cyberpunk 2077', '00112233445566778899aabbccddeeff'
SET, OUT = DATA / 'guide', RUNS / 'guide'
INSTALL = Path(r'C:\Program Files (x86)\Steam\steamapps\common\Cyberpunk 2077')
LARGEST = 60_000_000  # (a download larger than this isn't copied)
ORDER = {
    'Frameworks': ['RED4ext', 'redscript', 'Cyber Engine Tweaks', 'ArchiveXL', 'TweakXL', 'Codeware', 'Input Loader', 'Mod Settings', 'Native Settings UI',
                   'Equipment-EX', 'Virtual Atelier', 'VendorsXL'],
    'Interface': ['Better Minimap', 'Stats Bar UI Fix', 'Crafting recipe owned and iconic labels',
                  'Preem Menu (Background Blur  -  Pause Menu  -  Animated Snow)'],
    'Night City': ['Neon Streets', 'Better Rain', 'HD Roads'],
    'Gameplay': ['Enemy Quickhack Fixes', 'NCPD Fixes', 'NCR Config', 'Metro System', "Missing Persons - Fixer's Hidden Gems", 'Vehicle Combat',
                 'Senkoh LX Bolt Fix'],
    'Clothes & Looks': ['Comfy Leggings - Fem V - Main File', 'Military Combat Pants - ArchiveXL (2.0)', 'Zenitex FM12 Respirator',
                        'NEON GENESIS Atacama - Traditional or non-REDmod', 'Head Cyberware CCXL', 'AlliekatAXLEyeshadowsUnleashed'],
}
NOT_INSTALLED = ['Machete Finisher Kill Fix', 'Stiletto Platform Heels']  # (only their downloads are there)

WEATHER = """; Weather for Night City
; Every value can be changed while the game is closed.

[Rain]
; How often it rains, from 0.0 (never) to 1.0 (always)
Chance = {rain}
; Seconds from the first drops to the heaviest rain
BuildUp = 90
Puddles = true

[Fog]
Density = {fog}
; Metres above the street where the fog ends
Height = 40

[Sky]
Clouds = 0.6
Stars = true
"""
MADE_UP = {
    'Neon Streets': ('1.1', 'More light in the side streets', {
        'r6/tweaks/BetterRain/rain.yaml': 'Weather.Rain:\n  intensity: 1.0\n  puddles: true\n  neon: true\n'}),
    'Better Rain': ('1.4', 'Heavier rain, and puddles that stay', {
        'engine/config/platform/pc/weather.ini': WEATHER.format(rain='0.35', fog='0.20'),
        'r6/tweaks/BetterRain/rain.yaml': 'Weather.Rain:\n  intensity: 1.4\n  puddles: true\n',
        'r6/tweaks/BetterRain/puddles.yaml': 'Weather.Puddles:\n  dryAfter: 600\n',
        'r6/tweaks/BetterRain/thunder.yaml': 'Weather.Thunder:\n  chance: 0.2\n',
        'r6/scripts/BetterRain/rain.reds': '// Longer rain\nmodule BetterRain\n\npublic func RainMinutes() -> Int32 = 25\n'}),
    'HD Roads': ('2.0', 'Sharper streets, wet and dry', {
        'engine/config/platform/pc/weather.ini': WEATHER.format(rain='0.50', fog='0.05'),
        'r6/tweaks/HDRoads/roads.yaml': 'Roads.Asphalt:\n  detail: 4\n'}),
}
def true_colours(picture: Image.Image) -> Image.Image:
    """A capture of the app in the colours everybody sees. It comes in this screen's own and with its profile, which a WebP or a GIF
    doesn't keep: Stroma's blue turned dull on the Nexus page."""
    profile = picture.info.get('icc_profile')
    if not profile:
        return picture
    return ImageCms.profileToProfile(picture, ImageCms.ImageCmsProfile(io.BytesIO(profile)), ImageCms.createProfile('sRGB'))


# No notification in the way, and no account's picture.
CLEAN = """(() => { const s = document.createElement('style'); s.textContent = '.notifications-toasts { display: none !important }'; document.head.append(s);
    const plain = () => document.querySelectorAll('img.accounts-avatar').forEach(i => { const c = document.createElement('span'); c.className = 'codicon codicon-account'; i.replaceWith(c); });
    plain(); new MutationObserver(plain).observe(document.body, { subtree: true, childList: true }); })()"""
ROWS = "[...document.querySelectorAll('[data-part=sidebar] [role=treeitem], [data-part=sidebar] [role=option]')]"


def collected(source: Path) -> None:
    """The mods and their downloads out of a library, without what is private in them (notes, where they came from)."""
    part = SET.with_name('guide.part')
    shutil.rmtree(part, ignore_errors=True)
    (part / 'Downloads').mkdir(parents=True)
    for mod in [m for group in ORDER.values() for m in group if m not in MADE_UP] + NOT_INSTALLED:
        shutil.copytree(source / 'Mods' / mod, part / 'Mods' / mod)
        note = part / 'Mods' / mod / 'Mod.toml'
        text = note.read_text(encoding='utf-8')
        archive = re.search(r"^source = '(.*)'", text, re.M)
        text = re.sub(r'^(source|notes) = .*\n', '', text, flags=re.M)
        file = source / 'Downloads' / Path(archive[1]).name if archive else None
        if file and file.is_file() and file.stat().st_size < LARGEST:
            for one in (file, file.with_name(file.name + '.meta')):
                if one.is_file():
                    shutil.copy2(one, part / 'Downloads')
            text = text.replace('\ninstalled = ', f"\nsource = 'DOWNLOADS\\{file.name}'\ninstalled = ", 1)
        else:
            print('no download:', mod)
        note.write_text(text, encoding='utf-8', newline='\n')
        if mod in NOT_INSTALLED:
            shutil.rmtree(note.parent)
    part.rename(SET)


def prepared() -> Path:
    """A library made anew from the copy; its user data."""
    shutil.rmtree(OUT, ignore_errors=True)
    setup = made_library(OUT, GAME, 1091500, INSTALL, LIBRARY)
    for folder in ('Mods', 'Downloads'):
        shutil.copytree(SET / folder, setup / folder, dirs_exist_ok=True)
    for note in (setup / 'Mods').glob('*/Mod.toml'):
        note.write_text(note.read_text(encoding='utf-8').replace('DOWNLOADS\\', f'{setup}\\Downloads\\'), encoding='utf-8', newline='\n')
    for mod, (version, what, files) in MADE_UP.items():
        for path, text in files.items():
            file = setup / 'Mods' / mod / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(text, encoding='utf-8', newline='\n')
        (setup / 'Mods' / mod / 'Mod.toml').write_text(
            f'version = "{version}"\nauthor = "Example"\ndescription = "{what}"\ninstalled = 2026-12-20T18:00:00Z\n', encoding='utf-8', newline='\n')
    entries = []
    for group, mods in ORDER.items():
        entries += [f'[[entry]]\nseparator = "{group}"\n'] + [f'[[entry]]\nmod = "{m}"\nenabled = true\n' for m in mods]
    (setup / 'Profiles/Default/Load order.toml').write_text('\n'.join(entries), encoding='utf-8', newline='\n')
    state = OUT / 'user/User/State.toml'
    version = json.loads((ROOT / 'package.json').read_text(encoding='utf-8'))['version']
    text = re.sub('last-version = .*', f'last-version = "{version}"', state.read_text(encoding='utf-8'))
    state.write_text(f'page-names-offered = ["{LIBRARY}/{GAME}"]\n{text}', encoding='utf-8')  # (no offer over the list)
    return OUT / 'user'


def pictures(stroma: Live) -> None:
    page, game = stroma.page, f'{LIBRARY}/{GAME}'
    page.send('Emulation.setDeviceMetricsOverride', width=1600, height=900, deviceScaleFactor=1, mobile=False)

    def until(expression: str, seconds: float = 20):
        end = time.time() + seconds
        while not (found := page.js(expression)):
            if time.time() > end:
                page.capture().save(OUT / 'failed.png')
                raise SystemExit(f'not there (failed.png): {expression[:120]}')
            time.sleep(0.1)
        return found

    def at(element: str) -> list[float]:
        if asked := page.js("document.querySelector('.monaco-dialog-box')?.innerText"):
            page.capture().save(OUT / 'failed.png')
            raise SystemExit(f'a question is in the way (failed.png): {asked[:80]}')
        page.js(f"{element}?.scrollIntoView({{ block: 'nearest' }})")
        return until(f"(e => {{ if (!e) return null; const r = e.getBoundingClientRect(); return r.width && [r.x + Math.min(r.width / 2, 150), r.y + Math.min(r.height / 2, 20)]; }})({element})")

    def twice(element: str) -> None:
        x, y = at(element)
        for count in (1, 2):
            for kind in ('mousePressed', 'mouseReleased'):
                page.send('Input.dispatchMouseEvent', type=kind, x=x, y=y, button='left', buttons=1 if kind == 'mousePressed' else 0, clickCount=count)
        time.sleep(1)

    def view(name: str) -> None:
        button = f"document.querySelector('[data-part=activity] [data-view-id={name}]')"
        if page.js(f"{button}.ariaSelected") != 'true':
            page.click(*at(button), settle=1)

    def wide(part: str, to: float) -> None:
        """The side bar's or the page's width, by dragging its edge."""
        edge = page.js(f"(r => [r.left, r.right, r.top + r.height / 2])(document.querySelector('[data-part={part}]').getBoundingClientRect())")
        x, aim = (edge[1], edge[0] + to) if part == 'sidebar' else (edge[0], edge[1] - to)
        page.drag([(x, edge[2]), ((x + aim) / 2, edge[2]), (aim, edge[2])])

    def snap(name: str) -> None:
        page.move(700, 3, 0.8)
        true_colours(page.capture()).save(OUT / f'{name}.png')
        print('saved', name, flush=True)

    mod = lambda name: f"[...document.querySelectorAll('main [role=treeitem]')].find(e => e.dataset.name === {json.dumps(name)} && !e.closest('.sticky'))"  # noqa: E731
    tab = lambda name: f"[...document.querySelectorAll('.mod-view .navbar *')].find(e => !e.children.length && e.textContent.trim().toLowerCase() === {json.dumps(name)})"  # noqa: E731
    until("!!document.querySelector('main [role=treeitem][data-name]')", 40)
    if [g['id'] for g in stroma.ask('games')] != [game]:
        raise SystemExit('another library than the pictures\' own is open: nothing was clicked')
    rain = dict(game=game, name='Better Rain')
    tweaks = 'r6\\tweaks\\BetterRain\\'  # (as the window itself names it: the letters go by the exact path)
    was = stroma.ask('mod_text', path=tweaks + 'rain.yaml', **rain)
    stroma.ask('save_mod_text', path=tweaks + 'rain.yaml', text=was['text'].replace('1.4', '1.8'), encoding=was.get('encoding'), stamp=was.get('stamp'), **rain)
    stroma.ask('new_mod_file', path=tweaks + 'my changes.yaml', folder=False, **rain)
    stroma.ask('rename_mod_file', path=tweaks + 'thunder.yaml', to='storm.yaml', **rain)
    page.js('location.reload()')
    time.sleep(3)
    page.js(CLEAN)
    twisty = mod('Frameworks')
    page.click(*at(twisty), settle=0.8)

    view('mods')
    twice(mod('Better Rain'))
    until("!!document.querySelector('.mod-view h1')")
    page.click(*at(tab('files')), settle=1.5)
    snap('mod-window')

    file = "[...document.querySelectorAll('.mod-view [role=treeitem]')].find(e => e.innerText.includes('weather.ini'))"
    twice(file)
    until("!!document.querySelector('main .monaco-editor .view-line')")
    time.sleep(1.5)
    snap('text-files')
    page.keys('Ctrl+w', 1)

    view('conflicts')
    wide('sidebar', 400)
    until(f'{ROWS}.length')
    page.click(*at(f"{ROWS}.find(e => e.ariaLevel === '3' && e.innerText.includes('weather.ini'))"), settle=1.5)
    snap('conflicts')

    view('downloads')
    until(f"{ROWS}.some(e => e.innerText.includes('ArchiveXL'))")
    time.sleep(8)  # (its pictures and versions come from Nexus Mods)
    twice(f"{ROWS}.find(e => e.innerText.trim().startsWith('ArchiveXL'))")
    time.sleep(6)
    snap('downloads')


def main() -> None:
    if len(sys.argv) < 2 or not (SET.is_dir() or len(sys.argv) > 2):
        sys.exit(__doc__)
    on_hidden_desktop(110)
    if not SET.is_dir():
        collected(Path(sys.argv[2]))
    stroma = Live(Path(sys.argv[1]), prepared())
    try:
        pictures(stroma)
    finally:
        print(stroma.close())


if __name__ == '__main__':
    main()
