"""Parity tool: compare Stroma with VS Code live, repeatably (issue #15; docs/RULES.md, "Matching VS Code").

Drives either app's window with the user's own input locked (released in every case), reads the mouse pointer's shape,
captures and compares. Stroma is also read from the inside in dev runs, through its webview's DevTools protocol
(element rectangles, computed CSS, a test pattern injected without touching the code); VS Code is the user's running
editor, so it is only captured and driven from outside.

    from parity import App, InputLock, Stroma
    code, stroma = App('Code'), Stroma()
    with InputLock():
        stroma.click(61, 19)
        print(stroma.pointer())          # 'arrow', 'hand', 'ibeam', ... or 'custom:<fingerprint>'
        stroma.grab(0, 0, 420, 200).save('out/menu.png')

Coordinates are window-relative, from the window's outer corner (as Windows' GetWindowRect counts them).
See README.md for running Stroma with the DevTools port.
"""
from __future__ import annotations

import ctypes
import ctypes.wintypes as wt
import hashlib
import json
import os
import threading
import time
import urllib.request
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageGrab

OUT = Path(__file__).with_name('out')  # (captures and reports; not committed)

user32 = ctypes.WinDLL('user32', use_last_error=True)
kernel32 = ctypes.WinDLL('kernel32', use_last_error=True)
gdi32 = ctypes.WinDLL('gdi32', use_last_error=True)

try:  # (real pixels, not scaled ones)
    user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
except (AttributeError, OSError):
    user32.SetProcessDPIAware()

LRESULT = ctypes.c_ssize_t
HOOKPROC = ctypes.WINFUNCTYPE(LRESULT, ctypes.c_int, wt.WPARAM, wt.LPARAM)
user32.SetWindowsHookExW.argtypes = [ctypes.c_int, HOOKPROC, wt.HINSTANCE, wt.DWORD]
user32.SetWindowsHookExW.restype = wt.HHOOK
user32.CallNextHookEx.argtypes = [wt.HHOOK, ctypes.c_int, wt.WPARAM, wt.LPARAM]
user32.CallNextHookEx.restype = LRESULT
user32.UnhookWindowsHookEx.argtypes = [wt.HHOOK]
user32.GetMessageW.argtypes = [ctypes.POINTER(wt.MSG), wt.HWND, wt.UINT, wt.UINT]
user32.PostThreadMessageW.argtypes = [wt.DWORD, wt.UINT, wt.WPARAM, wt.LPARAM]
user32.GetWindowRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
user32.ClientToScreen.argtypes = [wt.HWND, ctypes.POINTER(wt.POINT)]
user32.GetWindowThreadProcessId.argtypes = [wt.HWND, ctypes.POINTER(wt.DWORD)]
user32.SetForegroundWindow.argtypes = [wt.HWND]
user32.SetWindowPos.argtypes = [wt.HWND, wt.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wt.UINT]
user32.GetForegroundWindow.restype = wt.HWND
user32.BringWindowToTop.argtypes = [wt.HWND]
user32.IsWindowVisible.argtypes = [wt.HWND]
user32.GetWindowTextLengthW.argtypes = [wt.HWND]
user32.LoadCursorW.argtypes = [wt.HINSTANCE, ctypes.c_void_p]
user32.LoadCursorW.restype = wt.HANDLE
user32.DrawIconEx.argtypes = [wt.HDC, ctypes.c_int, ctypes.c_int, wt.HANDLE, ctypes.c_int, ctypes.c_int, wt.UINT,
                              wt.HBRUSH, wt.UINT]
user32.GetDC.restype = wt.HDC
user32.ReleaseDC.argtypes = [wt.HWND, wt.HDC]
gdi32.CreateCompatibleDC.argtypes = [wt.HDC]
gdi32.CreateCompatibleDC.restype = wt.HDC
gdi32.CreateCompatibleBitmap.argtypes = [wt.HDC, ctypes.c_int, ctypes.c_int]
gdi32.CreateCompatibleBitmap.restype = wt.HBITMAP
gdi32.SelectObject.argtypes = [wt.HDC, wt.HGDIOBJ]
gdi32.SelectObject.restype = wt.HGDIOBJ
gdi32.DeleteObject.argtypes = [wt.HGDIOBJ]
gdi32.DeleteDC.argtypes = [wt.HDC]
gdi32.PatBlt.argtypes = [wt.HDC, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wt.DWORD]
gdi32.GetDIBits.argtypes = [wt.HDC, wt.HBITMAP, wt.UINT, wt.UINT, ctypes.c_void_p, ctypes.c_void_p, wt.UINT]
kernel32.OpenProcess.restype = wt.HANDLE
kernel32.QueryFullProcessImageNameW.argtypes = [wt.HANDLE, wt.DWORD, wt.LPWSTR, ctypes.POINTER(wt.DWORD)]
kernel32.CloseHandle.argtypes = [wt.HANDLE]


