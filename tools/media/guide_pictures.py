"""Takes the guide's and the README's pictures: the real Stroma with real mods, on a desktop nobody sees.

    python tools/media/guide_pictures.py <Stroma.exe> <the mods folder of a Mod Organizer 2 setup> <Skyrim's folder> [picture ...]

Without names it takes all of them. They go into `testing/runs/guide/pictures`: look at each, nothing private may be in them, then it takes its
place in `guide/.gitbook/assets` (docs/GUIDE-MEDIA.md). The mods are `real_app.py`'s and a few more that the pictures tell about. Skyrim is a
copy of its plugins in a Steam of the pictures' own, as the version those mods are made for; the covers come from this PC's Steam.
"""
import os
import re
import shutil
import struct
import sys
import time
import winreg
from pathlib import Path

from real_app import GAME, ID, LIBRARY, ORDER, SKYLAND, STEAM_APP, Film, Window, about, copied, grown, installed, library, listed, named, noted
from live import RUNS, Live, made_steam, on_hidden_desktop

OUT = RUNS / 'guide'
PICTURES, STEAM = OUT / 'pictures', OUT / 'steam'
HUD, BRUMA, ASSETS = 'TrueHUD - HUD Additions', 'Beyond Skyrim - Bruma SE', 'Beyond Skyrim - Assets'
MOONS, RUDY = 'Moons And Stars - Sky Overhaul SKSE', 'Rudy ENB Obsidian Weathers - Required Files'
BODYSLIDE, BUILT = 'BodySlide and Outfit Studio', 'BodySlide Output'
NEW = ['JS Instruments of Skyrim SE', 'JS Knapsacks SE', 'JS Shrines of the Divines SE']
MODS = ORDER | {
    'Light & Weather': ['Lux Orbis', 'Lux', 'Lux - Via', 'Obsidian Weathers and Seasons', 'Embers XD - CS', MOONS, RUDY],
    'New Lands & Friends': [ASSETS, *ORDER['New Lands & Friends']],
    'Tools': [BODYSLIDE],
    'New': NEW,
}
# A second setup of the same mods, to compare the first with.
TEST = MODS | {
    'Interface': ['SkyUI', HUD],
    'Clutter': ['Ruins Clutter Improved SE', SKYLAND, 'Static Mesh Improvement Mod', "Rally's Barrels", "Rally's SMIM Chests", NEW[2]],
    'New': [],
}
WAITING = ['Immersive Sounds - Compendium', 'Mysticism - A Magic Overhaul']  # (downloaded, not installed; the first is opened)
PRESETS = {25489: 745757, 98353: 590495, 87376: 483682}  # (for ReShade: BTS, Skyward and Dareni's, each mod's page and its file there)
# The tools that are mods: their page on Nexus Mods, their version and their programs.
TOOL_MODS = {'SSEEdit': (164, '4.1.5f', ['SSEEdit.exe', 'SSEEditQuickAutoClean.exe']), 'DynDOLOD': (68518, '3.00', ['TexGenx64.exe', 'DynDOLODx64.exe'])}
TOOLS = rf"""
[[tool]]
name = "SSEEdit"
exe = 'Mods\SSEEdit\SSEEdit.exe'
arguments = '-sse -D:"%GAME%\Data"'

[[tool]]
name = "SSEEdit Quick Auto Clean"
exe = 'Mods\SSEEdit\SSEEditQuickAutoClean.exe'
arguments = '-sse -D:"%GAME%\Data"'

[[tool]]
name = "TexGen"
exe = 'Mods\DynDOLOD\TexGenx64.exe'
arguments = '-sse'

[[tool]]
name = "DynDOLOD"
exe = 'Mods\DynDOLOD\DynDOLODx64.exe'
arguments = '-sse'

[[tool]]
name = "BodySlide"
exe = 'Mods\{BODYSLIDE}\Data\CalienteTools\BodySlide\BodySlide x64.exe'
output = "{BUILT}"
"""
MAIN, SECOND = f'profile:{ID}|Main', f'profile:{ID}|Test'
# What the pictures' own Steam has: each game's folder, its number there, its program, and how many hours ago it was played.
GAMES = {
    GAME: (STEAM_APP, 'SkyrimSE.exe', 3),
    'Cyberpunk 2077': (1091500, 'bin/x64/Cyberpunk2077.exe', 50),
    'The Witcher 3': (292030, 'bin/x64/witcher3.exe', 220),
    'Crimson Desert': (3321460, 'bin64/CrimsonDesert.exe', 400),
    'Hogwarts Legacy': (990080, 'Phoenix/Binaries/Win64/HogwartsLegacy.exe', 0),
    'The Witcher': (20900, 'System/witcher.exe', 0),
    'The Witcher 2': (20920, 'bin/witcher2.exe', 0),
}
# The mods of the other games on Home, which counts them.
OTHERS = {
    'Cyberpunk 2077': ['Cyber Engine Tweaks', 'RED4ext', 'redscript', 'ArchiveXL', 'TweakXL', 'Codeware', 'Input Loader', 'Mod Settings',
                       'Native Settings UI', 'Equipment-EX', 'Virtual Atelier', 'Metro System', 'Better Vehicle Handling', 'Virtual Car Dealer'],
    'The Witcher 3': ['Unification Patch', 'HD Reworked Project NextGen Edition', 'Fast Travel from Anywhere', 'Auto Apply Oils', 'Friendly HUD',
                      'Preparations', 'Indestructible Items', 'Over 9000 - Weight limit mod', 'Increased Creature Loot'],
    'Crimson Desert': ['Outfit Manager', 'Mouse & Window Fixes'],
}


