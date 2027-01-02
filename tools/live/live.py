"""What the live tests share: a hidden desktop, starting, asking and closing a Stroma, comparing folders before and after.

Everything they write goes into `testing/` in the repo (not committed): `data/` what tests start from, `runs/` what a run
leaves (can be deleted), `backups/` the user's settings and saves as they were before the last run on the real setup,
`games/` copies of games and other mod managers to compare with. Nothing goes anywhere else on the PC.
"""
from __future__ import annotations

import ctypes
import ctypes.wintypes as wt
import hashlib
import json
import msvcrt
import os
import re
import shutil
import socket
import subprocess
import sys
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import psutil

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools' / 'parity'))
from parity import Page, user32  # noqa: E402

TESTING = ROOT / 'testing'
DATA, RUNS, BACKUPS = TESTING / 'data', TESTING / 'runs', TESTING / 'backups'
INSTALLED = Path(os.path.expandvars(r'%LOCALAPPDATA%\Programs\Stroma\Stroma.exe'))
USER_DATA = Path(os.path.expandvars(r'%APPDATA%\Stroma'))


def _port() -> int:
    """The DevTools port of the tests: the first whose place, with the next one, Windows hasn't reserved for itself (`netsh interface ipv4
    show excludedportrange tcp`: other ones after each start of it). One that a program has counts: the run waits for it."""
    def reserved(port: int) -> bool:
        with socket.socket() as one:
            try:
                one.bind(('127.0.0.1', port))
            except OSError as error:
                return error.winerror == 10013
        return False

    ports = (9377, 9777, 10377, 12377, 14377)
    return next((port for port in ports if not reserved(port) and not reserved(port + 1)), ports[0])


PORT = _port()
HIDDEN, STARTED = 'STROMA_LIVE_HIDDEN', RUNS / 'started.txt'


class _STARTUPINFO(ctypes.Structure):
    _fields_ = [('cb', wt.DWORD), ('r', wt.LPWSTR), ('desktop', wt.LPWSTR), ('title', wt.LPWSTR)] + [
        (f'd{i}', wt.DWORD) for i in range(7)] + [
        ('flags', wt.DWORD), ('show', wt.WORD), ('cb2', wt.WORD), ('r2', ctypes.c_void_p), ('stdin', wt.HANDLE),
        ('stdout', wt.HANDLE), ('stderr', wt.HANDLE)]


class _PROCESS(ctypes.Structure):
    _fields_ = [('process', wt.HANDLE), ('thread', wt.HANDLE), ('pid', wt.DWORD), ('tid', wt.DWORD)]


def _my_turn():
    """Waits for another run to end: they share the desktop, the port and what they end afterwards. Held until this one ends
    (the lock goes with its file)."""
    lock, told = open(RUNS / 'turn.lock', 'a'), False
    time.sleep(2)  # (a run that waits already looks every second: it goes first, also between the sets of `stress.py`)
    while True:
        try:
            lock.seek(0)
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
            return lock
        except OSError:
            if not told:
                print('another live run is going on: this one waits for it', flush=True)
            told = True
            time.sleep(1)


def on_hidden_desktop(seconds: int, before=None, after=None) -> None:
    """Runs the calling script once more on a desktop of its own, which the user doesn't see, and ends here with its result.
    There, returns. Stopped after `seconds`; a program it started and left (`started`) is ended in every case. `before` and
    `after`: called here, while no other run is going on."""
    sys.stdout.reconfigure(encoding='utf-8', errors='replace')
    if os.environ.get(HIDDEN):
        return
    RUNS.mkdir(parents=True, exist_ok=True)
    turn = _my_turn()
    try:
        if before:
            before()
        code = _run_hidden(seconds)
    finally:
        if after:
            after()
        turn.close()
    sys.exit(code)


