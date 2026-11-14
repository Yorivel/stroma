"""Command palette, in the background: Stroma's page and the sandbox VS Code (issue #16 / #17 / #18).

Per app: the box, header and input (sizes, colours, borders), the list rows (height, padding, corners, the focused
row), keycaps, highlights after typing, pointers over the parts, the open animation, and keys (what is active after
each). Writes side-by-side captures to out/palette_bg.png.

    python tools/parity/checks/palette_bg.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page, side_by_side  # noqa: E402

APPS = {
    'stroma': dict(widget='.quick-input-widget', header='.quick-input-header', box='.quick-input-box',
                   input='.quick-input-box input', list='.quick-input-list', row='.quick-input-list .row',
                   active='.quick-input-list .row.focused', label='.label', key='.monaco-keybinding-key',
                   highlight='.highlight'),
    'code': dict(widget='.quick-input-widget', header='.quick-input-header', box='.quick-input-box',
                 input='.quick-input-box input', list='.quick-input-list', row='.quick-input-list .monaco-list-row',
                 active='.quick-input-list .monaco-list-row.focused', label='.label-name',
                 key='.quick-input-list .monaco-keybinding-key', highlight='.quick-input-list .highlight'),
}

SNAPSHOT = r"""(sel => {
  const q = s => document.querySelector(s), r = e => { const b = e.getBoundingClientRect(); return [b.left, b.top, b.width, b.height].map(v => Math.round(v * 10) / 10); };
  const pick = (e, ...props) => { if (!e) return null; const s = getComputedStyle(e); return Object.fromEntries(props.map(p => [p, s.getPropertyValue(p)])); };
  const w = q(sel.widget); if (!w) return null;
  const rows = [...document.querySelectorAll(sel.row)].filter(e => e.getBoundingClientRect().height);
  const active = q(sel.active), key = q(sel.key), hl = q(sel.highlight), wr = w.getBoundingClientRect();
  return {
    widget: { box: r(w), ...pick(w, 'border-top-width', 'border-top-color', 'border-top-left-radius', 'box-shadow') },
    glass: pick(w, 'background-color'), glassBefore: (() => { const s = getComputedStyle(w, '::before'); return s.content === 'none' ? null : { bg: s.backgroundColor, filter: s.backdropFilter }; })(),
    header: { box: r(q(sel.header)), ...pick(q(sel.header), 'padding-top', 'padding-right', 'padding-bottom', 'padding-left', 'cursor') },
    inputBox: { box: r(q(sel.box)), ...pick(q(sel.box), 'background-color', 'border-top-width', 'border-top-color', 'border-top-left-radius', 'outline-color', 'outline-width', 'outline-offset') },
    input: { box: r(q(sel.input)), ...pick(q(sel.input), 'font-size', 'line-height', 'padding-left', 'padding-top', 'color', 'cursor') },
    list: { box: r(q(sel.list)), ...pick(q(sel.list), 'padding-left', 'padding-right', 'padding-bottom', 'line-height') },
    rows: rows.slice(0, 3).map(e => ({ box: r(e), rel: [Math.round(e.getBoundingClientRect().left - wr.left), Math.round(e.getBoundingClientRect().top - wr.top)], label: (e.querySelector(sel.label)?.textContent || e.textContent).trim().slice(0, 40), ...pick(e, 'border-top-left-radius', 'padding-left', 'cursor') })),
    visibleRows: rows.length,
    active: active ? { ...pick(active, 'background-color', 'color', 'outline-color', 'outline-width', 'outline-style'), label: active.textContent.trim().slice(0, 40) } : null,
    key: key ? { box: r(key), ...pick(key, 'font-size', 'padding-top', 'padding-left', 'border-top-color', 'border-bottom-color', 'border-top-left-radius', 'background-color', 'color', 'box-shadow') } : null,
    highlight: hl ? { text: hl.textContent, ...pick(hl, 'color', 'font-weight') } : null,
    animations: w.getAnimations({ subtree: true }).map(a => [a.animationName || '', a.effect.getTiming().duration]),
  };
})"""

ACTIVE = r"""(sel => { const a = document.querySelector(sel.active); return a ? a.textContent.trim().slice(0, 50) : null; })"""


def run(name, page, sel):
    out = {}
    js = lambda f: page.js(f'({f})({json.dumps(sel)})')  # noqa: E731
    page.keys('Escape')
    page.move(5, 600, 0.1)
    page.keys('Ctrl+Shift+P', settle=0.02)
    out['animation right after opening'] = js(SNAPSHOT)['animations'] if js(SNAPSHOT) else 'not open'
    import time
    time.sleep(0.6)
    snap = js(SNAPSHOT)
    out.update({k: snap[k] for k in ('widget', 'glass', 'glassBefore', 'header', 'inputBox', 'input', 'list', 'rows',
                                     'visibleRows', 'active', 'key')})
    wx, wy, ww, wh = snap['widget']['box']
    hx, hy, hw, hh = snap['header']['box']
    ix, iy, iw, ih = snap['input']['box']
    out['pointer: header padding'] = page.pointer(hx + 2, hy + hh / 2)
    out['pointer: input'] = page.pointer(ix + 40, iy + ih / 2)
    r0 = snap['rows'][1]['box']
    page.move(r0[0] + r0[2] / 2, r0[1] + r0[3] / 2, 0.3)
    out['pointer: row'] = page.pointer()
    out['hovered row fill'] = page.capture(r0[0] + 2, r0[1] + 2, 1, 1).getpixel((0, 0))
    out['active row fill'] = page.capture(snap['rows'][0]['box'][0] + 2, snap['rows'][0]['box'][1] + 2, 1, 1).getpixel((0, 0))
    image = page.capture(wx - 12, max(0, wy - 6), ww + 24, min(wh + 30, 330))
    page.move(5, 600, 0.2)

    seq = []
    for key in ('Down', 'Down', 'Up', 'Up', 'Up', 'PageDown', 'End', 'Home'):
        page.keys(key, settle=0.2)
        seq.append(f'{key} -> {js(ACTIVE)}')
    out['keys'] = seq
    # (VS Code's palette is its quick open in command mode: its text starts with '>', Stroma's has no modes)
    page.keys('Ctrl+A', settle=0.1)
    page.send('Input.insertText', text='>tog' if name == 'code' else 'tog')
    import time as _t
    _t.sleep(0.5)
    after = js(SNAPSHOT)
    out['typed "tog": highlight'] = after['highlight']
    out['typed "tog": first rows'] = [x['label'] for x in after['rows']]
    page.keys('Escape', settle=0.4)
    out['after Escape'] = 'closed' if not js(SNAPSHOT) or not js(SNAPSHOT)['widget']['box'][2] else 'still open'
    return out, image


sandbox = CodeSandbox()
sandbox.start()
results, images = {}, []
for name, page in (('stroma', Page(DEVTOOLS_PORT)), ('code', sandbox.page)):
    r, img = run(name, page, APPS[name])
    results[name] = r
    images.append(img)

for key in results['stroma']:
    print(f'== {key}')
    for name in ('stroma', 'code'):
        v = results[name].get(key)
        if key in ('keys', 'rows', 'typed "tog": first rows'):
            print(f'  {name}:')
            for line in v or []:
                print('     ', line)
        else:
            print(f'  {name}: {v}')
print('captures:', side_by_side(images, ['Stroma palette', 'VS Code palette (sandbox)'], OUT / 'palette_bg.png'))
