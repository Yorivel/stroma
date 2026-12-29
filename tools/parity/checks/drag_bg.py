"""Dragging rows to reorder, against VS Code's Open Editors view, in the background (issue #16 / #17 / #18).

Open Editors is the VS Code list that reorders by drag with a line between rows (listWidget.ts:1037-1050), as the
mod list does. Per app: a drag from the first row over the third row's top, middle and bottom, and past the end;
at each point which rows carry drop classes, the line's place, size and colour (the ::before / ::after), the dragged
row's look, the pointer and a capture. VS Code's drag is the browser's own (HTML5), Stroma's follows the pointer;
both are cancelled, nothing moves. Stroma shows its dev library's "Parity" profile for the run.

    python tools/parity/checks/drag_bg.py
"""
import json
import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page, side_by_side  # noqa: E402

FILES = ('Outfit Manager.txt', 'Quiet Notifications.txt', 'Mouse & Window Fixes.txt', 'Weapon Walk.txt')
APPS = {
    'stroma': dict(list='.mod-table .body .monaco-list', row='.mod-table .body .monaco-list-row', mods=':not([data-separator="true"])'),
    'code': dict(list='.open-editors .monaco-list', row='.open-editors .monaco-list-row', mods=''),
}

LOOK = r"""(sel => {
  const rows = [...document.querySelectorAll(sel.row)], list = document.querySelector(sel.list);
  const lb = list.getBoundingClientRect();
  const line = (r, pseudo) => { const s = getComputedStyle(r, pseudo); if (s.content === 'none' || s.backgroundColor === 'rgba(0, 0, 0, 0)') return null;
    return { top: s.top, bottom: s.bottom, height: s.height, left: s.left, width: s.width, bg: s.backgroundColor, position: s.position, z: s.zIndex }; };
  return {
    marked: rows.map((r, i) => [r.textContent.trim().slice(0, 22), [...r.classList].filter(c => /drop|drag/.test(c)).join(' '), line(r, '::before'), line(r, '::after'),
                                getComputedStyle(r).backgroundColor, getComputedStyle(r).opacity]).filter(x => x[1] || x[2] || x[3]),
    list: [...list.classList].filter(c => /drop|drag/.test(c)).join(' ') + ' | ' + [...(list.querySelector('.monaco-list-rows')?.classList || [])].filter(c => /drop|drag/.test(c)).join(' '),
    first: [getComputedStyle(rows[0]).opacity, getComputedStyle(rows[0]).backgroundColor],
    cursor: getComputedStyle(document.elementFromPoint(%X%, %Y%) || document.body).cursor,
  };
})"""


def run(name, page, sel):
    rows = page.js(f"[...document.querySelectorAll({json.dumps(sel['row'] + sel['mods'])})].map(r => {{ const b = r.getBoundingClientRect(); return [b.left, b.top, b.width, b.height]; }})")
    x0, y0, w, h = rows[0]
    _, y2, _, _ = rows[2]
    _, y3, _, _ = rows[3]
    x = x0 + 60
    points = {'third row, top quarter': (x, y2 + 3), 'third row, middle': (x, y2 + 11),
              'third row, bottom quarter': (x, y2 + 19), 'last row, bottom quarter': (x, y3 + 19)}
    shots = []

    def look():
        out = page.js(f"({LOOK.replace('%X%', str(page.x)).replace('%Y%', str(page.y))})({json.dumps(sel)})")
        lb = page.box(sel['list'])
        shots.append(page.capture(lb[0], y0 - 4, min(lb[2], 300), y3 + 30 - y0).resize((600, int((y3 + 30 - y0) * 2)), 0))
        return out

    start = (x0 + 60, y0 + 11)
    if name == 'code':
        seen = page.native_drag(start, list(points.values()), look)
    else:
        page.move(*start, 0.05)
        page.down()
        seen = []
        for px, py in points.values():
            for i in range(1, 6):
                page.move(page.x + (px - page.x) * i / 5, page.y + (py - page.y) * i / 5, 0.02, buttons=1)
            time.sleep(0.3)
            seen.append(look())
        page.keys('Escape', settle=0.2)  # (cancels: nothing moves)
        page.up()
    time.sleep(0.4)
    after = page.js(f"[...document.querySelectorAll({json.dumps(sel['row'] + sel['mods'])})].map(r => r.textContent.trim().slice(0, 24))")
    image = side_by_side(shots, list(points), OUT / f'drag_{name}.png')
    return dict(zip(points, seen)) | {'order after (cancelled)': after}, image


sandbox = CodeSandbox()
sandbox.start()
code = sandbox.page
files = sandbox.HOME / 'files'
for n in FILES:
    (files / n).write_text('x\n')
env = {k: v for k, v in os.environ.items() if not k.startswith(('ELECTRON_', 'VSCODE_'))}
subprocess.run([str(sandbox.EXE), '--user-data-dir', str(sandbox.HOME / 'data'), '--extensions-dir',
                str(sandbox.HOME / 'extensions'), '-r', *(str(files / n) for n in FILES)], env=env, timeout=20)
time.sleep(1.5)
if not code.box('.open-editors .monaco-list-row'):
    code.keys('Ctrl+Shift+P', settle=0.6)
    code.send('Input.insertText', text='>Explorer: Focus on Open Editors View')
    time.sleep(0.8)
    code.keys('Enter', settle=1.2)
code.keys('Escape')

stroma = Page(DEVTOOLS_PORT)
PICK = "(n => { const b = [...document.querySelectorAll('.pick')].find(b => b.textContent.trim() === n); b && b.click(); return !!b; })"
was = stroma.js("document.querySelector('.breadcrumbs .item:nth-child(2) .label')?.textContent.trim()") or 'Default'
stroma.js("document.querySelector('[aria-label=Refresh]').click()")
time.sleep(1)
assert stroma.js(f'{PICK}("Parity")'), 'no Parity profile in the dev library'
time.sleep(1)

results, images = {}, []
try:
    for name, page in (('stroma', stroma), ('code', code)):
        r, img = run(name, page, APPS[name])
        results[name] = r
        images.append(img)
finally:
    stroma.js(f'{PICK}({json.dumps(was)})')

for key in results['stroma']:
    print(f'== {key}')
    for name in ('stroma', 'code'):
        v = results[name].get(key)
        if isinstance(v, dict):
            print(f'  {name}: list [{v["list"]}] first row {v["first"]} cursor {v["cursor"]}')
            for m in v['marked']:
                print('     ', m)
        else:
            print(f'  {name}: {v}')
print('captures:', [str(p) for p in images])
