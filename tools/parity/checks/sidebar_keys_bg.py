"""Side bar behaviour, in the background (issue #17 / #18): a click on the checked activity item, keys in the
activity bar, a click on a section header (and its motion), the sash (drag wider, double-click, drag below the
minimum). Puts each app back as it was.

    python tools/parity/checks/sidebar_keys_bg.py
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, CodeSandbox, Page  # noqa: E402

APPS = {
    'stroma': dict(checked='.activity button.checked', items='.activity .items:not(.global) button', side='.sidebar',
                   header='.sidebar .pane-header', body='.sidebar .pane-body', sash='.sash'),
    'code': dict(checked='.part.activitybar .composite-bar .action-item.checked',
                 items='.part.activitybar .composite-bar .action-item', side='.part.sidebar',
                 header='.part.sidebar .pane-header', body='.part.sidebar .pane-body', sash='.monaco-sash.vertical'),
}

STATE = r"""(sel => { const side = document.querySelector(sel.side), b = side?.getBoundingClientRect();
  const a = document.activeElement, items = [...document.querySelectorAll(sel.items)];
  return { side: b && b.width && getComputedStyle(side).display !== 'none' ? Math.round(b.width) : 'hidden',
           focus: items.indexOf(a.closest?.('button, .action-label') || a), checked: items.findIndex(i => i.matches(sel.checked) || i.closest('.checked')) }; })"""


def run(name, page, sel):
    out = {}
    st = lambda: page.js(f'({STATE})({json.dumps(sel)})')  # noqa: E731
    page.keys('Escape')
    page.move(700, 600, 0.2)
    if st()['side'] == 'hidden':  # (a run that stopped half-way)
        page.click(*page.centre(sel['checked']), settle=0.6)
    out['start'] = st()
    page.click(*page.centre(sel['checked']), settle=0.6)
    out['click the checked item'] = st()
    page.click(*page.centre(sel['checked'] if st()['side'] != 'hidden' else sel['items']), settle=0.6)
    out['click it again'] = st()
    page.js(f"document.querySelectorAll({json.dumps(sel['items'])})[0].focus()")
    seq = []
    for key in ('Up', 'Down', 'Down', 'Up', 'End', 'Down', 'Up', 'Right', 'Left', 'Home'):
        page.keys(key, settle=0.2)
        seq.append(f"{key}: {st()['focus']}")
    out['keys (focused index)'] = seq
    page.js('document.activeElement.blur()')

    # a section header: toggle, motion
    # (in a view that has two of them)
    count = f"document.querySelectorAll({json.dumps(sel['header'])}).length"
    for i in range(page.js(f"document.querySelectorAll({json.dumps(sel['items'])}).length")):
        if page.js(count) > 1:
            break
        page.js(f"document.querySelectorAll({json.dumps(sel['items'])})[{i}].click()")
        time.sleep(0.6)
    h = page.box(sel['header'], 1)
    exp = lambda: page.js(f"document.querySelectorAll({json.dumps(sel['header'])})[1].getAttribute('aria-expanded')")  # noqa: E731
    before = exp()
    page.click(h[0] + 100, h[1] + 14, settle=0.03)
    anims = page.js(f"[...document.querySelector({json.dumps(sel['side'])}).getAnimations({{subtree: true}})].map(a => [a.transitionProperty || a.animationName, a.effect.getTiming().duration, a.effect.getTiming().easing, (a.effect.target.className || '').toString().slice(0, 30)])")
    time.sleep(0.5)
    out['header click'] = f'{before} -> {exp()}; motion {anims}'
    page.click(h[0] + 100, page.box(sel['header'], 1)[1] + 14, settle=0.5)
    out['header click again'] = exp()

    # the sash
    side = page.box(sel['side'])
    sashes = page.js(f"[...document.querySelectorAll({json.dumps(sel['sash'])})].map(s => {{ const b = s.getBoundingClientRect(); return [b.left + b.width / 2, b.top + b.height / 2, b.width]; }})")
    sx, sy, _ = min(sashes, key=lambda s: abs(s[0] - (side[0] + side[2])))
    page.drag([(sx, sy), (sx + 20, sy), (sx + 100, sy)], step=0.02, settle=0.5)
    out['drag 100 wider'] = st()['side']
    sx = page.box(sel['side'])[0] + page.box(sel['side'])[2] + 2
    page.click(sx, sy, settle=0.05)
    page.click(sx, sy, settle=0.6)
    page.send('Input.dispatchMouseEvent', type='mousePressed', x=sx, y=sy, button='left', buttons=1, clickCount=2)
    page.send('Input.dispatchMouseEvent', type='mouseReleased', x=sx, y=sy, button='left', buttons=0, clickCount=2)
    time.sleep(0.6)
    out['double-click'] = st()['side']
    sx = page.box(sel['side'])[0] + page.box(sel['side'])[2] + 2
    path = [(sx - d, sy) for d in range(0, 260, 10)]
    page.move(*path[0], 0.05)
    page.down()
    trace = []
    for x, y in path[1:]:
        page.move(x, y, 0.03, buttons=1)
        trace.append(st()['side'])
    page.up()
    time.sleep(0.5)
    out['drag 250 narrower (width along the way)'] = trace[::3] + [st()['side']]
    sashes = page.js(f"[...document.querySelectorAll({json.dumps(sel['sash'])})].map(s => {{ const b = s.getBoundingClientRect(); return [b.left + b.width / 2, b.width]; }}).filter(s => s[1] && s[0] < 400)")
    out['sashes left of 400 px now (x, width)'] = sashes
    if sashes:
        out['pointer at that sash'] = page.pointer(sashes[0][0], sy)
    # back
    if st()['side'] == 'hidden':
        page.click(*page.centre(sel['items']), settle=0.5)
    out['end'] = st()
    return out


sandbox = CodeSandbox()
sandbox.start()
results = {name: run(name, page, APPS[name]) for name, page in (('stroma', Page(DEVTOOLS_PORT)), ('code', sandbox.page))}
for key in results['stroma']:
    print(f'== {key}')
    for name in ('stroma', 'code'):
        print(f'  {name}: {results[name].get(key)}')
