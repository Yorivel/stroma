"""The mod list's checkboxes against a VS Code tree with checkboxes, in the background (issue #16 / #17).

VS Code only shows tree checkboxes in extension views, so the sandbox carries one (tools/parity/sandbox-extension:
"Parity Mods" in the Explorer, the same groups and mods as Stroma's "Parity" profile). Per app: the checkbox's box in
its row, its colours, corners and glyph, checked and not, in a row that is selected with and without focus, hovered;
the pointer; what a click on it does to the row's focus and selection; the keys that toggle it. Writes captures to
out/checkboxes_<app>.png.

    python tools/parity/checks/checkboxes_bg.py
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page, side_by_side  # noqa: E402

APPS = {
    'stroma': dict(list='.mod-table .body .monaco-list', row='.mod-table .body .monaco-list-row', box='.checkbox', label='.name'),
    'code': dict(list='[data-parity] .monaco-list', row='[data-parity] .monaco-list-row', box='.monaco-checkbox',
                 label='.label-name, .monaco-highlighted-label'),
}

SNAPSHOT = r"""(sel => {
  const pick = (e, ...props) => { if (!e) return null; const s = getComputedStyle(e); return Object.fromEntries(props.map(p => [p, s.getPropertyValue(p)])); };
  return [...document.querySelectorAll(sel.row)].filter(r => r.querySelector(sel.box)).map(r => {
    const b = r.getBoundingClientRect(), c = r.querySelector(sel.box), cb = c.getBoundingClientRect();
    const l = r.querySelector(sel.label)?.getBoundingClientRect();
    const glyph = c.querySelector('.codicon') || c;
    return { name: (r.querySelector(sel.label)?.textContent || r.getAttribute('aria-label') || '').trim(), checked: c.getAttribute('aria-checked'),
             row: [b.left, b.top, b.width, b.height].map(Math.round), selected: r.classList.contains('selected'), focused: r.classList.contains('focused'),
             at: [cb.left - b.left, cb.top - b.top, cb.width, cb.height].map(v => Math.round(v * 10) / 10), labelX: l ? Math.round(l.left - b.left) : null,
             style: pick(c, 'border-top-color', 'border-top-width', 'border-top-left-radius', 'background-color', 'color', 'margin-left', 'margin-right', 'padding-left', 'opacity', 'cursor', 'box-sizing'),
             glyph: { content: getComputedStyle(glyph, '::before').content, size: getComputedStyle(glyph, '::before').fontSize || getComputedStyle(glyph).fontSize },
             tabindex: c.getAttribute('tabindex') };
  });
})"""


def run(name, page, sel):
    out = {}
    js = lambda f: page.js(f'({f})({json.dumps(sel)})')  # noqa: E731
    rows = lambda: {r['name']: r for r in js(SNAPSHOT)}  # noqa: E731
    px = lambda x, y: page.capture(x, y, 1, 1).getpixel((0, 0))  # noqa: E731
    for _ in range(3):  # (open folded groups: a click on a group's row toggles it in both)
        folded = page.js(f"[...document.querySelectorAll({json.dumps(sel['row'])})].filter(r => r.getAttribute('aria-expanded') === 'false').map(r => {{ const b = r.getBoundingClientRect(); return [b.left + 80, b.top + 11]; }})")
        if not folded:
            break
        page.click(*folded[0], settle=0.4)
    page.move(5, 700, 0.2)
    page.js('document.activeElement && document.activeElement.blur()')
    time.sleep(0.3)
    rs = rows()
    on, off = rs['Mouse & Window Fixes'], rs['Quiet Notifications']
    out['checked (rest)'] = {k: on[k] for k in ('at', 'labelX', 'style', 'glyph', 'tabindex')}
    out['unchecked (rest)'] = {k: off[k] for k in ('at', 'style', 'glyph')}
    box = lambda r: (r['row'][0] + r['at'][0], r['row'][1] + r['at'][1], r['at'][2], r['at'][3])  # noqa: E731
    centre = lambda r: (r['row'][0] + r['at'][0] + r['at'][2] / 2, r['row'][1] + r['at'][1] + r['at'][3] / 2)  # noqa: E731
    crop = lambda r: page.capture(r['row'][0], r['row'][1], 120, 22).resize((480, 88), 0)  # noqa: E731
    out['pixels: checked border, fill, check'] = (px(box(on)[0], centre(on)[1]), px(box(on)[0] + 2, box(on)[1] + 2), px(*centre(on)))
    out['pixels: unchecked border, fill'] = (px(box(off)[0], centre(off)[1]), px(*centre(off)))
    images = [crop(on), crop(off)]

    page.move(*centre(off), 0.4)
    out['pointer: checkbox'] = page.pointer()
    out['hovered unchecked: style'] = rows()['Quiet Notifications']['style']
    out['hovered unchecked: border, fill'] = (px(box(off)[0], centre(off)[1]), px(*centre(off)))
    images.append(crop(off))

    # a click on the checkbox: toggles; what happens to the row's focus and selection?
    page.click(*centre(off), settle=0.5)
    r = rows()['Quiet Notifications']
    out['after clicking the checkbox'] = {k: r[k] for k in ('checked', 'selected', 'focused')} | {
        'focus on': page.js("(document.activeElement.className || '').toString().slice(0, 50)")}
    page.click(*centre(off), settle=0.5)  # (back)
    out['after a second click'] = rows()['Quiet Notifications']['checked']

    # the row selected: with the list focused, then not
    lab = rows()['Mouse & Window Fixes']
    page.click(lab['row'][0] + 120, lab['row'][1] + 11, settle=0.4)
    page.move(5, 700, 0.3)
    s = rows()['Mouse & Window Fixes']
    out['selected + focused row: style'] = s['style']
    out['selected + focused row: border, fill'] = (px(box(s)[0], centre(s)[1]), px(box(s)[0] + 2, box(s)[1] + 2))
    images.append(crop(s))
    seq = []
    for key in ('Space', 'Space', 'Enter'):
        page.keys(key, settle=0.4)
        seq.append(f"{key} -> checked {rows()['Mouse & Window Fixes']['checked']}")
    out['keys on the focused row'] = seq
    page.js('document.activeElement && document.activeElement.blur()')
    time.sleep(0.3)
    s = rows()['Mouse & Window Fixes']
    out['selected, list not focused: style'] = s['style']
    images.append(crop(s))
    return out, side_by_side(images, ['checked', 'unchecked', 'unchecked hovered', 'selected focused', 'selected'],
                             OUT / f'checkboxes_{name}.png')


sandbox = CodeSandbox()
sandbox.start()
code = sandbox.page
code.keys('Ctrl+Shift+E', settle=0.6)
code.js("""(() => {
  const panes = [...document.querySelectorAll('.part.sidebar .pane')];
  for (const p of panes) {
    const h = p.querySelector('.pane-header'), mine = h.textContent.includes('Parity Mods');
    if (mine) p.setAttribute('data-parity', '');
    if ((h.getAttribute('aria-expanded') === 'true') !== mine) h.click();
  }
})()""")
time.sleep(1)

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
        if isinstance(v, list):
            print(f'  {name}:')
            for line in v:
                print('     ', line)
        else:
            print(f'  {name}: {v}')
print('captures:', [str(p) for p in images])