# --- Locking the user's input while a check runs

class InputLock:
    """Swallows the user's own keyboard and mouse (not ours: injected input passes) while a check runs, at most
    `seconds`. A context manager: the lock always goes, also when the check fails."""

    def __init__(self, seconds: float = 55):
        self.seconds = seconds
        self._thread: threading.Thread | None = None
        self._tid = 0

    def __enter__(self) -> 'InputLock':
        until = time.monotonic() + self.seconds
        ready = threading.Event()

        def run():
            self._tid = kernel32.GetCurrentThreadId()

            # (KBDLLHOOKSTRUCT.flags at +8, LLKHF_INJECTED 0x10; MSLLHOOKSTRUCT.flags at +12, LLMHF_INJECTED 1)
            @HOOKPROC
            def keyboard(code, w, l):
                if code >= 0 and time.monotonic() < until and not ctypes.c_uint32.from_address(l + 8).value & 0x10:
                    return 1
                return user32.CallNextHookEx(None, code, w, l)

            @HOOKPROC
            def mouse(code, w, l):
                if code >= 0 and time.monotonic() < until and not ctypes.c_uint32.from_address(l + 12).value & 1:
                    return 1
                return user32.CallNextHookEx(None, code, w, l)

            hooks = [user32.SetWindowsHookExW(13, keyboard, None, 0), user32.SetWindowsHookExW(14, mouse, None, 0)]
            ready.set()
            msg = wt.MSG()
            while user32.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
                pass
            for h in hooks:
                user32.UnhookWindowsHookEx(h)

        self._thread = threading.Thread(target=run, daemon=True)
        self._thread.start()
        ready.wait(5)
        return self

    def __exit__(self, *_):
        if self._thread:
            user32.PostThreadMessageW(self._tid, 0x12, 0, 0)  # (WM_QUIT)
            self._thread.join(2)


# --- Input (injected, so the lock lets it through)

class _MOUSEINPUT(ctypes.Structure):
    _fields_ = [('dx', wt.LONG), ('dy', wt.LONG), ('mouseData', wt.DWORD), ('dwFlags', wt.DWORD),
                ('time', wt.DWORD), ('dwExtraInfo', ctypes.c_size_t)]


class _KEYBDINPUT(ctypes.Structure):
    _fields_ = [('wVk', wt.WORD), ('wScan', wt.WORD), ('dwFlags', wt.DWORD), ('time', wt.DWORD),
                ('dwExtraInfo', ctypes.c_size_t)]


class _INPUT(ctypes.Structure):
    class _U(ctypes.Union):
        _fields_ = [('mi', _MOUSEINPUT), ('ki', _KEYBDINPUT), ('pad', ctypes.c_byte * 32)]

    _anonymous_ = ('u',)
    _fields_ = [('type', wt.DWORD), ('u', _U)]


def _send(*inputs: _INPUT) -> None:
    arr = (_INPUT * len(inputs))(*inputs)
    user32.SendInput(len(inputs), arr, ctypes.sizeof(_INPUT))


def _mouse(flags: int, data: int = 0) -> None:
    i = _INPUT(type=0)
    i.mi = _MOUSEINPUT(0, 0, data & 0xFFFFFFFF, flags, 0, 0)
    _send(i)


_VK = {'ctrl': 0x11, 'shift': 0x10, 'alt': 0x12, 'win': 0x5B, 'enter': 0x0D, 'escape': 0x1B, 'esc': 0x1B,
       'tab': 0x09, 'space': 0x20, 'backspace': 0x08, 'delete': 0x2E, 'home': 0x24, 'end': 0x23, 'pageup': 0x21,
       'pagedown': 0x22, 'left': 0x25, 'up': 0x26, 'right': 0x27, 'down': 0x28}


def vk(name: str) -> int:
    """A key's virtual-key code from its name as VS Code writes it ('Ctrl', 'F12', 'P', 'Escape', 'Down')."""
    n = name.strip().lower()
    if n in _VK:
        return _VK[n]
    if n[0] == 'f' and n[1:].isdigit():
        return 0x6F + int(n[1:])
    if len(n) == 1:
        return ord(n.upper())
    raise ValueError(f'unknown key {name!r}')


def keys(combo: str, hold: float = 0.03) -> None:
    """Presses a shortcut as VS Code writes it ('Ctrl+Shift+P', 'Escape', 'Alt'): modifiers down, the key, all up."""
    codes = [vk(k) for k in combo.split('+')]

    def key(code: int, up: bool) -> _INPUT:
        i = _INPUT(type=1)
        i.ki = _KEYBDINPUT(code, 0, 2 if up else 0, 0, 0)
        return i

    _send(*[key(c, False) for c in codes])
    time.sleep(hold)
    _send(*[key(c, True) for c in reversed(codes)])


