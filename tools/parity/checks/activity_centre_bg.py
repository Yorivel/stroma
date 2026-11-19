"""Where the activity bar's highlight box and the icon in it sit, from the pixels (issue #16): for the selected item
and a hovered one, in both apps. The box = pixels of the fill colour, the icon = the glyph's bright pixels; both as
offsets inside the 36 px item, and the gap above / below / left / right of the icon inside the box.

    python tools/parity/checks/activity_centre_bg.py
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page, side_by_side  # noqa: E402

SEL = {
    'stroma': dict(checked='nav.activity .items:not(.global) button.checked',
                   other='nav.activity .items:not(.global) button:not(.checked)', gear='nav.activity .items.global button'),
    'code': dict(checked='.part.activitybar .composite-bar .action-item.checked',
                 other='.part.activitybar .composite-bar .action-item:not(.checked)',
                 gear='.part.activitybar .action-item'),
}


def box_of(page, sel):
    return page.js(f"(() => {{ const e = [...document.querySelectorAll({json.dumps(sel)})].filter(e => e.getBoundingClientRect().width).pop(); if (!e) return null; const b = e.getBoundingClientRect(); return [b.left, b.top, b.width, b.height]; }})()")


def measure(page, item, label):
    x, y, w, h = item
    img = page.capture(x, y, w, h).convert('RGB')
    W, H = img.size
    bar = img.getpixel((0, H - 1))  # (the bar under the item's corner)
    px = [[img.getpixel((i, j)) for i in range(W)] for j in range(H)]
    fill = [(i, j) for j in range(H) for i in range(W) if max(px[j][i]) < 140 and sum(abs(a - b) for a, b in zip(px[j][i], bar)) > 9]
    glyph = [(i, j) for j in range(H) for i in range(W) if min(px[j][i]) > 120]

    def bbox(p):
        return (min(a for a, _ in p), min(b for _, b in p), max(a for a, _ in p), max(b for _, b in p)) if p else None
    fb, gb = bbox(fill), bbox(glyph)
    out = {'item': [round(v) for v in item], 'box': fb, 'icon': gb}
    if fb and gb:
        out['icon inside box: left, right, top, bottom gaps'] = (gb[0] - fb[0], fb[2] - gb[2], gb[1] - fb[1], fb[3] - gb[3])
        out['centres (box, icon)'] = (((fb[0] + fb[2]) / 2, (fb[1] + fb[3]) / 2), ((gb[0] + gb[2]) / 2, (gb[1] + gb[3]) / 2))
    return out, img.resize((W * 8, H * 8), 0)


stroma = Page(DEVTOOLS_PORT)
sb = CodeSandbox()
sb.start()
sb.page.keys('Ctrl+Shift+E', settle=0.8)  # (a view open, so one item is selected)
shots, names = [], []
for name, page in (('stroma', stroma), ('code', sb.page)):
    page.move(400, 400, 0.3)
    b = box_of(page, SEL[name]['checked'])
    r, img = measure(page, b, 'checked')
    print(f'== {name} selected item: {r}')
    shots.append(img), names.append(f'{name} selected')
    for kind in ('other', 'gear'):
        b = box_of(page, SEL[name][kind])
        page.move(b[0] + b[2] / 2, b[1] + b[3] / 2, 0.6)
        r, img = measure(page, b, kind)
        print(f'== {name} {kind} hovered: {r}')
        shots.append(img), names.append(f'{name} {kind} hovered')
        page.move(400, 400, 0.3)
print(side_by_side(shots, names, OUT / 'activity_centre.png'))
