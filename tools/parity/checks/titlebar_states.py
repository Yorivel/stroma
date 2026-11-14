"""Title bar, part 2: the inactive window, the search box's details, pressed / open states, Alt, the right-click menu
(issue #16 / #17). Prints the numbers and writes side-by-side captures to out/titlebar_states.png.

    python tools/parity/checks/titlebar_states.py
"""
import sys
import time
import tkinter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import OUT, App, InputLock, Stroma, keys, side_by_side  # noqa: E402

stroma, code = Stroma(), App('Code')

# VS Code's parts in its window as laid out now (window-relative)
CODE = {'menus': (40, 0, 380, 34), 'title': (97, 18), 'box': (869, 7, 597, 24), 'back': (825, 18),
        'forward': (852, 18), 'layout': (2074, 18), 'minimise': (2163, 18), 'empty': (600, 18)}


def stroma_parts():
    mx, my, mw, mh = stroma.box('.menubar')
    bx, by, bw, bh = stroma.box('.command-center-center')
    return {'menus': (mx - 4, 0, mw + 8, 34), 'title': stroma.centre('.menubar .menu', 1), 'box': (bx, by, bw, bh),
            'back': stroma.centre('.command-center .action', 0), 'forward': stroma.centre('.command-center .action', 1),
            'layout': stroma.centre('.layout .action', 0), 'minimise': stroma.centre('.controls button', 0),
            'empty': (330, 18)}


def peak(img):
    """The brightest pixel (text and glyph colour)."""
    return max(img.getdata(), key=sum)


def box_edges(app, box):
    """The search box's border colour, its rows (top / bottom border) and the label's peak colour."""
    x, y, w, h = box
    col = app.grab(x + 40, 0, 1, 40)
    bar = col.getpixel((0, 2))
    rows = [r for r in range(40) if col.getpixel((0, r)) != bar]
    row = app.grab(x - 3, y + h // 2, 8, 1)
    border = max((row.getpixel((i, 0)) for i in range(8)), key=sum)
    label = peak(app.grab(x + 8, y + 4, 120, h - 8))
    return {'border': border, 'rows': (min(rows), max(rows)) if rows else None, 'label peak': label}


def glyph(app, centre):
    x, y = centre
    return peak(app.grab(x - 8, y - 8, 16, 16))


def measure(app, parts):
    return {
        'bar': app.grab(*parts['empty'], 1, 1).getpixel((0, 0)),
        'menu text peak': peak(app.grab(*parts['menus'])),
        'search box': box_edges(app, parts['box']),
        'back glyph': glyph(app, parts['back']),
        'forward glyph': glyph(app, parts['forward']),
        'layout glyph': glyph(app, parts['layout']),
        'minimise glyph': glyph(app, parts['minimise']),
    }


report, images, labels = {}, [], []


def shot(app, name, box):
    images.append(app.grab(*box))
    labels.append(name)


def focus_elsewhere():
    """A tiny window of ours takes the focus: both apps show as inactive, and stay where they are."""
    root = tkinter.Tk()
    root.geometry('80x30+10+10')
    root.update()
    hwnd = int(root.frame(), 16)
    holder = App.__new__(App)
    holder.process, holder.hwnd = 'python', hwnd
    holder.front(0.5)
    return root


sparts = stroma_parts()
with InputLock():
    # Active
    stroma.front()
    stroma.move(900, 500)
    report['stroma active'] = measure(stroma, sparts)
    shot(stroma, 'Stroma active', (0, 0, 1456, 36))
    code.front()
    code.move(1500, 700)
    report['code active'] = measure(code, CODE)
    shot(code, 'VS Code active (left)', (0, 0, 1456, 36))
    shot(code, 'VS Code active (right)', (831, 0, 1456, 36))

    # Inactive: each app in front of the other, then focus elsewhere
    stroma.front()
    root = focus_elsewhere()
    report['stroma inactive'] = measure(stroma, sparts)
    shot(stroma, 'Stroma inactive', (0, 0, 1456, 36))
    root.destroy()
    code.front()
    root = focus_elsewhere()
    report['code inactive'] = measure(code, CODE)
    shot(code, 'VS Code inactive (left)', (0, 0, 1456, 36))
    shot(code, 'VS Code inactive (right)', (831, 0, 1456, 36))
    root.destroy()

    # Pressed / open: a menu title with its menu open, the layout toggle held (released away: nothing toggles)
    for app, parts, name in ((stroma, sparts, 'stroma'), (code, CODE, 'code')):
        app.front()
        tx, ty = parts['title']
        app.click(tx, ty, settle=0.6)
        report[f'{name} open title fill'] = app.grab(tx - 14, ty - 8, 1, 1).getpixel((0, 0))
        keys('Escape')
        keys('Escape')
        lx, ly = parts['layout']
        app.move(lx, ly, 0.6)
        app.down()
        time.sleep(0.3)
        report[f'{name} layout pressed fill'] = app.grab(lx - 9, ly, 1, 1).getpixel((0, 0))
        app.move(lx, 300, 0.1)
        app.up()
        time.sleep(0.3)

        # Alt alone: the access letters underlined, the first title focused
        app.move(lx, 300, 0.2)
        keys('Alt')
        time.sleep(0.4)
        mx, _, mw, _ = parts['menus']
        shot(app, f'{name} after Alt', (mx, 0, mw, 34))
        keys('Escape')
        time.sleep(0.2)

        # Right-click on the empty title bar
        ex, ey = parts['empty']
        app.click(ex, ey, right=True, settle=0.7)
        app.move(ex, 300, 0.3)
        shot(app, f'{name} title bar right-click', (ex - 20, 0, 320, 160))
        keys('Escape')
        time.sleep(0.3)
    code.move(1500, 700)

for k, v in report.items():
    print(f'{k:26} {v}')
print('captures:', side_by_side(images, labels, OUT / 'titlebar_states.png'))