def _run_hidden(seconds: int) -> int:
    STARTED.unlink(missing_ok=True)
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    user32.CreateDesktopW.restype = wt.HANDLE
    user32.CreateDesktopW.argtypes = [wt.LPCWSTR, wt.LPCWSTR, ctypes.c_void_p, wt.DWORD, wt.DWORD, ctypes.c_void_p]
    if not user32.CreateDesktopW('StromaLive', None, None, 0, 0x10000000, None):
        sys.exit(f'no hidden desktop: {ctypes.get_last_error()}')
    log = RUNS / f'{Path(sys.argv[0]).stem}.log'
    code = wt.DWORD(1)
    with open(log, 'wb') as out:
        handle = msvcrt.get_osfhandle(out.fileno())
        os.set_handle_inheritable(handle, True)
        info = _STARTUPINFO(desktop='WinSta0\\StromaLive', flags=0x100, stdout=handle, stderr=handle)
        info.cb = ctypes.sizeof(info)
        os.environ.update({HIDDEN: '1', 'PYTHONUTF8': '1', 'PYTHONUNBUFFERED': '1'})
        made, command = _PROCESS(), subprocess.list2cmdline([sys.executable, *sys.argv])
        # (no console window, below normal priority)
        if not kernel.CreateProcessW(None, ctypes.create_unicode_buffer(command), None, None, True, 0x08004000, None,
                                     None, ctypes.byref(info), ctypes.byref(made)):
            sys.exit(f'not started: {ctypes.get_last_error()}')
        kernel.WaitForSingleObject.argtypes = [wt.HANDLE, wt.DWORD]
        kernel.TerminateProcess.argtypes = [wt.HANDLE, wt.UINT]
        kernel.GetExitCodeProcess.argtypes = [wt.HANDLE, ctypes.POINTER(wt.DWORD)]
        late = kernel.WaitForSingleObject(made.process, seconds * 1000)
        if late:
            kernel.TerminateProcess(made.process, 9)
        else:
            kernel.GetExitCodeProcess(made.process, ctypes.byref(code))
    print(log.read_text(encoding='utf-8', errors='replace'))
    if late:
        print(f'STOPPED after {seconds} s: look at what it left behind')
    for line in STARTED.read_text().splitlines() if STARTED.exists() else []:
        pid, since = line.split()
        try:
            process = psutil.Process(int(pid))
            if abs(process.create_time() - float(since)) < 1:
                print('left running, ended now:', process.name())
                process.kill()
        except psutil.Error:
            pass
    return code.value


def profile_of(game: str, since: float) -> Path | None:
    """The test's profile, once `game.py` has said it (what an earlier run said is still there at first)."""
    log = RUNS / 'game.log'
    if not log.is_file() or log.stat().st_mtime < since:
        return None
    lines = log.read_text(encoding='utf-8', errors='replace').splitlines()
    said = next((line[9:] for line in lines if line.startswith('profile: ')), '')
    return Path(said) if game in said and any(line.startswith('launch') for line in lines) else None


def join_hidden_desktop() -> None:
    """Has the calling thread see the windows of the run that is going on. Before it touches any window."""
    user32.OpenDesktopW.restype = ctypes.c_void_p
    user32.SetThreadDesktop.argtypes = [ctypes.c_void_p]
    desktop = user32.OpenDesktopW('StromaLive', 0, False, 0x10000000)
    if not desktop or not user32.SetThreadDesktop(desktop):
        raise RuntimeError('the hidden desktop is not there')


def started(pid: int) -> None:
    """Remembers a program this run started."""
    with open(STARTED, 'a') as out:
        out.write(f'{pid} {psutil.Process(pid).create_time()}\n')


def ended_by(pid: int):
    """Remembers the process, for its exit code once it is over."""
    kernel = ctypes.WinDLL('kernel32')
    kernel.OpenProcess.restype = ctypes.c_void_p
    handle, code = kernel.OpenProcess(0x1000, False, pid), ctypes.c_ulong()

    def ask() -> str:
        kernel.GetExitCodeProcess(ctypes.c_void_p(handle), ctypes.byref(code))
        return f'0x{code.value:08x}'
    return ask


def running(name: str) -> list[psutil.Process]:
    return [p for p in psutil.process_iter(['name']) if (p.info['name'] or '').lower() == name.lower()]


def _port_is_free(seconds: float = 30) -> None:
    """Ends the run when a program has the port already: this one would talk to that one's window, and change its data. Waits
    `seconds` for it first: the web view of the run before can outlive its Stroma."""
    until = time.time() + seconds
    while taken := next((one for one in psutil.net_connections('tcp')
                         if one.status == psutil.CONN_LISTEN and one.laddr.port == PORT), None):
        if time.time() < until:
            time.sleep(0.5)
            continue
        try:
            chain = [psutil.Process(taken.pid), *psutil.Process(taken.pid).parents()] if taken.pid else []
        except psutil.NoSuchProcess:
            continue  # (it ended just now)
        by = next((p for p in chain if 'webview' not in p.name().lower()), None) or next(iter(chain), None)
        sys.exit(f'port {PORT} is taken by {by.exe() if by else "a program"} ({by.pid if by else "?"}): close it first')