# --- What the pictures show

def older(exe: bytes, *version: int) -> bytes:
    """A program that says it is another version."""
    at = exe.index(b'\xbd\x04\xef\xfe') + 8  # (VS_FIXEDFILEINFO: the file's version, then the product's)
    a, b, c, d = version
    return exe[:at] + struct.pack('<2I', a << 16 | b, c << 16 | d) * 2 + exe[at + 16:]


def steam(game: Path) -> None:
    """The Steam the pictures are taken with: its games are empty but for Skyrim, and have their covers."""
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\Valve\Steam') as key:
        art = Path(winreg.QueryValueEx(key, 'SteamPath')[0]) / 'appcache/librarycache'
    for name, (app, exe, hours) in GAMES.items():
        made_steam(STEAM, name, app, exe)
        shutil.copytree(art / str(app), STEAM / 'appcache/librarycache' / str(app))
        if hours:
            manifest = STEAM / f'steamapps/appmanifest_{app}.acf'
            manifest.write_text(manifest.read_text(encoding='utf-8').replace('"buildid"', f'"LastPlayed" "{int(time.time()) - hours * 3600}" "buildid"'),
                                encoding='utf-8')
    there, manifest = STEAM / 'steamapps/common' / GAME, STEAM / f'steamapps/appmanifest_{STEAM_APP}.acf'
    (there / 'SkyrimSE.exe').write_bytes(older((game / 'SkyrimSE.exe').read_bytes(), 1, 6, 1170, 0))
    manifest.write_text(manifest.read_text(encoding='utf-8').replace('"buildid" "1"', '"buildid" "13253505"'), encoding='utf-8')
    shutil.copyfile(game / 'Skyrim.ccc', there / 'Skyrim.ccc')
    for plugin in (game / 'Data').glob('*.es[mlp]'):
        copied(plugin, there / 'Data' / plugin.name)


def profile(setup: Path, name: str, groups: dict[str, list[str]], off: tuple[str, ...] = (), plugins: str = '') -> None:
    (setup / 'Profiles' / name).mkdir(parents=True, exist_ok=True)
    entries = []
    for group, inside in groups.items():
        entries += [f'[[entry]]\nseparator = "{group}"\n'] * bool(inside)
        entries += [f'[[entry]]\nmod = "{mod}"\nenabled = {str(mod not in off).lower()}\n' for mod in inside]
    (setup / 'Profiles' / name / 'Load order.toml').write_text('\n'.join(entries) + plugins, encoding='utf-8', newline='\n')


def tools_in(setup: Path) -> None:
    """The tools, of which only their programs' names show, and a mod that one of them made."""
    known = about([page for page, _, _ in TOOL_MODS.values()])
    for name, (page, version, programs) in TOOL_MODS.items():
        folder = setup / 'Mods' / name
        folder.mkdir()
        for program in programs:
            (folder / program).touch()
        noted(folder, page, version, known[page], 30, tool='own')
    (setup / 'Mods' / BUILT / 'Data/meshes/armor/iron/f').mkdir(parents=True)
    for file in ('cuirassheavy_0.nif', 'cuirassheavy_1.nif'):
        (setup / 'Mods' / BUILT / 'Data/meshes/armor/iron/f' / file).touch()
    (setup / 'Mods' / BUILT / 'Mod.toml').write_text('[made-with]\nmade-by = "BodySlide"\nmods = {}\n', encoding='utf-8', newline='\n')
    (setup / 'Tools.toml').write_text(TOOLS, encoding='utf-8', newline='\n')


