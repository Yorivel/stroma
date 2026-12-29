"""Skyrim's tools one after another through Stroma, then again after the mods they work with changed (#116), on a desktop
nobody sees.

    python tools/live/toolchain.py [Stroma.exe] [all]      # without: the release build

Works on the test setup `testing/data/skytools`: of Pandora, BodySlide, TexGen and DynDOLOD those run whose mod isn't up to date
(all with `all`), each into its mod, and none of these is marked then. Then an animation list, a body preset and a roof's texture change: exactly the mods made with them are
marked, and "Run ... Again" in their menu brings each up to date, with other results. The changed files are put back at the
end, so these mods are marked again afterwards. Ends with 1 when something is another way.
"""
import ctypes
import json
import re
import shutil
import struct
import sys
import time
from pathlib import Path

import win32gui

from live import DATA, HIDDEN, ROOT, RUNS, Live, Standstill, compared, fingerprint, on_hidden_desktop, picture, running, windows

NAME = 'Skyrim Special Edition'
SETUP, TO = DATA / 'skytools', RUNS / 'toolchain'
MODS = SETUP / 'lib' / NAME / 'Mods'
BODY, SKELETON = "Caliente's Beautiful Bodies Enhancer -CBBE-", 'XP32 Maximum Skeleton Special Extended - XPMSSE'
PRESETS = MODS / BODY / 'Data/CalienteTools/BodySlide/SliderPresets/CBBE.xml'
ANIMATIONS = MODS / SKELETON / 'Data/meshes/actors/character/animations/XPMSE/FNIS_XPMSE_List.txt'
ORDER = SETUP / 'lib' / NAME / 'Profiles/Default/Load order.toml'
ROOF = 'Stroma Red Roof'
#: Each tool: its program, the arguments that make it run by itself, the buttons to press by their window, how long it may take.
TOOLS = {
    'Pandora': ('Pandora Behaviour Engine+.exe', '--tesv:"%GAME%" --auto_run --auto_close', {}, 240),
    'BodySlide': ('BodySlide.exe', '--groupbuild "CBBE Vanilla Outfits" --preset "CBBE Curvy" --trimorphs',
                  {'Setup': 'Choose Game', 'Choose output set': 'OK'}, 240),
    'TexGen': ('TexGenx64.exe', '-sse', {'TexGen Options': 'Start'}, 600),
    'DynDOLOD': ('DynDOLODx64.exe', '-sse', {'DynDOLOD Wizard': 'Low'}, 1500),
}
#: Those whose finished folder becomes a mod by a button of Stroma's message.
TAKEN = ('TexGen', 'DynDOLOD')
wrong = []