def type_text(text: str) -> None:
    """Types text as Unicode key presses."""
    for ch in text:
        down, up = _INPUT(type=1), _INPUT(type=1)
        down.ki = _KEYBDINPUT(0, ord(ch), 4, 0, 0)
        up.ki = _KEYBDINPUT(0, ord(ch), 4 | 2, 0, 0)
        _send(down, up)


# --- The mouse pointer's shape

_SYSTEM_POINTERS = {32512: 'arrow', 32513: 'ibeam', 32514: 'wait', 32515: 'cross', 32516: 'uparrow',
                    32642: 'size-nwse', 32643: 'size-nesw', 32644: 'size-we', 32645: 'size-ns', 32646: 'size-all',
                    32648: 'no', 32649: 'hand', 32650: 'appstarting', 32651: 'help'}


class _CURSORINFO(ctypes.Structure):
    _fields_ = [('cbSize', wt.DWORD), ('flags', wt.DWORD), ('hCursor', wt.HANDLE), ('pt', wt.POINT)]


def _pointer_image(handle) -> Image.Image:
    size = 64
    screen = user32.GetDC(None)
    dc = gdi32.CreateCompatibleDC(screen)
    bmp = gdi32.CreateCompatibleBitmap(screen, size, size)
    old = gdi32.SelectObject(dc, bmp)
    gdi32.PatBlt(dc, 0, 0, size, size, 0x00000042)  # (BLACKNESS)
    user32.DrawIconEx(dc, 0, 0, handle, 0, 0, 0, None, 3)  # (DI_NORMAL)
    header = (ctypes.c_uint32 * 10)(40, size, (-size) & 0xFFFFFFFF, 1 | (32 << 16), 0, 0, 0, 0, 0, 0)
    buf = (ctypes.c_ubyte * (size * size * 4))()
    gdi32.GetDIBits(dc, bmp, 0, size, buf, header, 0)
    gdi32.SelectObject(dc, old)
    gdi32.DeleteObject(bmp)
    gdi32.DeleteDC(dc)
    user32.ReleaseDC(None, screen)
    return Image.frombuffer('RGBA', (size, size), bytes(buf), 'raw', 'BGRA', 0, 1).convert('RGB')


def pointer(save: str | os.PathLike | None = None) -> str:
    """The pointer's shape now: a system name ('arrow', 'hand', 'ibeam', 'size-we', ...) or, for an app's own pointer
    (Chromium's grab hand), 'custom:' and a fingerprint of its picture, so two apps' custom pointers compare. `save`
    writes the picture as a PNG."""
    info = _CURSORINFO(cbSize=ctypes.sizeof(_CURSORINFO))
    user32.GetCursorInfo(ctypes.byref(info))
    picture = _pointer_image(info.hCursor) if info.hCursor else None
    if save and picture:
        picture.save(save)
    for code, name in _SYSTEM_POINTERS.items():
        if user32.LoadCursorW(None, ctypes.c_void_p(code)) == info.hCursor:
            return name
    if not picture:
        return 'none'
    return 'custom:' + hashlib.sha1(picture.tobytes()).hexdigest()[:8]


# --- Windows

def _process_name(hwnd) -> str:
    pid = wt.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    h = kernel32.OpenProcess(0x1000, False, pid.value)  # (PROCESS_QUERY_LIMITED_INFORMATION)
    if not h:
        return ''
    buf = ctypes.create_unicode_buffer(1024)
    n = wt.DWORD(1024)
    ok = kernel32.QueryFullProcessImageNameW(h, 0, buf, ctypes.byref(n))
    kernel32.CloseHandle(h)
    return Path(buf.value).stem.lower() if ok else ''