def downloads_in(setup: Path, mods: Path) -> None:
    """Every mod's archive, all but one without what is in it: its name, its size, and the note of which file on Nexus Mods it is. (The mods don't say that
    they came from them: Stroma would read all of it to find out which file each is.)"""
    chosen = re.search(r'(?m)^download_directory=(.*)', (mods.parent / 'ModOrganizer.ini').read_text(encoding='utf-8', errors='replace'))
    downloads = Path(chosen[1].strip()) if chosen else mods.parent / 'downloads'
    for day, name in enumerate([mod for group in MODS.values() for mod in group] + WAITING):
        about_it = (mods / name / 'meta.ini').read_text(encoding='utf-8', errors='replace')
        archive = downloads / re.search(r'(?mi)^installationFile=(.*)', about_it)[1].strip()
        if not archive.is_file():  # (the setup was made with another of its files)
            page = re.search(r'(?mi)^modid=(\d+)', about_it)[1]
            archive = next(file for file in downloads.glob(f'*-{page}-*') if file.suffix != '.meta')
        there, notes = setup / 'Downloads' / archive.name, archive.with_name(f'{archive.name}.meta').read_text(encoding='utf-8')
        if name == WAITING[0]:
            shutil.copyfile(archive, there)
        else:
            with there.open('wb') as file:
                grown(file, archive.stat().st_size)
        os.utime(there, (installed(day).timestamp(),) * 2)
        page, number = (int(re.search(rf'(?mi)^{key}=(\d+)', notes)[1]) for key in ('modID', 'fileID'))
        there.with_name(f'{there.name}.meta').write_text(f'[General]\nmodID={page}\nfileID={number}\n', encoding='utf-8', newline='\n')


def others_in(games: Path) -> None:
    """The library's other games. The made-up Steam's folder of Cyberpunk 2077 may get Stroma's DLL: that one loads its mods outside Stroma too."""
    for name, mods in OTHERS.items():
        setup = games / name
        for folder in ('Game Output', 'Generated', 'Downloads', *(f'Mods/{mod}' for mod in mods)):
            (setup / folder).mkdir(parents=True)
        profile(setup, 'Main', {'Mods': mods})
        (setup / 'Game.toml').write_text(f'store = "steam"\napp-id = {GAMES[name][0]}\nprofile = "Main"\n'
                                         f'mods-outside-stroma = {str(name.startswith("Cyber")).lower()}\n', encoding='utf-8', newline='\n')
        with (OUT / 'user/User/Games.toml').open('a', encoding='utf-8', newline='\n') as known:
            known.write(f"[games.\"{LIBRARY}/{name}\"]\ninstall = '{STEAM / 'steamapps/common' / name}'\n")


def prepare(mods: Path, game: Path) -> None:
    setup = library(OUT, mods, game, MODS, anew=(HUD,), install=STEAM / 'steamapps/common' / GAME)
    steam(game)
    PICTURES.mkdir()
    tools_in(setup)
    downloads_in(setup, mods)
    others_in(setup.parent)
    plugins = re.search(r'\n\[\[plugin]].*', (setup / 'Profiles/Default/Load order.toml').read_text(encoding='utf-8'), re.S)[0]
    shutil.rmtree(setup / 'Profiles/Default')
    made = {'Tools': [*TOOL_MODS, BODYSLIDE, BUILT]}
    profile(setup, 'Main', MODS | made, (ASSETS,), plugins)
    profile(setup, 'Test', TEST | made, (ASSETS, 'Wyrmstooth'), plugins)
    for file in (setup / 'Game.toml', OUT / 'user/User/State.toml'):
        file.write_text(re.sub(r'(?<=[|"])Default(?=")', 'Main', file.read_text(encoding='utf-8')), encoding='utf-8', newline='\n')


# --- The pictures, each from the same start

SIDE, PAGE, MENU = '[data-part=sidebar] [role=treeitem]', '.mod-view [role=treeitem]', '[role=menu] [role^=menuitem]'


# (neither the line for a first conflict nor what Nexus Mods lets this account ask)
SETTLED = {'tabs': [MAIN], 'active_tab': MAIN, 'explained': ['launch', 'conflict-order'], 'status_bar': {'hidden-items': ['nexus-api']}}