def check(what: str, good, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({shown})', flush=True)
    if not good:
        wrong.append(what)


def output(tool: str) -> Path:
    return MODS / f'{tool} Output'


def red_texture(size: int = 256) -> bytes:
    """An uncompressed .dds, all red."""
    header = struct.pack('<4s7I44x', b'DDS ', 124, 0x100F, size, size, size * 4, 0, 1)
    header += struct.pack('<2I4s5I', 32, 0x41, b'\0' * 4, 32, 0xFF0000, 0xFF00, 0xFF, 0xFF000000)
    return header + struct.pack('<5I', 0x1000, 0, 0, 0, 0) + b'\x10\x10\xd0\xff' * (size * size)


def parts(window: int) -> list[tuple[int, str]]:
    """The visible parts of a window, each with its text (one that doesn't answer has none)."""
    found = []

    def each(part, _):
        if win32gui.IsWindowVisible(part):
            text, done = ctypes.create_unicode_buffer(4000), ctypes.c_size_t()
            ctypes.windll.user32.SendMessageTimeoutW(part, 0x0D, 4000, text, 2, 500, ctypes.byref(done))
            found.append((part, text.value.replace('&', '')))
        return True

    try:
        win32gui.EnumChildWindows(window, each, None)
    except win32gui.error:
        pass  # (it closed meanwhile)
    return found


class Chain:
    def __init__(self, stroma: Live):
        self.stroma, self.page = stroma, stroma.page
        self.page._socket().settimeout(500)
        game = stroma.ask('games')[0]
        assert 'skytools' in game['library'], game
        self.game, self.pictures = game['id'], 0

    def look(self, name: str) -> None:
        self.pictures += 1
        self.page.capture().save(TO / f'{self.pictures:02}-{name}.png')

    def read_again(self) -> None:
        """The window from the start, as after opening Stroma: it reads what changed on the disk."""
        self.page.js('location.reload()')
        time.sleep(6)
        # (the first start of another version has the release notes in front)
        self.page.click(*self.place(f"[...document.querySelectorAll('[role=tab]')].find(e => e.textContent.includes({json.dumps(NAME)}))"))
        time.sleep(1)
        assert self.place(self.row(output('Pandora').name)), 'the mod list is not in front'

    def outdated(self) -> dict[str, dict]:
        found = self.stroma.ask('conflicts', game=self.game, profile='Default')['outdated']
        return {one['tool']: {what: one[what] for what in ('changed', 'new', 'gone')} for one in found}

    def row(self, mod: str) -> str:
        return ("[...document.querySelectorAll('main [role=treeitem], main [role=row]')]"
                f'.find(e => e.getClientRects().length && e.innerText.trim().startsWith({json.dumps(mod)}))')

    def place(self, element: str) -> list[float] | None:
        return self.page.js(f"(() => {{ const e = {element}; if (!e) return null; e.scrollIntoView({{block: 'center'}});"
                            'const r = e.getBoundingClientRect(); return [r.x + Math.min(r.width / 2, 90), r.y + r.height / 2]; })()')

    def is_marked(self, tool: str) -> bool:
        return bool(self.page.js(f"({self.row(output(tool).name)})?.outerHTML.includes('may be outdated') ?? false"))

    def told(self) -> str:
        return self.page.js("[...document.querySelectorAll('.notification-list-item')]"
                            ".map(e => e.innerText.replace(/\\s+/g, ' ')).join(' || ')")

    def run(self, tool: str, by_menu: bool) -> None:
        """Runs the tool to its end, and makes what it made a mod where Stroma offers that."""
        program, _, buttons, seconds = TOOLS[tool]
        if by_menu:
            self.page.click(*self.place(self.row(output(tool).name)), right=True)
            time.sleep(0.6)
            label = f'Run {tool} Again'
            entry = self.place(f"[...document.querySelectorAll('[role=menuitem]')].find(e => e.innerText.startsWith({json.dumps(label)}))")
            check(f'{label} is in the menu', entry)
            if not entry:
                return self.page.keys('Escape')
            self.page.click(*entry)
        else:
            tools = self.stroma.ask('tools', game=self.game)['tools']
            place = next(i for i, one in enumerate(tools) if one['name'] == tool)
            self.stroma.ask('run_tool', game=self.game, index=place)
        since, began, pressed, ended = time.time(), False, set(), 'by itself'
        still = Standstill()
        while time.time() - since < seconds:
            processes = running(program)
            began |= bool(processes)
            if not processes and (began or time.time() - since > 60):
                break
            if still.lasts(processes):
                break
            for window in [w for process in processes for w in windows(process.pid)]:
                title = win32gui.GetWindowText(window)
                inside = parts(window)
                wanted = next((button for part, button in buttons.items() if part in title), None)
                last = [text for _, text in inside if text.startswith('Exit ')]
                if last:  # (these two are done: their last page has this button, one that saves comes first)
                    saves = [text for _, text in inside if text.startswith('Save') and text.endswith('and Exit') and 'Zip' not in text]
                    wanted = (saves + last)[0]
                    if any(text.startswith('Error') for _, text in inside):
                        ended = 'with an error'
                for part, text in inside:
                    if text == wanted and (window, wanted) not in pressed and win32gui.IsWindowEnabled(part):
                        pressed.add((window, wanted))
                        if last:
                            picture(window, TO / f'{tool}-done.png')
                        win32gui.PostMessage(part, 0xF5, 0, 0)
                        print(f'     [{time.time() - since:.0f} s] pressed {wanted!r} in {title!r}', flush=True)
                        break
            time.sleep(0.5)
        for process in running(program):
            ended = 'by the test'
            for window in windows(process.pid):
                picture(window, TO / f'{tool}-stuck.png')
            process.kill()
        check(f'{tool} ran whole', began and ended == 'by itself', (began, ended))
        print(f'     {time.time() - since:.0f} s', flush=True)
        time.sleep(4)
        self.look(f'{tool}-ended')
        if tool in TAKEN:
            button = self.place("[...document.querySelectorAll('a, button')].find(e => e.offsetParent && /^(Make a Mod|Update ')/.test(e.innerText.trim()))")
            check(f'{tool}: its result is offered as a mod', button, self.told())
            if button:
                self.page.click(*button)
                end = time.time() + 180
                while 'made is the mod' not in self.told() and time.time() < end:
                    time.sleep(0.3)
                check(f'{tool}: it is one', 'made is the mod' in self.told(), self.told())
        self.read_again()


def changed_mods() -> None:
    """Another animation list, another body, and a mod with another roof."""
    ANIMATIONS.write_bytes(ANIMATIONS.read_bytes() + b"\r\n' changed by a test\r\n")
    text = PRESETS.read_bytes().decode('utf-8')
    preset = re.search(r'<Preset name="CBBE Curvy".*?</Preset>', text, re.S)
    other = re.sub(r'value="(-?\d+)"', lambda value: f'value="{int(value[1]) // 2}"', preset[0])
    assert other != preset[0]
    PRESETS.write_bytes(text.replace(preset[0], other).encode('utf-8'))


def main() -> int:
    exe = next((Path(a) for a in sys.argv[1:] if a.endswith('.exe')), None) or ROOT / 'src-tauri/target/release/Stroma.exe'
    TO.mkdir(parents=True, exist_ok=True)
    on_hidden_desktop(5400)
    # (not by Stroma: that needs a Recycle Bin, which can be switched off)
    shutil.rmtree(MODS / ROOF, ignore_errors=True)
    kept = {file: TO / f'{file.name}.kept' for file in (PRESETS, ANIMATIONS, ORDER)}
    for file, copy in kept.items():
        if copy.exists():  # (a run that was cut short left it changed)
            shutil.copy2(copy, file)
        shutil.copy2(file, copy)
    stroma = Live(exe, SETUP / 'user', **{HIDDEN: '1'})
    chain, before = Chain(stroma), stroma.ask('tools', game=stroma.ask('games')[0]['id'])['tools']
    game_folder = Path(chain.stroma.ask('games')[0]['install'])
    files = {str(path) for path in game_folder.rglob('*')}
    own = [Path.home() / 'Documents/My Games' / NAME, Path.home() / 'AppData/Local' / NAME]
    was = [fingerprint(folder) for folder in own]
    try:
        stroma.ask('save_tools', game=chain.game, tools=[
            one | ({'arguments': TOOLS[one['name']][1]} if one['name'] in TOOLS else {}) for one in before])
        chain.read_again()
        old = chain.outdated()
        print('at first', old, flush=True)
        for tool in TOOLS:
            noted = '[made-with]' in (output(tool) / 'Mod.toml').read_text(encoding='utf-8')
            if 'all' in sys.argv or tool in old or not noted or 'TexGen' in old and tool == 'DynDOLOD':
                chain.run(tool, by_menu=False)
        check('nothing is outdated after every tool ran', chain.outdated() == {}, chain.outdated())
        first = {tool: fingerprint(output(tool)) for tool in TOOLS}

        changed_mods()
        stroma.ask('new_mod', game=chain.game, profile='Default', name=ROOF, above=None)
        roof = MODS / ROOF / 'Data/textures/architecture/whiterun/wrroofslate01.dds'
        roof.parent.mkdir(parents=True)
        roof.write_bytes(red_texture())
        chain.read_again()
        now = chain.outdated()
        check('Pandora: the animation list', now.get('Pandora') == {'changed': [SKELETON], 'new': [], 'gone': []}, now)
        check('BodySlide: the preset', now.get('BodySlide') == {'changed': [BODY], 'new': [], 'gone': []}, now)
        check('TexGen: the roof', now.get('TexGen') == {'changed': [], 'new': [ROOF], 'gone': []}, now)
        check('DynDOLOD: not yet', 'DynDOLOD' not in now, now)
        for tool in TOOLS:
            check(f"{tool}'s mod shows it" if tool in now else f"{tool}'s mod shows nothing", chain.is_marked(tool) == (tool in now))
        chain.look('marked')

        for tool in ('Pandora', 'BodySlide', 'TexGen'):
            chain.run(tool, by_menu=True)
            check(f'{tool}: up to date again', tool not in chain.outdated() and not chain.is_marked(tool), chain.outdated())
        now = chain.outdated()
        check("DynDOLOD: TexGen's new textures", now == {'DynDOLOD': {'changed': ['TexGen Output'], 'new': [], 'gone': []}}, now)
        chain.look('dyndolod-marked')
        chain.run('DynDOLOD', by_menu=True)
        check('nothing is outdated at the end', chain.outdated() == {}, chain.outdated())
        chain.look('end')
        for tool in TOOLS:
            differ = compared(first[tool], fingerprint(output(tool)))
            print(f'     {tool}:', {what: (len(paths), [Path(p).name for p in paths[:4]]) for what, paths in differ.items()}, flush=True)
            made = [path for paths in differ.values() for path in paths if Path(path).suffix in ('.nif', '.dds', '.bto')]
            check(f'{tool} made something else', made or tool == 'Pandora')
    except Exception:
        chain.look('failed')
        raise
    finally:
        for program, *_ in TOOLS.values():
            for process in running(program):
                process.kill()
        stroma.ask('save_tools', game=chain.game, tools=[
            one | {'arguments': old.get('arguments', '')} for one, old in zip(stroma.ask('tools', game=chain.game)['tools'], before)])
        print(stroma.close())
        for file, copy in kept.items():
            shutil.copy2(copy, file)
            copy.unlink()
        shutil.rmtree(MODS / ROOF, ignore_errors=True)
        for folder, old in zip(own, was):
            differ = compared(old, fingerprint(folder))
            check(f'{folder.parent.name}\\{folder.name} is as before', not any(differ.values()), differ)
        now_there = {str(path) for path in game_folder.rglob('*')}
        check("the game's folder is as before", now_there == files, sorted(now_there ^ files)[:8])
    print('GOOD' if not wrong else f'{len(wrong)} WRONG: {wrong}', flush=True)
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