@dataclass
class App:
    """An app's main window, found by its process name ('Code', 'stroma'): its largest visible titled window."""

    process: str

    def __post_init__(self):
        self.hwnd = self._find()

    def _find(self):
        found = []
        want = self.process.lower()

        @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
        def each(hwnd, _):
            if user32.IsWindowVisible(hwnd) and user32.GetWindowTextLengthW(hwnd) and _process_name(hwnd) == want:
                r = wt.RECT()
                user32.GetWindowRect(hwnd, ctypes.byref(r))
                found.append(((r.right - r.left) * (r.bottom - r.top), hwnd))
            return True

        user32.EnumWindows(each, 0)
        if not found:
            raise LookupError(f'no window of {self.process}')
        return max(found)[1]

    def rect(self) -> tuple[int, int, int, int]:
        """The window on screen: left, top, right, bottom."""
        r = wt.RECT()
        user32.GetWindowRect(self.hwnd, ctypes.byref(r))
        return r.left, r.top, r.right, r.bottom

    def front(self, settle: float = 0.4) -> None:
        """Brings the window to the front with the keyboard focus."""
        fg = user32.GetForegroundWindow()
        a = user32.GetWindowThreadProcessId(fg, None)
        b = kernel32.GetCurrentThreadId()
        user32.AttachThreadInput(b, a, True)
        user32.BringWindowToTop(self.hwnd)
        user32.SetForegroundWindow(self.hwnd)
        user32.AttachThreadInput(b, a, False)
        time.sleep(settle)

    def screen(self, x: float, y: float) -> tuple[int, int]:
        left, top, *_ = self.rect()
        return int(left + x), int(top + y)

    def move(self, x: float, y: float, settle: float = 0.05) -> None:
        """Puts the pointer at (x, y) in the window, with an injected move so the app sees it."""
        user32.SetCursorPos(*self.screen(x, y))
        _mouse(0x0001)  # (MOUSEEVENTF_MOVE, by 0)
        time.sleep(settle)

    def down(self, right: bool = False) -> None:
        _mouse(0x0008 if right else 0x0002)

    def up(self, right: bool = False) -> None:
        _mouse(0x0010 if right else 0x0004)

    def click(self, x: float, y: float, right: bool = False, settle: float = 0.3) -> None:
        self.move(x, y, 0.1)
        self.down(right)
        time.sleep(0.03)
        self.up(right)
        time.sleep(settle)

    def double_click(self, x: float, y: float, settle: float = 0.3) -> None:
        self.click(x, y, settle=0.06)
        self.click(x, y, settle=settle)

    def drag(self, path: list[tuple[float, float]], step: float = 0.015, settle: float = 0.3) -> None:
        """Presses at the first point, moves through the others, releases at the last."""
        self.move(*path[0], 0.1)
        self.down()
        for p in path[1:]:
            self.move(*p, step)
        self.up()
        time.sleep(settle)

    def wheel(self, notches: int, settle: float = 0.2) -> None:
        _mouse(0x0800, 120 * notches)
        time.sleep(settle)

    def pointer_at(self, x: float, y: float, settle: float = 0.25, save=None) -> str:
        """The pointer's shape over (x, y) in the window (see `pointer`)."""
        self.move(x, y, settle)
        return pointer(save)

    def grab(self, x: int = 0, y: int = 0, w: int | None = None, h: int | None = None) -> Image.Image:
        """A capture of part of the window (all of it by default), as on screen."""
        left, top, right, bottom = self.rect()
        w = w if w is not None else right - left - x
        h = h if h is not None else bottom - top - y
        return ImageGrab.grab(bbox=(left + x, top + y, left + x + w, top + y + h), all_screens=True).convert('RGB')

    def frames(self, box: tuple[int, int, int, int], count: int, interval: float = 0) -> list[tuple[float, Image.Image]]:
        """`count` captures of `box` (x, y, w, h) as fast as possible (or `interval` s apart), with their times in ms."""
        out, t0 = [], time.perf_counter()
        for _ in range(count):
            t = (time.perf_counter() - t0) * 1000
            out.append((t, self.grab(*box)))
            if interval:
                time.sleep(interval)
        return out


# --- Driving a page in the background (DevTools protocol): no real input, no screen

_KEY_CODES = {'Escape': 27, 'Enter': 13, 'Tab': 9, ' ': 32, 'ArrowLeft': 37, 'ArrowUp': 38, 'ArrowRight': 39,
              'ArrowDown': 40, 'Home': 36, 'End': 35, 'PageUp': 33, 'PageDown': 34, 'Backspace': 8, 'Delete': 46,
              'Alt': 18, 'Control': 17, 'Shift': 16}
_MODIFIERS = {'alt': ('Alt', 1), 'ctrl': ('Control', 2), 'shift': ('Shift', 8)}
_PUNCTUATION_CODES = {',': 'Comma', '.': 'Period', '/': 'Slash', ';': 'Semicolon', "'": 'Quote', '[': 'BracketLeft',
                      ']': 'BracketRight', '\\': 'Backslash', '-': 'Minus', '=': 'Equal', '`': 'Backquote'}


def _code(key: str) -> str:
    """The key's place on a US keyboard (`KeyboardEvent.code`), as a real key press carries it."""
    if len(key) == 1 and key.isalpha():
        return 'Key' + key.upper()
    if len(key) == 1 and key.isdigit():
        return 'Digit' + key
    if key == ' ':
        return 'Space'
    if key in ('Alt', 'Control', 'Shift'):
        return key + 'Left' if key != 'Control' else 'ControlLeft'
    return _PUNCTUATION_CODES.get(key, key)  # (F5, Escape, ArrowDown...: the same as the key's name)


