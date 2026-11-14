"""Title bar: heights, colours and each control's hover, Stroma against VS Code (issue #16 / #17).

For every kind of control (a menu title, the command center, a back arrow, a layout toggle, a window button) it
captures the control at rest and hovered, and measures the hover: its box (from the pixels that changed), its colour,
whether its corners are rounded, the pointer over it. Plus the bar's height and background, active.

VS Code's positions are its window's as laid out now (pass others if yours differ):
    python tools/parity/checks/titlebar.py
"""
import sys
import time
from pathlib import Path

from PIL import ImageChops

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import OUT, App, InputLock, Stroma, side_by_side  # noqa: E402

stroma, code = Stroma(), App('Code')
PAD = 8  # (captured around each control)

# VS Code's controls in its window (measured from a capture; window-relative, the outer corner as 0,0)
CODE = {
    'menu title': (97, 18),        # Edit
    'command center': (1000, 18),  # inside the search box
    'back arrow': (825, 18),
    'layout toggle': (2074, 18),   # Toggle Primary Side Bar
    'window button': (2163, 18),   # Minimise
}
STROMA_SELECTORS = {
    'menu title': ('.menubar .menu', 1),
    'command center': ('.command-center-center', 0),
    'back arrow': ('.command-center .action', 0),
    'layout toggle': ('.layout .action', 0),
    'window button': ('.controls button', 0),
}


def hover_box(app, x, y, rows, half=40):
    """At rest and hovered around (x, y): the changed pixels' box (relative to the capture), its colour at the
    centre, its corner pixel, the pointer, and both captures."""
    box = (int(x - half), 0, half * 2, 40)
    app.move(x, 300 if y < 100 else y - 200, 0.4)
    rest = app.grab(*box)
    pointer = app.pointer_at(x, y, settle=0.6)
    hot = app.grab(*box)
    # (only the bar's own rows: a tooltip appearing below it isn't the hover)
    diff = ImageChops.difference(rest, hot).convert('L').point(lambda v: 255 if v > 6 else 0).crop((0, 0, half * 2, rows))
    bb = diff.getbbox()
    if not bb:
        return {'pointer': pointer, 'hover': 'none'}, rest, hot
    l, t, r, b = bb
    corner = hot.getpixel((l, t))
    # (a sample inside the hover box but off the icon / text: near its left edge, middle row)
    fill = hot.getpixel((l + 2, (t + b) // 2))
    return {'pointer': pointer, 'hover size': (r - l, b - t), 'hover top': t, 'fill': fill,
            'corner': corner, 'rest under fill': rest.getpixel((l + 2, (t + b) // 2))}, rest, hot


def bar(app, x):
    """The bar's height (where the column at x stops being the bar's colour) and its colour."""
    img = app.grab(x, 0, 1, 80)
    colour = img.getpixel((0, 20))
    h = next((y for y in range(20, 80) if img.getpixel((0, y)) != colour), None)
    return colour, h


report = {}
images = []
with InputLock():
    stroma.front()
    report['stroma bar colour, height'] = bar(stroma, 330)
    rows = report['stroma bar colour, height'][1]
    for name, (sel, i) in STROMA_SELECTORS.items():
        x, y = stroma.centre(sel, i)
        m, rest, hot = hover_box(stroma, x, y, rows)
        report[f'stroma {name}'] = m
        images += [rest, hot]
    stroma.move(900, 500)

    code.front()
    report['code bar colour, height'] = bar(code, 700)
    rows = report['code bar colour, height'][1]
    for name, (x, y) in CODE.items():
        m, rest, hot = hover_box(code, x, y, rows)
        report[f'code {name}'] = m
        images += [rest, hot]
    code.move(1500, 700)



def window_button(app, x, y):
    """A window button's colour over time: hovering in (fade), pressed, leaving (sampled off the glyph)."""
    app.move(x, 300, 0.5)
    t0 = time.perf_counter()
    app.move(x, y, 0)
    fade = [(round((time.perf_counter() - t0) * 1000), app.grab(x - 15, 28, 1, 1).getpixel((0, 0))) for _ in range(8)]
    time.sleep(0.4)
    app.down()
    time.sleep(0.3)
    pressed = app.grab(x - 15, 28, 1, 1).getpixel((0, 0))
    app.move(x, 300, 0)
    app.up()  # (released away from the button: nothing happens)
    time.sleep(0.05)
    left = app.grab(x - 15, 28, 1, 1).getpixel((0, 0))
    time.sleep(0.3)
    return {'fade in': [f'{t}ms {p[0]},{p[1]},{p[2]}' for t, p in fade[::2]], 'pressed': pressed, '50ms after leaving': left}


def top_rows(app, x):
    col = app.grab(x, 0, 1, 40)
    return [col.getpixel((0, y))[0] for y in range(38)]


with InputLock():
    stroma.front()
    report['stroma top rows'] = top_rows(stroma, 330)
    report['stroma minimise'] = window_button(stroma, *stroma.centre('.controls button', 0))
    report['stroma close'] = window_button(stroma, *stroma.centre('.controls button', 2))
    stroma.move(900, 500)
    code.front()
    report['code top rows'] = top_rows(code, 700)
    report['code minimise'] = window_button(code, *CODE['window button'])
    report['code close'] = window_button(code, CODE['window button'][0] + 93, 18)
    code.move(1500, 700)

for k, v in report.items():
    print(f'{k:26} {v}')
labels = [f'{app} {n} {s}' for app in ('Stroma', 'VS Code') for n in CODE for s in ('rest', 'hover')]
print('captures:', side_by_side(images, labels, OUT / 'titlebar.png', scale=3))
