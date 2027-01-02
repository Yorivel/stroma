"""Comparing two profiles, in the background: Stroma's tab and the sandbox VS Code's diff editor (issue #166).

Per app: the tab's name, its buttons in order, the two sides, the colours and signs of a line only one side has, the
hatching, Next and Previous Change, and the arrow between the sides (where, its hover, what a press and Ctrl+Z do). The
sandbox compares two small text files. Stroma compares two profiles of the open game, the left one named 'Parity' (they
have to differ); the difference taken over is undone again. Writes side-by-side captures to out/compare_bg.png.

    python tools/parity/checks/compare_bg.py
"""
import json
import os
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

import websocket

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, SANDBOX_PORT, CodeSandbox, Page, side_by_side  # noqa: E402

LISTS = CodeSandbox.HOME.parent / 'compare'  # (its name is in the window's title)

APPS = {
    'stroma': dict(root='.compare-page', left='.half:first-child', right='.half:last-child', removed='.half.removed',
                   added='.half.added', hatched='.half.nothing', sign='.half.removed .sign .codicon',
                   arrow='.row.differs .take', actions='.editor-actions .icon-button', active='.row.focused'),
    'code': dict(root='.monaco-diff-editor', left='.editor.original', right='.editor.modified', removed='.line-delete',
                 added='.line-insert', hatched='.diagonal-fill', sign='.delete-sign',
                 arrow='.gutter .action-label, .arrow-revert-change', actions='.editor-actions .action-label',
                 active='.editor.modified .active-line-number'),
}

LOOK = r"""(sel => {
  const root = document.querySelector(sel.root), one = s => root.querySelector(s);
  const pick = (e, ...props) => e && Object.fromEntries(props.map(p => [p, getComputedStyle(e).getPropertyValue(p)]));
  const box = e => e && (r => [r.width, r.height].map(Math.round))(e.getBoundingClientRect());
  const icon = e => e && getComputedStyle(e, '::before').content;
  return {
    tab: document.querySelector('.tab.active')?.innerText.trim().split('\n')[0],
    buttons: [...document.querySelectorAll(sel.actions)].map(e => e.ariaLabel || e.title).filter(Boolean),
    sides: [box(one(sel.left)), box(one(sel.right))],
    removed: pick(one(sel.removed), 'background-color'), added: pick(one(sel.added), 'background-color'),
    hatched: pick(one(sel.hatched), 'background-image', 'background-size'),
    sign: icon(one(sel.sign)),
  };
})"""
ARROW = r"""(sel => {
  const all = [...document.querySelectorAll(`${sel.root} :is(${sel.arrow})`)], e = all[0];
  if (!e) return null;
  const r = e.getBoundingClientRect(), s = getComputedStyle(e), sides = [sel.left, sel.right].map(q => document.querySelector(`${sel.root} ${q}`).getBoundingClientRect());
  const of = e.matches('.codicon') ? e : e.querySelector('.codicon') ?? e;
  return { count: all.length, at: [r.x + r.width / 2, r.y + r.height / 2], box: [r.width, r.height].map(Math.round), icon: getComputedStyle(of, '::before').content,
    shown: e.checkVisibility({ opacityProperty: true }), cursor: s.cursor, says: e.ariaLabel, 'before the right side by': Math.round(sides[1].x - r.x) };
})"""
HOVER = "[...document.querySelectorAll('.monaco-hover:not(.hidden), .workbench-hover')].map(e => e.innerText.trim()).filter(Boolean)"


def until(page, script, seconds=10):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if got := page.js(script):
            return got
        time.sleep(0.1)
    raise TimeoutError(script[:80])


def run(page, sel, count):
    """`count`: a script that gives how many changes there are."""
    def at(script):
        return page.js(f'({script})({json.dumps(sel)})')
    where = f"document.querySelector({json.dumps(sel['root'] + ' ' + sel['active'])})?.innerText.trim().split('\\n')[0]"
    page.move(5, 700, 0.3)
    out = at(LOOK)
    rest = page.capture()
    arrow = at(ARROW)
    out['arrow at rest'] = arrow
    if arrow:
        page.move(*arrow['at'], 1.2)
        out['arrow under the pointer'] = {k: v for k, v in at(ARROW).items() if k in ('shown', 'cursor')}
        out['its hover'] = page.js(HOVER)
    hovered = page.capture()
    steps = []
    for key in ('Alt+F5', 'Alt+F5', 'Shift+Alt+F5'):
        page.keys(key, settle=0.5)
        steps.append([key, page.js(where)])
    out['next and previous change'] = steps
    if arrow:
        before = page.js(count)
        page.click(*at(ARROW)['at'], settle=1)
        taken = page.js(count)
        page.keys('Ctrl+Z', settle=1)
        out['changes: before, after a press, after Ctrl+Z'] = [before, taken, page.js(count)]
    return out, rest, hovered