_KEY_NAMES = {'esc': 'Escape', 'escape': 'Escape', 'enter': 'Enter', 'tab': 'Tab', 'down': 'ArrowDown',
              'up': 'ArrowUp', 'left': 'ArrowLeft', 'right': 'ArrowRight', 'space': ' ', 'home': 'Home', 'end': 'End',
              'pageup': 'PageUp', 'pagedown': 'PageDown', 'backspace': 'Backspace', 'delete': 'Delete'}


class Page:
    """A Chromium page (Stroma's webview, the sandbox VS Code's workbench) driven through its DevTools port: synthetic
    pointer and keys go straight into the page and captures come from the page itself, so the user's mouse, keyboard
    and screen are never touched and the window may sit behind others. Coordinates are the page's CSS pixels."""

    def __init__(self, port: int, url_contains: str = ''):
        self.port, self.url_contains = port, url_contains
        self._ws = None
        self._id = 0
        self.events: list[dict] = []  # (DevTools events that arrived while waiting for answers)
        self.x = self.y = 0.0  # (where the synthetic pointer is)

    def _socket(self):
        if self._ws is None:
            import websocket  # (websocket-client)

            try:
                pages = json.load(urllib.request.urlopen(f'http://127.0.0.1:{self.port}/json', timeout=3))
            except OSError as e:
                raise RuntimeError(f'nothing answers on DevTools port {self.port}: see README.md') from e
            page = next(p for p in pages if p.get('type') == 'page' and self.url_contains in p.get('url', ''))
            self._ws = websocket.create_connection(page['webSocketDebuggerUrl'], suppress_origin=True, timeout=30)
        return self._ws

    def send(self, method: str, **params):
        """One DevTools command; its result."""
        ws = self._socket()
        self._id += 1
        ws.send(json.dumps({'id': self._id, 'method': method, 'params': params}))
        while True:
            msg = json.loads(ws.recv())
            if msg.get('id') == self._id:
                if 'error' in msg:
                    raise RuntimeError(f"{method}: {msg['error'].get('message')}")
                return msg.get('result', {})
            if 'method' in msg:
                self.events.append(msg)

    def js(self, expression: str):
        """Evaluates JavaScript in the page and answers its value (JSON-able)."""
        result = self.send('Runtime.evaluate', expression=expression, returnByValue=True, awaitPromise=True)
        if 'exceptionDetails' in result:
            raise RuntimeError(result['exceptionDetails'].get('text', 'script error'))
        return result.get('result', {}).get('value')

    # (reading the page)

    def box(self, selector: str, index: int = 0) -> list[float] | None:
        """An element's box in page coordinates [x, y, w, h], or None when there is none."""
        return self.js(f"""(() => {{ const e = document.querySelectorAll({json.dumps(selector)})[{index}];
            if (!e) return null; const r = e.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; }})()""")

    def centre(self, selector: str, index: int = 0) -> tuple[float, float]:
        b = self.box(selector, index)
        if not b or not b[2]:
            raise LookupError(f'nothing matches {selector!r}')
        return b[0] + b[2] / 2, b[1] + b[3] / 2

    def style(self, selector: str, *props: str, pseudo: str | None = None, index: int = 0) -> dict[str, str] | None:
        """Computed CSS of an element (or its ::before / ::after with `pseudo`)."""
        return self.js(f"""(() => {{ const e = document.querySelectorAll({json.dumps(selector)})[{index}];
            if (!e) return null; const s = getComputedStyle(e, {json.dumps(pseudo)});
            return Object.fromEntries({json.dumps(list(props))}.map(p => [p, s.getPropertyValue(p)])); }})()""")

    def pointer(self, x: float | None = None, y: float | None = None) -> str | None:
        """The pointer the page asks for over (x, y) (default: the synthetic pointer's place): the CSS cursor there,
        'default', 'pointer', 'grab', 'text', 'ew-resize', ... (it decides the shape in both apps)."""
        x, y = (self.x, self.y) if x is None else (x, y)
        return self.js(f"""(() => {{ const e = document.elementFromPoint({x}, {y});
            return e ? getComputedStyle(e).cursor : null; }})()""")

    def element(self, x: float | None = None, y: float | None = None) -> str | None:
        """What is at (x, y): its tag and classes."""
        x, y = (self.x, self.y) if x is None else (x, y)
        return self.js(f"""(() => {{ const e = document.elementFromPoint({x}, {y});
            return e ? e.tagName.toLowerCase() + '.' + [...e.classList].join('.') : null; }})()""")

    def capture(self, x: float = 0, y: float = 0, w: float | None = None, h: float | None = None) -> Image.Image:
        """A capture of part of the page (all of it by default) as the page renders it, in device pixels."""
        import base64
        import io

        if w is None or h is None:
            size = self.js('[innerWidth, innerHeight]')
            w, h = (w or size[0] - x), (h or size[1] - y)
        data = self.send('Page.captureScreenshot', format='png',
                         clip={'x': x, 'y': y, 'width': w, 'height': h, 'scale': 1})['data']
        return Image.open(io.BytesIO(base64.b64decode(data))).convert('RGB')

    # (driving it)

    def move(self, x: float, y: float, settle: float = 0.05, buttons: int = 0) -> None:
        self.x, self.y = x, y
        self.send('Input.dispatchMouseEvent', type='mouseMoved', x=x, y=y, buttons=buttons,
                  button='left' if buttons else 'none')
        time.sleep(settle)

    def down(self, right: bool = False) -> None:
        self.send('Input.dispatchMouseEvent', type='mousePressed', x=self.x, y=self.y,
                  button='right' if right else 'left', buttons=2 if right else 1, clickCount=1)

    def up(self, right: bool = False) -> None:
        self.send('Input.dispatchMouseEvent', type='mouseReleased', x=self.x, y=self.y,
                  button='right' if right else 'left', buttons=0, clickCount=1)

    def click(self, x: float, y: float, right: bool = False, settle: float = 0.3) -> None:
        self.move(x, y, 0.05)
        self.down(right)
        self.up(right)
        time.sleep(settle)

    def drag(self, path: list[tuple[float, float]], step: float = 0.015, settle: float = 0.3) -> None:
        self.move(*path[0], 0.05)
        self.down()
        for p in path[1:]:
            self.move(*p, step, buttons=1)
        self.up()
        time.sleep(settle)

    def native_drag(self, start: tuple[float, float], over: list[tuple[float, float]], look) -> list:
        """A drag the page runs with HTML5 drag and drop (VS Code's lists): DevTools takes the drag over once it
        starts, so it is moved with drag events. Calls `look()` at each point of `over` and answers what it returned;
        the drag is cancelled at the end (nothing dropped)."""
        self.send('Input.setInterceptDrags', enabled=True)
        self.events.clear()
        try:
            self.move(*start, 0.05)
            self.down()
            data = None
            for i in range(1, 8):  # (past the drag threshold, toward the first point)
                self.move(start[0] + (over[0][0] - start[0]) * i / 7, start[1] + (over[0][1] - start[1]) * i / 7, 0.03,
                          buttons=1)
                self.js('1')  # (lets queued events in)
                data = next((e['params']['data'] for e in self.events if e['method'] == 'Input.dragIntercepted'), None)
                if data:
                    break
            if not data:
                raise RuntimeError('the page started no drag')
            seen = []
            self.send('Input.dispatchDragEvent', type='dragEnter', x=over[0][0], y=over[0][1], data=data)
            for x, y in over:
                self.x, self.y = x, y
                for _ in range(3):  # (as a held pointer does: the browser repeats dragover while it waits)
                    self.send('Input.dispatchDragEvent', type='dragOver', x=x, y=y, data=data)
                    time.sleep(0.1)
                seen.append(look())
            self.send('Input.dispatchDragEvent', type='dragCancel', x=self.x, y=self.y, data=data)
            return seen
        finally:
            self.up()
            self.send('Input.setInterceptDrags', enabled=False)

    def keys(self, combo: str, settle: float = 0.15) -> None:
        """A shortcut as VS Code writes it ('Ctrl+Shift+P', 'Escape', 'Down', 'Alt', 'F')."""
        parts = combo.split('+')
        last = parts[-1]
        mods = [_MODIFIERS[m.lower()] for m in parts[:-1]]
        flags = sum(f for _, f in mods)
        if last.lower() in _MODIFIERS:  # (a modifier alone: Alt)
            key, code, text = _MODIFIERS[last.lower()][0], _KEY_CODES[_MODIFIERS[last.lower()][0]], ''
        else:
            key = _KEY_NAMES.get(last.lower(), last)
            if key.startswith('F') and key[1:].isdigit():
                code = 0x6F + int(key[1:])
            else:
                code = _KEY_CODES.get(key, ord(key.upper()) if len(key) == 1 else 0)
            text = key.lower() if len(key) == 1 and not flags & 3 else ''
        for name, f in mods:
            self.send('Input.dispatchKeyEvent', type='rawKeyDown', key=name, code=_code(name),
                      windowsVirtualKeyCode=_KEY_CODES[name], modifiers=f)
        self.send('Input.dispatchKeyEvent', type='keyDown' if text else 'rawKeyDown', key=key, code=_code(key), text=text,
                  windowsVirtualKeyCode=code, modifiers=flags)
        self.send('Input.dispatchKeyEvent', type='keyUp', key=key, code=_code(key), windowsVirtualKeyCode=code,
                  modifiers=flags)
        for name, _ in reversed(mods):
            self.send('Input.dispatchKeyEvent', type='keyUp', key=name, code=_code(name),
                      windowsVirtualKeyCode=_KEY_CODES[name])
        time.sleep(settle)

    def stripes(self, x: float, y: float, w: float, h: float, on: bool = True, z: int = 900) -> None:
        """Lays (or removes) a test pattern of 20 px red / green / blue / white stripes at that page box, under what
        floats above `z` (menus, palette, hovers), for checking translucency; nothing in the code changes."""
        self.js("document.getElementById('parity-stripes')?.remove()")
        if on:
            self.js(f"""(() => {{ const d = document.createElement('div'); d.id = 'parity-stripes';
                d.style.cssText = 'position:fixed;left:{x}px;top:{y}px;width:{w}px;height:{h}px;z-index:{z};' +
                  'pointer-events:none;background:repeating-linear-gradient(90deg,#f00 0 20px,#0f0 20px 40px,' +
                  '#00f 40px 60px,#fff 60px 80px)';
                document.body.append(d); }})()""")