def ready(window: Window, **state) -> None:
    window.opened(**SETTLED | state)
    window.settled()


def mod_list(window: Window) -> None:
    ready(window)
    window.saved(PICTURES / 'mod-list.webp')


def conflicts(window: Window) -> None:
    ready(window, side_bar_visible=True, side_bar_view='conflicts', side_bar_width=380)
    window.click(listed(SKYLAND), right=True, settle=0.5)
    window.click(named('Show Conflicts', MENU), settle=1.5)
    window.click(listed(SKYLAND))
    window.on_top(listed('Interface'), 6)
    window.saved(PICTURES / 'conflicts.webp')


def compare(window: Window) -> None:
    ready(window, side_bar_visible=True, side_bar_view='conflicts', side_bar_width=380)
    window.click(listed(RUDY), right=True, settle=0.5)
    window.click(named('Show Conflicts', MENU), settle=1.5)
    window.click(named('po3_MoonMod.ini', SIDE), right=True, settle=0.5)
    window.click(named('Compare with', MENU), settle=2)
    window.saved(PICTURES / 'compare.webp')


HUD_SETTINGS = r'Data\SKSE\Plugins\TrueHUD\TrueHUD_base.ini'


def hud_files(window: Window) -> None:
    """TrueHUD's page with its files: one that was changed, one that was added."""
    ask, the_mod = window.stroma.ask, {'game': ID, 'profile': 'Main', 'name': HUD}
    settings = ask('mod_text', **the_mod, path=HUD_SETTINGS)
    giants = 'Race = Skyrim.esm:0x0131F9'
    if f'; {giants}' in settings['text']:
        ask('save_mod_text', **the_mod, path=HUD_SETTINGS, text=settings['text'].replace(f'; {giants}', giants),
            encoding=settings['encoding'], stamp=settings['stamp'])
        ask('new_mod_file', **the_mod, path=HUD_SETTINGS.replace('TrueHUD_base', 'My bosses'), folder=False)
    ready(window, secondary_side_bar={'visible': True, 'width': 430})
    window.twice(listed(HUD))
    window.click(window.tab_of_page('Files'), settle=1.5)
    for folder in ('Interface', 'MCM', 'Scripts'):
        window.click(named(folder, PAGE), settle=0.4)


def mod_window(window: Window) -> None:
    hud_files(window)
    window.click(named('TrueHUD_base.ini', PAGE))
    window.saved(PICTURES / 'mod-window.webp')


def text_files(window: Window) -> None:
    hud_files(window)
    window.twice(named('TrueHUD_base.ini', PAGE))
    window.until("!!document.querySelector('main .monaco-editor .view-line')")
    time.sleep(1)
    window.saved(PICTURES / 'text-files.webp')


def tools(window: Window) -> None:
    ready(window, side_bar_visible=True, side_bar_view='tools', side_bar_width=380)
    window.click(named('BodySlide', SIDE), right=True, settle=0.5)
    window.saved(PICTURES / 'tools.webp')


def plugins(window: Window) -> None:
    ready(window, side_bar_visible=True, side_bar_view='plugins', side_bar_width=430)
    window.on_top(named('Lux - Resources.esp', SIDE))
    window.click(named('BSHeartland.esm', SIDE), right=True, settle=0.5)
    window.saved(PICTURES / 'plugins.webp')


def downloads(window: Window) -> None:
    ready(window, side_bar_visible=True, side_bar_view='downloads', side_bar_width=380)
    window.until("[...document.querySelectorAll('[data-part=sidebar] img')].filter(i => i.complete && i.naturalWidth).length > 5")
    window.saved(PICTURES / 'downloads.webp')


def installer(window: Window) -> None:
    ready(window, side_bar_visible=True, side_bar_view='downloads', side_bar_width=380)
    window.click("[...document.querySelectorAll('[data-part=sidebar] button')].find(b => b.textContent.trim() === 'Install')")
    window.until("!!document.querySelector('.choices .choice')", 60)
    for _ in range(2):  # (its first step has one choice, its third is about bows)
        window.click(named('Next', 'button'))
    window.until("[...document.querySelectorAll('.shown img')].some(i => i.complete && i.naturalWidth)")
    window.saved(PICTURES / 'installer.webp')
    window.page.keys('Escape', 0.8)
    window.click(named('Stop Installing', 'button'))


