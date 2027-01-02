"""The mod list against VS Code's Explorer tree, in the background (issue #16 / #17).

Per app: rows (box, inset, corners, twistie, indent, label), the fills (hover, selected with and without focus, the
focus outline), indent guides, pointers, clicks (a group's row, its twistie), keys (what is focused and expanded
after each), type to jump and multi-selection. Stroma shows the "Parity" profile of its dev library for the run
(separators Armour / UI / Gameplay) and goes back to the profile it showed; the sandbox opens a folder with the same
groups. Writes captures to out/modlist_<app>.png.

    python tools/parity/checks/modlist_bg.py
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
    'stroma': dict(list='.mod-table .body .monaco-list', row='.mod-table .body .monaco-list-row', label='.name', twistie='.twistie',
                   indent='.indent', guide='.indent.guide'),
    'code': dict(list='.explorer-folders-view .monaco-list', row='.explorer-folders-view .monaco-list-row',
                 label='.label-name', twistie='.monaco-tl-twistie', indent='.monaco-tl-indent',
                 guide='.explorer-folders-view .indent-guide'),
}
GROUPS = {'Armour': ['Outfit Manager'], 'UI': ['Quiet Notifications', 'Mouse & Window Fixes'], 'Gameplay': ['Weapon Walk']}

SNAPSHOT = r"""(sel => {
  const list = document.querySelector(sel.list); if (!list) return null;
  const lb = list.getBoundingClientRect();
  const pick = (e, ...props) => { if (!e) return null; const s = getComputedStyle(e); return Object.fromEntries(props.map(p => [p, s.getPropertyValue(p)])); };
  const rows = [...document.querySelectorAll(sel.row)].filter(r => r.getBoundingClientRect().height).map(r => {
    const b = r.getBoundingClientRect(), t = r.querySelector(sel.twistie), l = r.querySelector(sel.label), ind = r.querySelector(sel.indent);
    const tb = t?.getBoundingClientRect(), lab = l?.getBoundingClientRect(), chevron = t && (t.querySelector('.codicon') || t);
    return { name: l?.textContent.trim(), box: [b.left, b.top, b.width, b.height].map(Math.round), x: Math.round(b.left - lb.left),
             expanded: r.getAttribute('aria-expanded'), level: r.getAttribute('aria-level'),
             selected: r.classList.contains('selected'), focused: r.classList.contains('focused'),
             twistie: tb ? [Math.round(tb.left - b.left), Math.round(tb.width), getComputedStyle(chevron, chevron === t ? '::before' : null).transform, pick(t, 'padding-right').paddingRight || getComputedStyle(t).paddingRight] : null,
             indent: ind ? Math.round(ind.getBoundingClientRect().width) : null,
             labelX: lab ? Math.round(lab.left - b.left) : null,
             ...pick(r, 'border-top-left-radius', 'background-color', 'color', 'outline-color', 'outline-width', 'outline-offset', 'cursor'),
             label: pick(l, 'font-size', 'color', 'font-weight') };
  });
  const guides = [...document.querySelectorAll(sel.guide)].filter(g => g.getBoundingClientRect().height).slice(0, 2).map(g => { const s = getComputedStyle(g); return [s.borderLeftColor, s.borderLeftWidth, s.backgroundColor, Math.round(g.getBoundingClientRect().left - lb.left), s.opacity]; });
  const a = document.activeElement;
  return { list: [lb.left, lb.top, lb.width, lb.height].map(Math.round), rows, guides,
           focus: a === list || list.contains(a) ? 'list' : (a?.tagName || '').toLowerCase() + '.' + (a?.className?.toString?.() || '').slice(0, 30) };
})"""


def run(name, page, sel):
    out = {}
    js = lambda f: page.js(f'({f})({json.dumps(sel)})')  # noqa: E731
    snap = lambda: js(SNAPSHOT)  # noqa: E731
    row = lambda n: next(r for r in snap()['rows'] if r['name'] == n)  # noqa: E731
    mid = lambda r, dx=None: (r['box'][0] + (dx if dx is not None else r['box'][2] / 2), r['box'][1] + r['box'][3] / 2)  # noqa: E731
    px = lambda x, y: page.capture(x, y, 1, 1).getpixel((0, 0))  # noqa: E731
    page.keys('Escape')
    page.move(5, 700, 0.2)

    # clicking a group's row (not its twistie) toggles it in VS Code's Explorer; expand all the same way
    g = row('UI')
    out['click on a collapsed group row'] = g['expanded']
    page.click(*mid(g, 60), settle=0.5)
    out['click on a collapsed group row'] += ' -> ' + str(row('UI')['expanded'])
    for n in GROUPS:
        if row(n)['expanded'] == 'false':
            r = row(n)
            page.click(r['box'][0] + r['twistie'][0] + r['twistie'][1] / 2, mid(r)[1], settle=0.4)
    page.move(5, 700, 0.3)
    page.js('document.activeElement && document.activeElement.blur()')
    time.sleep(0.3)
    s = snap()
    out['rows (name, x, box w/h, level, twistie [x, w, transform, pad], indent, label x)'] = [
        (r['name'], r['x'], r['box'][2:], r['level'], r['twistie'], r['indent'], r['labelX']) for r in s['rows']]
    first = s['rows'][0]
    out['row style'] = {k: first[k] for k in ('border-top-left-radius', 'cursor', 'label')}
    child = next(r for r in s['rows'] if r['name'] == 'Mouse & Window Fixes')
    out['pixel at rest (group, child)'] = (px(*mid(first, 2)), px(*mid(child, 2)))
    out['guides at rest'] = s['guides']
    lb = s['list']
    image_box = (lb[0], lb[1], min(lb[2], 360), min(lb[3], s['rows'][-1]['box'][1] + 30 - lb[1]))
    rest = page.capture(*image_box)

    # hover
    page.move(*mid(child), 0.4)
    out['pointer: row'] = page.pointer()
    out['hover fill'] = px(*mid(child, 2))
    out['guides while hovering'] = snap()['guides']
    if s['guides']:
        gx = lb[0] + s['guides'][0][3]
        out['guide pixel while hovering'] = px(gx, mid(child)[1])
    tw = first['twistie']
    out['pointer: twistie'] = page.pointer(first['box'][0] + tw[0] + tw[1] / 2, mid(first)[1])
    hovered = page.capture(*image_box)

    # select by click: focused + selected, then the list loses focus
    page.click(*mid(child), settle=0.4)
    r = row('Mouse & Window Fixes')
    out['after click: row'] = {k: r[k] for k in ('selected', 'focused', 'outline-color', 'outline-width', 'outline-offset')}
    out['after click: focus'] = snap()['focus']
    page.move(5, 700, 0.3)
    out['selected + focused fill, text'] = (px(*mid(r, 2)), r['label']['color'])
    selected = page.capture(*image_box)
    page.js('document.activeElement && document.activeElement.blur()')
    time.sleep(0.3)
    out['selected, list not focused: fill'] = px(*mid(r, 2))

    # keys (focus back on the list at the clicked row)
    page.click(*mid(row('Mouse & Window Fixes')), settle=0.3)
    page.move(5, 700, 0.2)
    seq = []

    def state(label):
        rs = snap()['rows']
        f = next((x['name'] for x in rs if x['focused']), None)
        seq.append(f"{label:10} -> focused {f}; selected {[x['name'] for x in rs if x['selected']]}; "
                   f"collapsed {[x['name'] for x in rs if x['expanded'] == 'false']}")

    def ch(c):  # (a printable key as the browser sends it, with its code: VS Code reads the code)
        page.send('Input.dispatchKeyEvent', type='keyDown', key=c, text=c, code='Key' + c.upper(),
                  windowsVirtualKeyCode=ord(c.upper()))
        page.send('Input.dispatchKeyEvent', type='keyUp', key=c, code='Key' + c.upper(), windowsVirtualKeyCode=ord(c.upper()))
        time.sleep(0.4)

    for key in ('Up', 'Up', 'Left', 'Left', 'Up', 'Right', 'Right', 'Down', 'End', 'Home', 'PageDown',
                'Shift+Up', 'Shift+Up', 'Shift+Down', 'Shift+End'):
        page.keys(key, settle=0.25)
        state(key)
    page.keys('Escape', settle=0.3)
    state('Escape (2)')
    page.keys('Escape', settle=0.3)
    state('Escape again')
    for n in GROUPS:  # (open every group again)
        r = row(n)
        if r['expanded'] == 'false':
            page.click(r['box'][0] + r['twistie'][0] + r['twistie'][1] - 12, mid(r)[1], settle=0.4)
    page.click(*mid(row('Mouse & Window Fixes')), settle=0.3)
    page.move(5, 700, 0.2)
    ch('m')
    state('type "m"')
    time.sleep(1)
    ch('w')
    state('type "w"')
    ch('e')
    state('then "e"')
    time.sleep(1)
    # a selected mod in a group that folds: still selected when it opens again
    page.click(*mid(row('Outfit Manager')), settle=0.3)
    page.move(5, 700, 0.2)
    page.keys('Up', settle=0.2)
    state('select OM, Up')
    page.keys('Left', settle=0.3)
    state('Left')
    page.keys('Right', settle=0.3)
    state('Right')
    page.keys('Ctrl+Left', settle=0.4)
    state('Ctrl+Left')
    out['keys'] = seq
    page.js('document.activeElement && document.activeElement.blur()')
    page.move(5, 700, 0.2)
    return out, side_by_side([rest, hovered, selected], ['rest', 'hover', 'selected'], OUT / f'modlist_{name}.png')


# The sandbox: a folder with the same groups
sandbox = CodeSandbox()
sandbox.start()
root = sandbox.HOME / 'tree'
for group, mods in GROUPS.items():
    (root / group).mkdir(parents=True, exist_ok=True)
    for m in mods:
        (root / group / m).write_text('x\n')
env = {k: v for k, v in os.environ.items() if not k.startswith(('ELECTRON_', 'VSCODE_'))}
subprocess.run([str(sandbox.EXE), '--user-data-dir', str(sandbox.HOME / 'data'), '--extensions-dir',
                str(sandbox.HOME / 'extensions'), '-r', str(root)], env=env, timeout=20)
time.sleep(2)
code = sandbox.page
code.keys('Ctrl+Shift+E', settle=0.8)
# (the folder's section alone open: folded by an earlier check, or low between others, it has too few rows in the page)
code.js("""document.querySelectorAll('.part.sidebar .pane').forEach(pane => {
  const header = pane.querySelector('.pane-header'), folder = !!pane.querySelector('.explorer-folders-view');
  if (header && (header.getAttribute('aria-expanded') === 'true') !== folder) header.click();
})""")
time.sleep(0.5)
code.js("""document.querySelectorAll('.explorer-folders-view .monaco-list-row[aria-expanded="true"]').forEach(r => r.querySelector('.monaco-tl-twistie').dispatchEvent(new MouseEvent('click', {bubbles: true})))""")

# Stroma: the Parity profile
stroma = Page(DEVTOOLS_PORT)
PICK = "(n => { const b = [...document.querySelectorAll('.pick')].find(b => b.textContent.trim() === n); b && b.click(); return !!b; })"
was = stroma.js("document.querySelector('.breadcrumbs .item:nth-child(2) .label')?.textContent.trim()") or 'Default'
stroma.js("document.querySelector('[aria-label=Refresh]').click()")
time.sleep(1)
assert stroma.js(f'{PICK}("Parity")'), 'no Parity profile in the dev library'
time.sleep(1)
stroma.js("""document.querySelectorAll('.mod-table .body .monaco-list-row[aria-expanded="true"] .twistie').forEach(t => t.closest('.monaco-list-row').dispatchEvent(new MouseEvent('click', {bubbles: true, clientX: t.getBoundingClientRect().left + 5, clientY: t.getBoundingClientRect().top + 5})))""")
time.sleep(0.5)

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
        if isinstance(v, list) and v and isinstance(v[0], (tuple, str)):
            print(f'  {name}:')
            for line in v:
                print('     ', line)
        else:
            print(f'  {name}: {v}')
print('captures:', [str(p) for p in images])