DEVTOOLS_PORT = 9333  # (Stroma: npm run dev:parity)
SANDBOX_PORT = 9334   # (the sandbox VS Code)


class Stroma(App):
    """Stroma's window, plus its page (`.page`, driven in the background) through the DevTools port (dev runs:
    npm run dev:parity). The window-coordinate helpers are for the few checks that need the real screen."""

    def __init__(self):
        super().__init__('stroma')
        self.page = Page(DEVTOOLS_PORT)

    def _origin(self) -> tuple[int, int]:
        """Where the page's (0, 0) is in window coordinates."""
        p = wt.POINT(0, 0)
        user32.ClientToScreen(self.hwnd, ctypes.byref(p))
        left, top, *_ = self.rect()
        return p.x - left, p.y - top

    def box(self, selector: str, index: int = 0) -> tuple[int, int, int, int] | None:
        """An element's box in window coordinates (x, y, w, h), for driving the real window."""
        r = self.page.box(selector, index)
        if r is None:
            return None
        d = self.page.js('devicePixelRatio')
        ox, oy = self._origin()
        return round(r[0] * d + ox), round(r[1] * d + oy), round(r[2] * d), round(r[3] * d)

    def centre(self, selector: str, index: int = 0) -> tuple[int, int]:
        x, y, w, h = self.box(selector, index) or (0, 0, 0, 0)
        if not w:
            raise LookupError(f'nothing matches {selector!r}')
        return x + w // 2, y + h // 2

    def js(self, expression: str):
        return self.page.js(expression)

    def style(self, *args, **kwargs):
        return self.page.style(*args, **kwargs)

    def stripes(self, *args, **kwargs):
        return self.page.stripes(*args, **kwargs)


