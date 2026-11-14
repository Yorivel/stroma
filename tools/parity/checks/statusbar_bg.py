"""The status bar, in the background (issue #16 / #17 / #18).

Per app: the bar (place, height, padding, colour, shadow, corners), its items (box, padding, margin, corners, font,
icon size, the gap between icon and text), hover and pressed fills, pointers, the colour transition, and an item's
hover (delay, place, pointer, look). The sandbox opens a folder so its bar is blue, as Stroma's with a game set up.
Writes captures to out/statusbar_<app>.png.

    python tools/parity/checks/statusbar_bg.py
"""
import json
import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page, side_by_side  # noqa: E402

APPS = {
    'stroma': dict(bar='.status', item='.status .item', hover='.monaco-hover, .hover, [role=tooltip]'),
    'code': dict(bar='.part.statusbar', item='.part.statusbar .statusbar-item:not(.hidden) > .statusbar-item-label',
                 hover='.workbench-hover, .monaco-hover'),
}

SNAPSHOT = r"""(sel => {
  const pick = (e, ...props) => { if (!e) return null; const s = getComputedStyle(e); return Object.fromEntries(props.map(p => [p, s.getPropertyValue(p)])); };
  const bar = document.querySelector(sel.bar), bb = bar.getBoundingClientRect();
  const items = [...document.querySelectorAll(sel.item)].filter(e => e.getBoundingClientRect().width);
  return {
    bar: { box: [bb.left, bb.top, bb.width, bb.height].map(Math.round), bottomGap: Math.round(innerHeight - bb.bottom),
           ...pick(bar, 'padding-top', 'padding-left', 'padding-right', 'background-color', 'box-shadow', 'border-top-left-radius', 'border-bottom-left-radius', 'transition', 'font-size', 'color') },
    items: items.map(e => {
      const b = e.getBoundingClientRect(), icon = e.querySelector('.codicon'), ib = icon?.getBoundingClientRect();
      const host = e.closest('.statusbar-item') || e;
      return { text: e.textContent.trim().slice(0, 22), box: [b.left - bb.left, b.top - bb.top, b.width, b.height].map(v => Math.round(v * 10) / 10),
               side: b.left < bb.left + bb.width / 2 ? 'left' : 'right',
               ...pick(e, 'padding-left', 'padding-right', 'border-top-left-radius', 'font-size', 'line-height', 'cursor', 'color'),
               margin: getComputedStyle(host).marginLeft + ' ' + getComputedStyle(host).marginRight,
               icon: icon ? [Math.round(ib.left - b.left), Math.round(ib.width), getComputedStyle(icon).fontSize] : null };
    }),
  };
})"""

HOVER = r"""(sel => { const h = [...document.querySelectorAll(sel.hover)].find(e => e.getBoundingClientRect().width && getComputedStyle(e).visibility !== 'hidden');
  if (!h) return null; const b = h.getBoundingClientRect(), s = getComputedStyle(h), p = h.querySelector('.workbench-hover-pointer, .pointer, .arrow');
  return { box: [b.left, b.top, b.width, b.height].map(Math.round), text: h.textContent.trim().slice(0, 30), pointer: !!(p && p.getBoundingClientRect().width),
           bg: s.backgroundColor, border: s.borderTopColor + ' ' + s.borderTopWidth, radius: s.borderTopLeftRadius, padding: s.padding, font: s.fontSize, shadow: s.boxShadow }; })"""


def run(name, page, sel):
    out = {}
    js = lambda f: page.js(f'({f})({json.dumps(sel)})')  # noqa: E731
    px = lambda x, y: page.capture(x, y, 1, 1).getpixel((0, 0))  # noqa: E731
    page.move(700, 400, 0.3)
    s = js(SNAPSHOT)
    out['bar'] = s['bar']
    bx, by, bw, bh = s['bar']['box']
    out['bar pixel'] = px(bx + bw // 2, by + bh // 2)
    out['items'] = [i for i in s['items']][:3] + [i for i in s['items'] if i['side'] == 'right'][-2:]
    item = next(i for i in s['items'] if i['icon'] and len(i['text']) > 1) if any(i['icon'] and len(i['text']) > 1 for i in s['items']) else s['items'][0]
    ix, iy, iw, ih = item['box']
    cx, cy = bx + ix + iw / 2, by + iy + ih / 2
    edge = (bx + ix + 2, by + iy + ih / 2)
    out['hovered item'] = item['text']
    page.move(cx, cy, 0.05)
    t0 = time.monotonic()
    shown = None
    while time.monotonic() - t0 < 2.5:
        if js(HOVER):
            shown = round(time.monotonic() - t0, 2)
            break
        time.sleep(0.05)
    out['pointer'] = page.pointer()
    out['hover fill'] = px(*edge)
    out['tooltip after (s)'] = shown
    hv = js(HOVER)
    out['tooltip'] = hv and {**hv, 'gap above item': round(by + iy - (hv['box'][1] + hv['box'][3]), 1)}
    shots = [page.capture(bx, by - 60, min(bw, 500), bh + 60)]
    page.down()
    time.sleep(0.25)
    out['pressed fill'] = px(*edge)
    page.send('Input.dispatchMouseEvent', type='mouseMoved', x=700, y=400, buttons=1, button='left')  # (away, so the release clicks nothing)
    page.up()
    page.keys('Escape', settle=0.2)
    page.move(700, 400, 0.3)
    return out, side_by_side(shots, ['item hovered'], OUT / f'statusbar_{name}.png')


sandbox = CodeSandbox()
sandbox.start()
code = sandbox.page
tree = sandbox.HOME / 'tree'
tree.mkdir(parents=True, exist_ok=True)
env = {k: v for k, v in os.environ.items() if not k.startswith(('ELECTRON_', 'VSCODE_'))}
subprocess.run([str(sandbox.EXE), '--user-data-dir', str(sandbox.HOME / 'data'), '--extensions-dir',
                str(sandbox.HOME / 'extensions'), '-r', str(tree)], env=env, timeout=20)
time.sleep(3)

results, images = {}, []
for name, page in (('stroma', Page(DEVTOOLS_PORT)), ('code', code)):
    r, img = run(name, page, APPS[name])
    results[name] = r
    images.append(img)

for key in results['stroma']:
    print(f'== {key}')
    for name in ('stroma', 'code'):
        v = results[name].get(key)
        if isinstance(v, list):
            print(f'  {name}:')
            for line in v:
                print('     ', line)
        else:
            print(f'  {name}: {v}')
print('captures:', [str(p) for p in images])