def compared_files():
    """The sandbox with the two files compared."""
    LISTS.mkdir(parents=True, exist_ok=True)
    one = [f'Mod {n:02}' for n in range(1, 31)]
    two = [*one[:4], *one[5:12], 'A New Mod', *one[12:]]
    for name, lines in (('Parity', one), ('Mine', two)):
        (LISTS / f'{name}.txt').write_text('\n'.join(lines) + '\n', 'utf-8')
    sandbox = CodeSandbox()
    if sandbox.running():
        sandbox.stop()
        time.sleep(4)
    sandbox.start(folder=str(LISTS))
    page = sandbox.page
    # (a folder may open in a second window: the one with its name)
    for _ in range(30):
        pages = json.load(urllib.request.urlopen(f'http://127.0.0.1:{SANDBOX_PORT}/json', timeout=3))
        mine = next((p for p in pages if p.get('type') == 'page' and LISTS.name in p.get('title', '')), None)
        if mine:
            break
        time.sleep(0.5)
    page._ws = websocket.create_connection(mine['webSocketDebuggerUrl'], suppress_origin=True, timeout=30)
    subprocess.run([str(sandbox.EXE), '--user-data-dir', str(sandbox.HOME / 'data'), '--extensions-dir',
                    str(sandbox.HOME / 'extensions'), '--reuse-window', '--diff', *(str(LISTS / f'{n}.txt') for n in ('Parity', 'Mine'))],
                   env={k: v for k, v in os.environ.items() if not k.startswith(('ELECTRON_', 'VSCODE_'))},
                   timeout=20, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    until(page, "!!document.querySelector('.monaco-diff-editor .line-delete')", 20)
    page.send('Emulation.setDeviceMetricsOverride', width=1500, height=850, deviceScaleFactor=1, mobile=False)
    time.sleep(1)
    page.click(*page.js("(r => [r.x + 200, r.y + 10])(document.querySelector('.monaco-diff-editor .editor.modified').getBoundingClientRect())"))
    return sandbox, page


def compared_profiles():
    page = Page(DEVTOOLS_PORT)
    page.send('Emulation.setDeviceMetricsOverride', width=1500, height=850, deviceScaleFactor=1, mobile=False)
    page.keys('Ctrl+Shift+P', settle=0.4)
    page.send('Input.insertText', text='Compare Profiles...')
    time.sleep(0.5)
    page.keys('Enter', settle=0.6)
    page.send('Input.insertText', text='Parity')
    time.sleep(0.4)
    page.keys('Enter', settle=0.6)
    page.keys('Enter', settle=0.6)
    until(page, "!!document.querySelector('.compare-page .row.differs')")
    time.sleep(0.5)
    return page


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    found, shots = {}, []
    stroma = compared_profiles()
    try:
        found['stroma'], *images = run(stroma, APPS['stroma'],
                                       "parseInt(document.querySelector('.compare-page .summary strong').innerText) || 0")
        shots += images
    finally:
        stroma.keys('Ctrl+F4')
        stroma.send('Emulation.clearDeviceMetricsOverride')
    sandbox, code = compared_files()
    try:
        found['code'], *images = run(code, APPS['code'],
                                     "document.querySelectorAll('.monaco-diff-editor :is(.line-delete, .line-insert)').length")
        shots += images
    finally:
        sandbox.stop()
    for key in found['code']:
        print(f'\n{key}\n  VS Code: {json.dumps(found["code"][key], ensure_ascii=False)}'
              f'\n  Stroma:  {json.dumps(found["stroma"].get(key), ensure_ascii=False)}')
    side_by_side(shots, ['Stroma', 'Stroma, arrow', 'VS Code', 'VS Code, arrow'], OUT / 'compare_bg.png')