class CodeSandbox:
    """A private VS Code for checks: its own profile folder (LOCALAPPDATA/stroma-parity) with the user's settings and
    keybindings copied in, so it looks as theirs does, started with a DevTools port and driven in the background
    through `.page`. The user's own VS Code is never touched."""

    EXE = Path.home() / 'AppData/Local/Programs/Microsoft VS Code/Code.exe'
    HOME = Path(os.environ['LOCALAPPDATA']) / 'stroma-parity' / 'vscode-sandbox'  # (outside the repo: Vite watches it)

    def __init__(self):
        self.page = Page(SANDBOX_PORT, 'workbench')

    def running(self) -> bool:
        try:
            urllib.request.urlopen(f'http://127.0.0.1:{SANDBOX_PORT}/json', timeout=1)
            return True
        except OSError:
            return False

    def start(self, wait: float = 45, folder: str | None = None) -> None:
        """Starts it unless it runs (copying the user's settings in first), and waits until its workbench is up. With
        `folder`, it opens that folder (views that need a workspace: Run and Debug's start item needs a launch.json)."""
        import shutil
        import subprocess

        started = None
        before = user32.GetForegroundWindow()
        if not self.running() and (self.EXE.parent / 'new_Code.exe').exists():
            # (while an update waits, VS Code holds its "vscode-updating" mutex and every other instance quits after
            # 30 s: "Code is currently being updated")
            raise RuntimeError('VS Code has an update waiting (new_Code.exe): restart VS Code, then run this again')
        if not self.running():
            user = self.HOME / 'data' / 'User'
            user.mkdir(parents=True, exist_ok=True)
            mine = Path(os.environ['APPDATA']) / 'Code' / 'User'
            for name in ('settings.json', 'keybindings.json'):
                if (mine / name).exists():
                    shutil.copy2(mine / name, user / name)
            # (our own views for parts VS Code only shows through extensions: sandbox-extension/, registered in the
            # extensions folder's list, which is all VS Code reads)
            ext = self.HOME / 'extensions' / 'stroma.stroma-parity-0.0.1'
            shutil.copytree(Path(__file__).parent / 'sandbox-extension', ext, dirs_exist_ok=True)
            (self.HOME / 'extensions' / 'extensions.json').write_text(json.dumps([{
                'identifier': {'id': 'stroma.stroma-parity'}, 'version': '0.0.1', 'relativeLocation': ext.name,
                'location': {'$mid': 1, 'scheme': 'file', 'path': '/' + ext.as_posix(), 'fsPath': str(ext)},
                'metadata': {'source': 'resource', 'installedTimestamp': 0}}]))
            started = subprocess.Popen([str(self.EXE), '--user-data-dir', str(self.HOME / 'data'),
                              '--extensions-dir', str(self.HOME / 'extensions'), f'--remote-debugging-port={SANDBOX_PORT}',
                              '--disable-features=CalculateNativeWinOcclusion', '--disable-renderer-backgrounding',
                              '--disable-background-timer-throttling', '--disable-workspace-trust', '--new-window',
                              '--skip-welcome', '--skip-release-notes', *([folder] if folder else [])],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                             # (a shell inside VS Code inherits ELECTRON_RUN_AS_NODE and VSCODE_* variables, which
                             # would make Code.exe plain Node or attach it to the user's VS Code)
                             env={k: v for k, v in os.environ.items() if not k.startswith(('ELECTRON_', 'VSCODE_'))})
        deadline = time.monotonic() + wait
        while time.monotonic() < deadline:
            try:
                if self.page.js("!!document.querySelector('.monaco-workbench .part.titlebar')"):
                    if started:
                        self._behind(started.pid, before)
                        # (the side bar back, where what ran before left it hidden)
                        if not self.page.js("document.querySelector('.part.sidebar')?.offsetWidth"):
                            self.page.keys('Ctrl+B', settle=0.8)
                    return
            except (RuntimeError, StopIteration, OSError):
                self.page._ws = None
            time.sleep(1)
        raise TimeoutError('the sandbox VS Code did not come up')

    @staticmethod
    def _behind(pid: int, focus) -> None:
        """Puts the sandbox's windows at the bottom of the stack (it keeps rendering there) and gives the focus back."""
        found = []

        @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
        def each(hwnd, _):
            owner = wt.DWORD()
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
            if owner.value == pid and user32.IsWindowVisible(hwnd):
                found.append(hwnd)
            return True

        user32.EnumWindows(each, 0)
        for hwnd in found:
            user32.SetWindowPos(hwnd, wt.HWND(1), 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010)  # (HWND_BOTTOM; no size, move, activate)
        if focus:
            user32.SetForegroundWindow(focus)

    def stop(self) -> None:
        """Closes it (only it: through its own DevTools connection)."""
        try:
            self.page.send('Browser.close')
        except Exception:  # noqa: BLE001 (closing drops the connection before it answers)
            pass
        self.page._ws = None


