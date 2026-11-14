"""Hovers (tooltips), in the background (issue #16 / #17 / #18).

In four places per app (activity bar, a title bar button, a side bar title button, a status bar item): how long
until it shows, where (side, gap to the element, alignment), its box (corners, border, background, padding, font,
shadow, width), its pointer, the fade; then the warm-up (the next one within 200 ms shows at once), and hiding (on
leaving, on a key).

    python tools/parity/checks/hovers_bg.py
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page, side_by_side  # noqa: E402

PLACES = {
    'stroma': {'activity bar': ('.activity .items:not(.global) button', 1),
               'title bar button': ('.titlebar [aria-label^="Hide the side bar"], .titlebar [aria-label^="Show the side bar"], .titlebar .layout button', 0),
               'side bar title button': ('.sidebar > .title .icon-button', 0),
               'status bar item': ('.status .item', 1)},
    'code': {'activity bar': ('.part.activitybar .composite-bar .action-item', 1),
             'title bar button': ('.titlebar-right .layout-dropdown-container .action-label, .titlebar-right .action-toolbar-container .action-label', 0),
             'side bar title button': ('.part.sidebar > .composite.title .title-actions .action-label', 0),
             'status bar item': ('.part.statusbar .statusbar-item-label', 1)},
}

HOVER = r"""(() => {
  const c = [...document.querySelectorAll('.workbench-hover-container')].find(e => e.getBoundingClientRect().width && !e.hidden && getComputedStyle(e).display !== 'none' && getComputedStyle(e).visibility !== 'hidden');
  if (!c) return null;
  const h = c.querySelector('.workbench-hover'), p = c.querySelector('.workbench-hover-pointer');
  const b = h.getBoundingClientRect(), s = getComputedStyle(h), pb = p?.getBoundingClientRect();
  const glass = getComputedStyle(h, '::before');
  return { box: [b.left, b.top, b.width, b.height].map(v => Math.round(v * 10) / 10), text: h.textContent.trim().slice(0, 30),
           classes: c.className.replace('workbench-hover-container', '').trim(),
           radius: s.borderTopLeftRadius, border: s.borderTopWidth + ' ' + s.borderTopColor, bg: s.backgroundColor,
           glass: glass.content !== 'none' ? glass.backgroundColor + ' ' + glass.backdropFilter : null,
           padding: s.padding, font: s.fontSize + '/' + s.lineHeight, color: s.color, shadow: s.boxShadow, maxWidth: s.maxWidth,
           pointer: pb && pb.width ? [pb.left, pb.top, pb.width, pb.height].map(v => Math.round(v * 10) / 10).concat([getComputedStyle(p).transform]) : null,
           opacity: getComputedStyle(c).opacity,
           animations: c.getAnimations({ subtree: true }).map(a => [a.animationName || a.transitionProperty, a.effect.getTiming().duration]) };
})()"""


def wait_hover(page, limit=2.5):
    t0 = time.monotonic()
    while time.monotonic() - t0 < limit:
        h = page.js(HOVER)
        if h:
            return round(time.monotonic() - t0, 2), h
        time.sleep(0.03)
    return None, None


def run(name, page):
    out, shots = {}, []
    page.keys('Escape')
    for place, (sel, index) in PLACES[name].items():
        page.move(700, 450, 0.2)
        time.sleep(0.5)  # (cold)
        b = page.box(sel, index)
        if not b:
            out[place] = 'not found'
            continue
        page.move(b[0] + b[2] / 2, b[1] + b[3] / 2, 0)
        delay, h = wait_hover(page)
        if not h:
            out[place] = 'no hover'
            continue
        time.sleep(0.25)
        h = page.js(HOVER)
        x, y, w, hh = h['box']
        gap = {'above': round(b[1] - (y + hh), 1), 'below': round(y - (b[1] + b[3]), 1), 'right': round(x - (b[0] + b[2]), 1)}
        side = max(gap, key=lambda k: gap[k] if gap[k] > -1 else -99)
        out[place] = {'delay': delay, 'side': side, 'gap': gap[side],
                      'centre offset': round((x + w / 2) - (b[0] + b[2] / 2), 1) if side != 'right' else round((y + hh / 2) - (b[1] + b[3] / 2), 1),
                      **{k: h[k] for k in ('text', 'classes', 'radius', 'border', 'bg', 'glass', 'padding', 'font', 'color', 'shadow', 'maxWidth', 'opacity', 'animations')},
                      'size': [w, hh],
                      'pointer': h['pointer'] and [round(h['pointer'][0] - b[0], 1), round(h['pointer'][1] - b[1], 1)] + h['pointer'][2:]}
        shots.append(page.capture(min(x, b[0]) - 8, min(y, b[1]) - 8, max(x + w, b[0] + b[2]) - min(x, b[0]) + 16,
                                  max(y + hh, b[1] + b[3]) - min(y, b[1]) + 16).resize((0, 0)) if False else
                     page.capture(min(x, b[0]) - 8, min(y, b[1]) - 8, max(x + w, b[0] + b[2]) - min(x, b[0]) + 16,
                                  max(y + hh, b[1] + b[3]) - min(y, b[1]) + 16))

    # leaving, coming back, the next item, keys
    sel, index = PLACES[name]['activity bar']
    a, n = page.box(sel, index), page.box(sel, index + 1)

    def shown_on(box):
        page.move(700, 450, 0.7)
        page.move(box[0] + box[2] / 2, box[1] + box[3] / 2, 0)
        wait_hover(page)

    shown_on(a)
    page.move(700, 450, 0)
    t0 = time.monotonic()
    while page.js(HOVER) and time.monotonic() - t0 < 2:
        time.sleep(0.01)
    out['leaving: hidden after (s)'] = round(time.monotonic() - t0, 2)
    shown_on(a)
    page.move(700, 450, 0.1)
    page.move(a[0] + a[2] / 2, a[1] + a[3] / 2, 0.5)
    out['leaving for 0.1 s and coming back'] = 'shown' if page.js(HOVER) else 'hidden'
    shown_on(a)
    page.move(n[0] + n[2] / 2, n[1] + n[3] / 2, 0)
    delay, h = wait_hover(page)
    out['straight onto the next item: shows after'] = delay
    for key in ('Shift', 'Control', 'A', 'Escape'):
        shown_on(n)
        page.keys(key, settle=0.2)
        out[f'key {key}'] = 'hidden' if page.js(HOVER) is None else 'still shown'
    page.move(700, 450, 0.6)
    page.move(n[0] + n[2] / 2, n[1] + n[3] / 2, 0)
    wait_hover(page)
    page.down()
    time.sleep(0.15)
    out['after pressing'] = 'hidden' if page.js(HOVER) is None else 'still shown'
    page.send('Input.dispatchMouseEvent', type='mouseMoved', x=700, y=450, buttons=1, button='left')
    page.up()
    time.sleep(0.4)
    # (put the activity bar back: the press may have switched views)
    page.click(*page.centre(sel, 0), settle=0.4) if page.js(f"!document.querySelectorAll({json.dumps(sel)})[0].matches('.checked, :has(.checked)')") else None
    page.move(700, 450, 0.3)
    return out, side_by_side(shots, list(PLACES[name]), OUT / f'hovers_{name}.png')


sandbox = CodeSandbox()
sandbox.start()
results, images = {}, []
for name, page in (('stroma', Page(DEVTOOLS_PORT)), ('code', sandbox.page)):
    r, img = run(name, page)
    results[name] = r
    images.append(img)
for key in results['stroma']:
    print(f'== {key}')
    for name in ('stroma', 'code'):
        print(f'  {name}: {results[name].get(key)}')
print('captures:', [str(p) for p in images])