def nexus_mods(window: Window) -> None:
    ready(window)
    window.page.keys('Ctrl+Shift+N', 2)
    window.click("document.querySelector('main input')")
    window.page.send('Input.insertText', text='skyland')
    time.sleep(1)
    window.until("[...document.querySelectorAll('main img')].filter(i => i.complete && i.naturalWidth).length > 7")
    time.sleep(1.5)
    window.saved(PICTURES / 'nexus-mods.webp')


def collections(window: Window) -> None:
    ready(window, side_bar_visible=True, side_bar_view='collections', side_bar_width=300)
    window.click("document.querySelector('[data-part=sidebar] input')")
    window.page.send('Input.insertText', text='essential mods')
    time.sleep(2)
    window.twice(named('Essential Mods for Skyrim', f'{SIDE}, [data-part=sidebar] [role=option]'))
    window.until("[...document.querySelectorAll('main img')].some(i => i.complete && i.naturalWidth)")
    time.sleep(1)
    window.on_top("document.querySelector('main h1')", 10)
    window.saved(PICTURES / 'collections.webp')


def home(window: Window) -> None:
    window.opened(**SETTLED | {'tabs': ['home', MAIN], 'active_tab': 'home'})
    time.sleep(2)
    window.saved(PICTURES / 'home.webp')


def command(window: Window, name: str) -> None:
    window.page.keys('Ctrl+Shift+P', 0.6)
    window.page.send('Input.insertText', text=name)
    time.sleep(0.5)
    window.page.keys('Enter', 0.8)


# A PC with five of the games, on which nothing was set up yet: no other mod manager's setup is found, and Stroma has none of them.
NEW_HERE = """Object.assign(window.answers, { other_setups: () => [], game_candidates: games => games.filter(game => !/Witcher( 2)?$/.test(game.name))
    .map(game => ({ ...game, managed: false })) }); 0"""


def first_start(window: Window) -> None:
    ready(window)
    window.page.js(NEW_HERE)
    command(window, 'Help: Get Started')
    window.until("[...document.querySelectorAll('.first-start .cover img')].filter(i => i.complete && i.naturalWidth).length > 4")
    window.saved(PICTURES / 'first-start.webp')


def compare_profiles(window: Window) -> None:
    ready(window)
    command(window, 'Compare Profiles...')
    for _ in range(2):  # (the left one, then the right one)
        window.page.keys('Enter', 0.8)
    time.sleep(1)
    window.saved(PICTURES / 'compare-profiles.webp')


def reshade(window: Window) -> None:
    """ReShade with three presets: Stroma gets and installs all of it, as it does for a user."""
    here, told = {'game': ID, 'profile': 'Main'}, {'progress': '__CHANNEL__:0'}
    window.asked('install_reshade', **here, build='standard', hideBanner=True, above=None)
    for page, file in PRESETS.items():
        archive = window.asked('download_nxm', game=ID, link=f'nxm://skyrimspecialedition/mods/{page}/files/{file}', **told)
        window.asked('install_mods', **here, files=[archive], replace=None, answers=None, place=None, task='picture', **told)
    ready(window, secondary_side_bar={'visible': True, 'width': 430}, mod_list={'folded': {MAIN: [group for group in MODS if group != 'New']}})
    window.twice(listed('ReShade'))
    window.click(window.tab_of_page('ReShade'))
    window.until("!!document.querySelector('.reshade [role=treeitem]')", 60)
    window.saved(PICTURES / 'reshade.webp')


def theme_designer(window: Window) -> None:
    ready(window)
    command(window, 'Preferences: Open Theme Designer')
    window.click("document.querySelector('.theme-designer .primary')", settle=1.5)
    window.saved(PICTURES / 'theme-designer.webp')


# --- The films: what shows at the end shows at the start, so that they go round

def order(window: Window) -> None:
    others = [group for group in MODS if group not in ('Clutter', 'New')]
    ready(window, mod_list={'folded': {MAIN: others}})
    window.on_top(listed('Clutter'), 6)
    was = window.box(listed(NEW[0]))[1]
    film = Film(window)
    film.at(760, 300)
    film.taken(600)
    for place, name in enumerate(NEW):
        film.on(listed(name), 600 if not place else 240)
        film.click(200, ctrl=place > 0)
    film.press()
    x, y, width, height = window.box(listed("Rally's SMIM Chests"))
    film.to(x + 200, y + height * 0.9, 900)
    film.taken(500)
    film.let_go()
    for done in ('> 20', '< 2'):  # (they are in the other group, then back in their own)
        window.until(f"Math.abs({listed(NEW[0])}?.getBoundingClientRect().y - {was}) {done}")
        time.sleep(0.6)
        film.taken(1500)
        if done == '> 20':
            window.page.keys('Ctrl+z', 0)
    film.saved(PICTURES / 'order.webp')