def is_note(file: Path) -> bool:
    """Whether it is called as the note beside Stroma's DLL (`pdh.stroma-vfs.toml`; until 0.66.0 `StromaVFS.toml`)."""
    return file.name == 'StromaVFS.toml' or file.name.endswith('.stroma-vfs.toml')


def beside_the_game(install: Path) -> dict[Path, bytes]:
    """Stroma's note in the game's folder and the DLLs beside it: what a start without Stroma gives the user's game."""
    notes = [file for file in install.rglob('*.toml') if is_note(file)]
    return {file: file.read_bytes() for note in notes for file in (note, *note.parent.glob('*.dll')) if file.stat().st_size < 1 << 24}


def set_aside(was: dict[Path, bytes]) -> None:
    """Takes Stroma's note and DLL out of `was`, so that a test's library may put in its own: `put_back_beside` brings them
    back. (Should the run be cut short, the user's Stroma puts them in again at its next start.)"""
    for file, content in was.items():
        if is_note(file) or b'StromaFolder.dll\0' in content:
            file.unlink()


def put_back_beside(was: dict[Path, bytes], install: Path) -> list[str]:
    """Makes it as it `was`; the names of what was otherwise. (A launch of a test's library takes the DLL over.)"""
    now = beside_the_game(install)
    other = [file for file in was if not file.is_file() or file.read_bytes() != was[file]]
    new = [file for file in now if file not in was and is_note(file)]
    for file in new:
        file.unlink()
    for file in other:
        file.write_bytes(was[file])
    return [file.name for file in other + new]


def keeping_beside(install: Path) -> dict:
    """For `on_hidden_desktop(..., **keeping_beside(install))`: what a start without Stroma gives the user's game is there again
    after the run, however it ended. It also lies in `testing/runs/beside` meanwhile: a run that was cut off entirely is made
    good by the next one."""
    kept = RUNS / 'beside' / re.sub(r'\W+', '-', str(install))

    def back() -> None:
        if not (kept / 'whole').is_file():
            return
        was = {install / file.relative_to(kept / 'files'): file for file in (kept / 'files').rglob('*') if file.is_file()}
        content = {file: copy.read_bytes() for file, copy in was.items()}
        if changed := put_back_beside(content, install):
            print("beside the game's program, put back:", changed)
        for file, copy in was.items():
            shutil.copystat(copy, file)
        shutil.rmtree(kept)

    def keep() -> None:
        back()
        shutil.rmtree(kept, ignore_errors=True)
        for file in beside_the_game(install):
            to = kept / 'files' / file.relative_to(install)
            to.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(file, to)
        kept.mkdir(parents=True, exist_ok=True)
        (kept / 'files').mkdir(exist_ok=True)
        (kept / 'whole').touch()

    return {'before': keep, 'after': back}


def volume_of(folder: Path) -> str:
    """The name Windows has for the drive, as Stroma notes it for a library."""
    name = ctypes.create_unicode_buffer(60)
    if not ctypes.windll.kernel32.GetVolumeNameForVolumeMountPointW(folder.anchor, name, 60):
        raise OSError(f'no name for the drive of {folder}')
    return name.value


def made_library(where: Path, name: str, app: int, install: Path, number: str) -> Path:
    """User data (`where`/user) that knows one library (`where`/lib), with one game without mods; the game's folder there.
    `number`: the library's own, 32 hexadecimal digits."""
    setup, user = where / 'lib' / name, where / 'user/User'
    (setup / 'Profiles/Default').mkdir(parents=True)
    for folder in ('Mods', 'Game Output', 'Generated', 'Downloads'):
        (setup / folder).mkdir()
    # (without its last line Stroma's DLL goes into the game's folder, the PC's own, as soon as the window opens)
    (setup / 'Game.toml').write_text(f'store = "steam"\napp-id = {app}\nprofile = "Default"\nmods-outside-stroma = false\n',
                                     encoding='utf-8')
    user.mkdir(parents=True)
    library = setup.parent
    (user / 'Libraries.toml').write_text(
        f"[[library]]\nid = \"{number}\"\nvolume = '{volume_of(library)}'\npath = '{library.relative_to(library.anchor)}'\n"
        f"last-found = '{library}'\n",
        encoding='utf-8')
    (library / 'Library.stromalibrary').write_text(f'id = "{number}"\nformat = 1\n', encoding='utf-8')
    (user / 'Games.toml').write_text(f"[games.\"{number}/{name}\"]\ninstall = '{install}'\n", encoding='utf-8')
    # (no number for the last version: with an older one the release notes open in front of the profile)
    (user / 'State.toml').write_text(
        f'explained = ["launch"]\ntabs = ["home", "profile:{number}/{name}|Default"]\n'
        f'active-tab = "profile:{number}/{name}|Default"\nlast-version = "test"\n', encoding='utf-8')
    return setup


