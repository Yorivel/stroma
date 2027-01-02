"""Groups of tabs, in the background: Stroma's page and the sandbox VS Code (issue #165).

Both split their open tab to the right by the button, then per app: the groups' boxes and which is active, the line between
them (colour at rest and hovered, width, pointer, what takes the mouse), the title rows, each group's buttons, the
colours of their open tabs, the "More Actions..." menus, how small a group gets when the line is dragged to either end, a
double click on the line, Ctrl+1 / Ctrl+2, Maximize Group and back, and closing the second group's tab.
Writes side-by-side captures to out/groups_bg.png.

    python tools/parity/checks/groups_bg.py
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
    'stroma': dict(group='.editor-group', active='[data-active]', label='.label', sash='.group-sash .sash', button='button'),
    'code': dict(group='.part.editor .editor-group-container', active='.active', label='.label-name',
                 sash='.part.editor .monaco-sash', button='.action-label'),
}

LOOK = r"""(sel => {
  const box = e => { const b = e.getBoundingClientRect(); return [b.left, b.top, b.width, b.height].map(Math.round); };
  const shown = e => e.getClientRects().length && getComputedStyle(e).visibility !== 'hidden';
  const groups = [...document.querySelectorAll(sel.group)].filter(shown).sort((a, b) => box(a)[0] - box(b)[0]);
  return { groups: groups.map(g => {
      const title = g.querySelector('.title');
      const color = e => e && getComputedStyle(e).color;
      return { box: box(g), active: g.matches(sel.active), title: title && box(title)[3],
               tabs: [...g.querySelectorAll('.tab ' + sel.label)].map(e => e.textContent.trim()),
               openTab: color(g.querySelector('.tab.active ' + sel.label)),
               otherTab: color(g.querySelector('.tab:not(.active) ' + sel.label)),
               buttons: [...g.querySelectorAll('.editor-actions ' + sel.button)].filter(shown).map(b => [b.getAttribute('aria-label'), ...box(b).slice(2)]) };
    }),
    lines: [...document.querySelectorAll(sel.sash)].filter(shown).map(e => [...box(e), getComputedStyle(e).cursor]) };
})"""
# (VS Code draws its menus in a shadow root)
MENU = r"""(() => [document, ...[...document.querySelectorAll('.shadow-root-host')].map(h => h.shadowRoot).filter(Boolean)]
  .flatMap(r => [...r.querySelectorAll('.monaco-menu .action-item, [role=menu] > *')]
    .map(e => e.innerText.replace(/\s*\n+\s*/g, ' | ').trim() || '---')))()"""
BUTTON = r"""((sel, i, name) => { const groups = [...document.querySelectorAll(sel.group)].filter(g => g.getClientRects().length)
    .sort((a, b) => a.getBoundingClientRect().left - b.getBoundingClientRect().left);
  const e = [...groups[i].querySelectorAll('.editor-actions ' + sel.button)].find(b => b.getAttribute('aria-label')?.startsWith(name));
  const b = e?.getBoundingClientRect(); return b && [b.left + b.width / 2, b.top + b.height / 2]; })"""


def run(name, page, sel):
    out = {}
    look = lambda: page.js(f'({LOOK})({json.dumps(sel)})')  # noqa: E731
    widths = lambda: [[*g['box'][::2], 'active' if g['active'] else ''] for g in look()['groups']]  # noqa: E731

    def drag_line(dx):
        x, y, w, h, _ = look()['lines'][0]
        x, y = x + w / 2, y + h / 2
        page.move(x, y, 0.3)
        page.down()
        for k in range(1, 7):
            page.move(x + dx * k / 6, y, 0.03, buttons=1)
        page.up()
        time.sleep(0.3)
        return widths()

    page.keys('Escape')
    first = look()['groups'][0]
    page.click(first['box'][0] + 40, first['box'][1] + 20, settle=0.3)
    page.click(*page.js(f'({BUTTON})({json.dumps(sel)}, 0, "Split Editor Right")'), settle=0.8)
    page.move(5, 700, 0.3)
    snap = look()
    out['after splitting'] = snap['groups']
    out['line'] = snap['lines']
    left, right = snap['groups'][0]['box'], snap['groups'][-1]['box']
    strip = lambda: [page.capture(right[0] + d, right[1] + right[3] // 2, 1, 1).getpixel((0, 0)) for d in range(-4, 4)]  # noqa: E731
    out['pixels across the line'] = strip()
    image = page.capture(max(left[0], right[0] - 260), left[1], 520, 110)
    page.move(right[0], right[1] + right[3] / 2, 0.9)
    out['pixels across the line, hovered'] = strip()
    page.move(5, 700, 0.3)
    for i, which in ((1, 'active'), (0, 'other')):
        page.click(*page.js(f'({BUTTON})({json.dumps(sel)}, {i}, "More Actions")'), settle=0.6)
        out[f'More Actions, {which} group'] = page.js(MENU)
        page.keys('Escape', settle=0.3)
    out['active after the other menu'] = widths()
    out['line dragged far left'] = drag_line(-3000)
    out['line dragged far right'] = drag_line(3000)
    x, y, w, h, _ = look()['lines'][0]
    for count in (1, 2):
        for kind in ('mousePressed', 'mouseReleased'):
            page.send('Input.dispatchMouseEvent', type=kind, x=x + w / 2, y=y + h / 2, button='left', clickCount=count)
    time.sleep(0.5)
    out['double click on the line'] = widths()
    for keys in ('Ctrl+1', 'Ctrl+2'):
        page.keys(keys, settle=0.4)
        out[keys] = widths()
    for when in ('Ctrl+K Ctrl+M', 'again'):
        page.keys('Ctrl+K', settle=0.2)
        page.keys('Ctrl+M', settle=0.6)
        out[when] = [widths(), [b[0] for b in look()['groups'][-1]['buttons']]]
    page.keys('Ctrl+F4', settle=0.6)
    out['Ctrl+F4 on the last tab of the second'] = widths()
    return out, image


sandbox = CodeSandbox()
sandbox.start()
file = sandbox.HOME / 'files' / 'alpha.txt'
file.parent.mkdir(exist_ok=True)
file.write_text('parity test file\n')
env = {k: v for k, v in os.environ.items() if not k.startswith(('ELECTRON_', 'VSCODE_'))}
subprocess.run([str(sandbox.EXE), '--user-data-dir', str(sandbox.HOME / 'data'), '--extensions-dir',
                str(sandbox.HOME / 'extensions'), '-r', str(file)], env=env, timeout=20)
time.sleep(1.5)

results, images = {}, []
for name, page in (('stroma', Page(DEVTOOLS_PORT)), ('code', sandbox.page)):
    results[name], image = run(name, page, APPS[name])
    images.append(image)
for key in results['stroma']:
    print(f'== {key}')
    for name in ('stroma', 'code'):
        value = results[name].get(key)
        if isinstance(value, list) and value and isinstance(value[0], dict):
            print(f'  {name}:', *value, sep='\n      ')
        else:
            print(f'  {name}: {value}')
print('captures:', side_by_side(images, ['stroma', 'code'], OUT / 'groups_bg.png'))