def views(window: Window) -> None:
    ready(window)
    film = Film(window)
    film.at(760, 300)
    film.taken(900)
    for name in ('View as List with Icons', 'View as Grid', 'View as List'):
        film.on("document.querySelector('.list-view-button')", 500)
        film.click(350)
        film.on(named(name, MENU), 300)
        film.press()
        film.let_go()
        time.sleep(1)
        film.taken(1500)
    film.saved(PICTURES / 'views.webp')


def themes(window: Window) -> None:
    ready(window)
    window.page.move(700, 3, 0.8)
    film = Film(window)
    film.taken(700)
    film.keys('Ctrl+k', 'Ctrl+t', milliseconds=900)
    for key, milliseconds in (('Up', 1100), ('Down', 300), ('Down', 1100), ('Down', 1100), ('Escape', 300)):
        film.keys(key, milliseconds=milliseconds)
    film.saved(PICTURES / 'themes.webp')


def split(window: Window) -> None:
    ready(window, tabs=[MAIN, SECOND])
    film = Film(window)
    film.at(400, 300)
    film.taken(700)
    film.on("[...document.querySelectorAll('main [role=tab]')][1]", 500, 0.4)
    film.press()
    time.sleep(0.5)
    window.settled()  # (the profile that came to the front has loaded)
    film.to(985, 320, 1000)
    film.taken(600)
    film.let_go()
    time.sleep(1.5)
    film.taken(2000)
    film.saved(PICTURES / 'split.webp')


def layout(window: Window) -> None:
    ready(window, side_bar_visible=True, side_bar_view='mods', side_bar_width=240, secondary_side_bar={'visible': True, 'width': 300})
    window.twice(listed(SKYLAND))
    window.page.move(700, 3, 0.8)
    film = Film(window)
    film.at(480, 250)
    film.taken(900)
    film.on("document.querySelector('[data-part=secondary] [role=tab]')", 700)
    film.press()
    x, y, width, height = window.box("document.querySelector('[data-part=sidebar] .panes')")
    film.to(x + width / 2, y + height * 0.6, 1100)
    film.taken(700)
    film.let_go()
    time.sleep(1.5)
    film.taken(2500)
    film.saved(PICTURES / 'layout.webp')


SCENES = {'mod-list': mod_list, 'conflicts': conflicts, 'compare': compare, 'mod-window': mod_window, 'text-files': text_files, 'tools': tools,
          'plugins': plugins, 'downloads': downloads, 'installer': installer, 'nexus-mods': nexus_mods, 'collections': collections, 'home': home, 'first-start': first_start,
          'compare-profiles': compare_profiles, 'order': order, 'views': views, 'themes': themes, 'split': split, 'layout': layout,
          'reshade': reshade, 'theme-designer': theme_designer}  # (the last two add something that the others would show)


def main() -> None:
    wanted = sys.argv[4:] or list(SCENES)
    if len(sys.argv) < 4 or not set(wanted) <= set(SCENES):
        sys.exit(f'{__doc__}\nThe pictures: {", ".join(SCENES)}')
    on_hidden_desktop(150 + 15 * len(wanted), before=lambda: prepare(Path(sys.argv[2]), Path(sys.argv[3])))
    # (this PC's Mod Organizer 2 and Vortex aren't theirs)
    hidden = {name: str(OUT / 'user/AppData' / name) for name in ('LOCALAPPDATA', 'APPDATA')}
    for folder in hidden.values():
        Path(folder).mkdir(parents=True)
    stroma = Live(Path(sys.argv[1]), OUT / 'user', STROMA_STEAM=str(STEAM), **hidden)
    try:
        window = Window(stroma, OUT)
        window.sized(1020, 600)
        window.started()
        # (which mods have an update takes Nexus Mods up to a minute: asked now, it shows at once in each picture)
        window.asked('download_updates', game=ID, fresh=False)
        for name in wanted:
            begun = time.time()
            SCENES[name](window)
            print(f'{name}: {time.time() - begun:.1f} s', flush=True)
    finally:
        print(stroma.close())


if __name__ == '__main__':
    main()