def stripes_image(path: str | os.PathLike, w: int = 900, h: int = 700) -> Path:
    """The same stripes as a PNG, to open in VS Code (`code -r <path>`) and hold its menus over."""
    img = Image.new('RGB', (w, h))
    colours = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 255)]
    for x in range(w):
        img.paste(colours[(x // 20) % 4], (x, 0, x + 1, h))
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    img.save(path)
    return Path(path)


# --- Comparing

def channel_ranges(img: Image.Image, box: tuple[int, int, int, int], below: int = 256) -> list[tuple[int, int]]:
    """Per channel (R, G, B), the lowest and highest value in `box` (x0, y0, x1, y1), over pixels darker than `below`
    (to leave out text): how much of what is behind a translucent surface shows through."""
    px = [p for p in img.crop(box).getdata() if max(p) < below]
    return [(min(p[c] for p in px), max(p[c] for p in px)) for c in range(3)] if px else []


def edge_profile(over: Image.Image, under: Image.Image, y: int, x0: int, x1: int) -> list[int]:
    """Along row `y`, how much a capture with a surface open (`over`) differs from the same place without it
    (`under`), per pixel (red channel): the border, then any shadow fading out."""
    return [over.getpixel((x, y))[0] - under.getpixel((x, y))[0] for x in range(x0, x1)]


def side_by_side(images: list[Image.Image], labels: list[str], path: str | os.PathLike, scale: int = 1) -> Path:
    """The images in a column, each under its label, scaled up `scale` times (nearest neighbour), saved as PNG."""
    from PIL import ImageDraw

    imgs = [i.resize((i.width * scale, i.height * scale), Image.NEAREST) for i in images]
    width = max(i.width for i in imgs)
    out = Image.new('RGB', (width, sum(i.height + 18 for i in imgs)), (255, 0, 255))
    y = 0
    draw = ImageDraw.Draw(out)
    for img, label in zip(imgs, labels):
        draw.rectangle((0, y, width, y + 17), fill=(0, 0, 0))
        draw.text((4, y + 3), label, fill=(255, 255, 255))
        out.paste(img, (0, y + 18))
        y += img.height + 18
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    out.save(path)
    return path