def made_steam(steam: Path, name: str, app: int, exe: str) -> Path:
    """A made-up Steam folder with one game, whose exe is empty; the game's folder. Name `steam` as `STROMA_STEAM` to Stroma."""
    game = steam / 'steamapps/common' / name
    (game / exe).parent.mkdir(parents=True)
    (game / exe).touch()
    path = str(steam).replace('\\', '\\\\')
    (steam / 'steamapps/libraryfolders.vdf').write_text(f'"libraryfolders" {{ "0" {{ "path" "{path}" "apps" {{ "{app}" "1" }} }} }}', encoding='utf-8')
    (steam / f'steamapps/appmanifest_{app}.acf').write_text(
        f'"AppState" {{ "appid" "{app}" "name" "{name}" "installdir" "{name}" "buildid" "1" }}', encoding='utf-8')
    return game


def ran_before(data: Path) -> None:
    """Ends the test when Stroma would take this user data for a first start: it looks for libraries on every drive then,
    and so finds the user's own."""
    state = data / 'User' / 'State.toml'
    try:
        known = 'last-version' in tomllib.loads(state.read_text(encoding='utf-8'))
    except (OSError, ValueError):  # (one it can't read counts as none for Stroma)
        known = False
    if not known:
        sys.exit(f"{state} is no file with a last-version: Stroma would add the user's own libraries to this test")


