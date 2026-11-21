"""The window's own buttons while a modal is open (issue #21), in Stroma and the sandbox VS Code, ON SCREEN: VS Code's
are drawn by Windows (the window controls overlay), outside the page, so only a screen capture sees them. Each window
comes to the front in turn (the user's keyboard and mouse locked meanwhile), its top-right corner is captured as it
is, with the pointer on Close and on Minimise; the pointer and the foreground window go back afterwards.

    python tools/parity/checks/modal_window_buttons.py [--closed]
(--closed: the same with both modals closed, for the undimmed buttons)
-> numbers, and tools/parity/out/modal_window_buttons[_closed].png (Stroma above, VS Code below; normal, Close hovered,
   Minimise hovered)
"""
import ctypes
import subprocess
import sys
import time
from ctypes import wintypes as wt
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, App, CodeSandbox, InputLock, Page, Stroma, user32  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parent))
from modal_bg import is_open, open_modal  # noqa: E402

W, H = 140, 34  # (the three caption buttons: 46 px each, from the window's top edge)


def sandbox_window() -> App:
    """The sandbox VS Code's main window (by its main process: never the user's own VS Code)."""
    out = subprocess.run(['powershell', '-NoProfile', '-Command',
                          "(Get-CimInstance Win32_Process -Filter \"Name='Code.exe'\" | Where-Object { $_.CommandLine "
                          "-like '*stroma-parity*' -and $_.CommandLine -notlike '*--type=*' }).ProcessId"],
                         capture_output=True, text=True).stdout.split()
    pid = int(out[0])
    found = []

    @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def each(hwnd, _):
        owner = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd) and user32.GetWindowTextLengthW(hwnd):
            r = wt.RECT()
            user32.GetWindowRect(hwnd, ctypes.byref(r))
            found.append(((r.right - r.left) * (r.bottom - r.top), hwnd))
        return True

    user32.EnumWindows(each, 0)
    app = App.__new__(App)
    app.process = 'Code'
    app.hwnd = max(found)[1]
    return app


def corner(app: App) -> list[Image.Image]:
    """The top-right corner: as it is, Close hovered, Minimise hovered."""
    left, top, right, bottom = app.rect()
    w = right - left
    shots = []
    app.move(w - W - 200, 200, settle=0.6)  # (the pointer away from the buttons)
    shots.append(app.grab(w - W, 0, W, H))
    for x in (w - 23, w - W + 23):
        app.move(x, 15, settle=0.6)
        shots.append(app.grab(w - W, 0, W, H))
    app.move(w - W - 200, 200, settle=0.3)
    return shots


def describe(name: str, shots: list[Image.Image]) -> None:
    for label, img in zip(('normal', 'close hovered', 'minimise hovered'), shots):
        close_bg = img.getpixel((W - 40, 4))
        glyph = max((img.getpixel((x, y)) for x in range(W - 30, W - 16) for y in range(10, 24)), key=sum)
        min_bg = img.getpixel((10, 4))
        print(f'   {name:6} {label:17} close bg {close_bg[:3]}, close glyph peak {glyph[:3]}, minimise bg {min_bg[:3]}')


stroma_page = Page(DEVTOOLS_PORT)
sb = CodeSandbox()
sb.start()
CLOSED = '--closed' in sys.argv
for name, page in (('stroma', stroma_page), ('code', sb.page)):
    if CLOSED and is_open(page, name):
        page.keys('Escape', settle=0.4)
    elif not CLOSED and not is_open(page, name):
        open_modal(page, name)

before = user32.GetForegroundWindow()
pt = wt.POINT()
user32.GetCursorPos(ctypes.byref(pt))
results = {}
try:
    with InputLock(40):
        for name, app in (('stroma', Stroma()), ('code', sandbox_window())):
            app.front(settle=0.8)
            results[name] = corner(app)
finally:
    user32.SetCursorPos(pt.x, pt.y)
    user32.SetForegroundWindow(before)

for name, shots in results.items():
    describe(name, shots)
sheet = Image.new('RGB', (W * 3 + 20, H * 2 + 10), 'magenta')
for row, name in enumerate(('stroma', 'code')):
    for col, img in enumerate(results[name]):
        sheet.paste(img.convert('RGB'), (col * (W + 10), row * (H + 10)))
sheet = sheet.resize((sheet.width * 3, sheet.height * 3), Image.NEAREST)
out = OUT / f"modal_window_buttons{'_closed' if CLOSED else ''}.png"
sheet.save(out)
print('wrote', out)