class Live:
    """A running Stroma. `data`: its user data (without: the user's own)."""

    def __init__(self, exe: Path, data: Path | None = None, **more: str):
        self.port, self.exe = PORT, exe
        hidden = ('STROMA_', 'ELECTRON_', 'VSCODE_', 'WEBVIEW2', 'PYTHON')
        env = {k: v for k, v in os.environ.items() if not k.startswith(hidden) or k == 'STROMA_STEAM'}
        env['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'] = f'--remote-debugging-port={PORT}'
        if data:
            ran_before(data)
            env['STROMA_USER_DATA'] = str(data)
            env['WEBVIEW2_USER_DATA_FOLDER'] = str(RUNS / 'webview')
        _port_is_free()
        self.process = subprocess.Popen([exe], env=env | more, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        started(self.process.pid)
        self.page = self.window()

    def window(self, seconds: float = 90) -> Page:
        """Its window's page, once it shows: two seconds, or 40 with a build on the same disk."""
        end, why = time.time() + seconds, 'its window shows no editor'
        while time.time() < end:
            try:
                page = Page(self.port)
                if page.js("!!document.querySelector('main.editor')"):
                    return page
            except Exception as error:  # noqa: BLE001 (not up yet, in whichever way)
                why = repr(error)
            time.sleep(0.3)
        raise RuntimeError(f'Stroma did not come up: {why}')

    def ask(self, command: str, **args):
        """What the command answers; an error as RuntimeError."""
        call = f'window.__TAURI_INTERNALS__.invoke({json.dumps(command)},{json.dumps(args)})'
        said = self.page.js(f"{call}.then(v=>JSON.stringify({{v:v??null}}),"
                            "e=>JSON.stringify({e:e.message||JSON.stringify(e)}))")
        said = json.loads(said)
        if 'e' in said:
            raise RuntimeError(f'{command}: {said["e"]}')
        return said['v']

    def close(self) -> str:
        """Closes it as its close button does; by force after 10 s."""
        # (by the file, not its path: a second working copy has this one's `testing` under a path of its own)
        for process in [p for p in running(self.exe.name) if os.path.samefile(p.exe(), self.exe)]:
            for window in windows(process.pid):
                user32.PostMessageW(window, 0x10, 0, 0)
            try:
                process.wait(10)
            except psutil.TimeoutExpired:
                process.kill()
                return 'ended by force'
        # (its page's processes end a moment after it, and have the port until then)
        end = time.time() + 15
        while time.time() < end and any(c.status == psutil.CONN_LISTEN and c.laddr.port == PORT for c in psutil.net_connections('tcp')):
            time.sleep(0.3)
        return 'closed'


class Standstill:
    """Notices that programs hang, sooner than a time limit does: for a while they, and those they started, read and wrote nothing
    and hardly calculated (a window that only shows a turning wheel does a little)."""

    def __init__(self, seconds: float = 45):
        self.seconds, self.seen = seconds, []

    def lasts(self, processes: list[psutil.Process]) -> bool:
        spent, files = 0.0, 0
        for process in processes:
            try:
                for one in [process, *process.children(recursive=True)]:
                    times, counted = one.cpu_times(), one.io_counters()
                    spent, files = spent + times.user + times.system, files + counted.read_count + counted.write_count
            except psutil.Error:
                pass  # (it ended just now)
        now = time.time()
        if not processes or self.seen and self.seen[-1][2] != files:
            self.seen.clear()
        self.seen.append((now, spent, files))
        while len(self.seen) > 1 and now - self.seen[1][0] >= self.seconds:
            self.seen.pop(0)
        since, before, _ = self.seen[0]
        return now - since >= self.seconds and spent - before < 0.1 * (now - since)


def windows(pid: int, untitled: bool = False) -> list[int]:
    """The process's windows with a title, on this desktop. `untitled`: every visible one of some size instead."""
    found: list[int] = []

    @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def each(window, _):
        owner = wt.DWORD()
        user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(window):
            size = wt.RECT()
            user32.GetClientRect(window, ctypes.byref(size))
            if size.right > 300 if untitled else user32.GetWindowTextLengthW(window):
                found.append(window)
        return True

    user32.EnumWindows(each, 0)
    return found


def size_of(window: int) -> tuple[int, int]:
    """How large the window's inside is."""
    size = wt.RECT()
    user32.GetClientRect(window, ctypes.byref(size))
    return size.right, size.bottom


def hold(window: int, keys: list[int], seconds: float = 0.12) -> None:
    """Holds keys down together in the window by messages (a hidden desktop gets no other input), repeated as a keyboard does."""
    codes = [user32.MapVirtualKeyW(key, 0) << 16 | (key in (0x25, 0x26, 0x27, 0x28)) << 24 for key in keys]
    user32.PostMessageW(window, 0x06, 1, 0)  # (it is the active window)
    user32.PostMessageW(window, 0x07, 0, 0)
    for key, code in zip(keys, codes, strict=True):
        user32.PostMessageW(window, 0x100, key, code | 1)
    until = time.time() + seconds
    while (left := until - time.time()) > 0:
        time.sleep(min(left, 0.05))
        if seconds > 0.5:
            user32.PostMessageW(window, 0x100, keys[-1], codes[-1] | 1 << 30 | 1)
    for key, code in zip(keys, codes, strict=True):
        user32.PostMessageW(window, 0x101, key, code | 0xC0000001)


def press(window: int, key: int) -> None:
    """Presses a key in the window."""
    hold(window, [key])


def click(window: int, x: int, y: int) -> None:
    """Clicks at a place of the window, counted as in its picture, by messages as `press` does."""
    place = (y << 16) | x
    user32.PostMessageW(window, 0x06, 1, 0)
    user32.PostMessageW(window, 0x07, 0, 0)
    user32.PostMessageW(window, 0x200, 0, place)
    time.sleep(0.12)
    user32.PostMessageW(window, 0x201, 1, place)
    time.sleep(0.12)
    user32.PostMessageW(window, 0x202, 0, place)


def picture(window: int, to: Path) -> str:
    """A picture of the window as it draws itself, also where nobody sees it; how large, and how much of it isn't black."""
    import win32gui
    import win32ui
    from PIL import Image
    if not user32.SendMessageTimeoutW(window, 0, 0, 0, 2, 5000, ctypes.byref(ctypes.c_size_t())):  # (it would be waited for without end)
        return 'none: the window does not answer'
    try:
        left, top, right, bottom = win32gui.GetClientRect(window)
    except win32gui.error:
        return 'none: the window has just closed'
    size = (right - left, bottom - top)
    screen = win32gui.GetDC(window)
    source = win32ui.CreateDCFromHandle(screen)
    memory, bitmap = source.CreateCompatibleDC(), win32ui.CreateBitmap()
    bitmap.CreateCompatibleBitmap(source, *size)
    memory.SelectObject(bitmap)
    user32.PrintWindow(window, memory.GetSafeHdc(), 3)
    image = Image.frombuffer('RGB', size, bitmap.GetBitmapBits(True), 'raw', 'BGRX', 0, 1)
    win32gui.DeleteObject(bitmap.GetHandle())
    memory.DeleteDC()
    source.DeleteDC()
    win32gui.ReleaseDC(window, screen)
    to.parent.mkdir(parents=True, exist_ok=True)
    image.save(to)
    light = sum(image.convert('L').resize((64, 36)).point(lambda v: v > 12 and 1).getdata()) / (64 * 36)
    return f'{size[0]}x{size[1]}, {light:.0%} not black'


def texts(window: int) -> str:
    """What the fields and buttons in the window say, a line each: a dialog of Windows' own parts (a game's error message)."""
    found: list[str] = []

    @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def each(part, _):
        length = user32.SendMessageW(part, 0x0E, 0, 0)
        text = ctypes.create_unicode_buffer(length + 1)
        user32.SendMessageW(part, 0x0D, length + 1, text)
        found.append(text.value)
        return True

    user32.EnumChildWindows(window, each, 0)
    return '\n'.join(filter(None, found))


def mute(pid: int) -> None:
    """Keeps the program quiet (it plays through the user's speakers, whatever desktop it is on)."""
    from pycaw.pycaw import AudioUtilities
    for session in AudioUtilities.GetAllSessions():
        if session.ProcessId == pid:
            session.SimpleAudioVolume.SetMute(1, None)


def level(pid: int, seconds: float = 4) -> str:
    """How loud the program is: Windows measures it before the muting."""
    from pycaw.pycaw import AudioUtilities, IAudioMeterInformation
    meters = [s._ctl.QueryInterface(IAudioMeterInformation) for s in AudioUtilities.GetAllSessions() if s.ProcessId == pid]
    heard, end = [], time.time() + seconds
    while meters and time.time() < end:
        heard.append(max(meter.GetPeakValue() for meter in meters))
        time.sleep(0.02)
    return f'{sum(heard) / len(heard):.4f} on average, {max(heard):.4f} at most' if heard else 'no sound yet'


def out_of_memory(others: Path) -> float:
    """Pushes what earlier runs read out of Windows' memory, as after a restart, by reading as much as the PC has memory (and a
    quarter more) from other files, `others`. It leaves nothing changed. How many GB it read; what Windows itself keeps of the
    folders' lists may stay, so this isn't quite a restart."""
    enough, size = psutil.virtual_memory().total * 5 // 4, 16 << 20
    files = sorted((file for file in others.rglob('*') if file.is_file()), key=lambda file: -file.stat().st_size)

    def through(file: Path) -> int:
        buffer, got = bytearray(size), 0
        with open(file, 'rb', buffering=0) as data:
            while part := data.readinto(buffer):
                got += part
        return got

    chosen, sizes = [], 0
    for file in files:
        if sizes < enough:
            chosen.append(file)
            sizes += file.stat().st_size
    if sizes < enough:
        raise RuntimeError(f'{others} has only {sizes >> 30} GB, {enough >> 30} are needed')
    # (on the second half of the processors, the slower ones: what is timed afterwards gets the others rested)
    me, every = psutil.Process(), psutil.cpu_count() or 1
    me.cpu_affinity(list(range(every // 2, every)) or [0])
    try:
        with ThreadPoolExecutor(6) as pool:
            return sum(pool.map(through, chosen)) / (1 << 30)
    finally:
        me.cpu_affinity(list(range(every)))


def fingerprint(folder: Path, but: tuple[str, ...] = ()) -> dict[str, str]:
    """Every file in `folder` with what is in it (large ones: size and time), without the folders called as in `but` and
    the lock files an open Stroma keeps."""
    found = {}
    for at, folders, files in os.walk(folder):
        folders[:] = [name for name in folders if name not in but]
        for name in files:
            if name == 'Stroma.lock':
                continue
            path = os.path.join(at, name)
            of = os.stat(path)
            with open(path, 'rb') as file:
                same = hashlib.sha256(file.read()).hexdigest() if of.st_size < 30_000_000 else f'{of.st_size} {of.st_mtime}'
            found[path] = same
    return found


def compared(before: dict[str, str], after: dict[str, str]) -> dict[str, list[str]]:
    return {'gone': [f for f in before if f not in after], 'new': [f for f in after if f not in before],
            'changed': [f for f in before if f in after and before[f] != after[f]]}
