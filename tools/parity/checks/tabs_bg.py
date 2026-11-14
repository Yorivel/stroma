"""Editor tabs and breadcrumbs, in the background: Stroma's page and the sandbox VS Code (issue #16 / #17).

Per app: the strip (height, colour, seam), the active and inactive tabs (box, padding, font, colours, icon, label,
close button), dividers, hover (fill, text colour, close button), pointers, keys on a focused tab, and the
breadcrumbs (height, padding, items, chevrons, colours, hover). Stroma has one tab, so two inactive copies of it are
added to its page for the run (its own CSS, no code change) and removed after. The sandbox opens three small files.
Writes side-by-side captures to out/tabs_bg.png.

    python tools/parity/checks/tabs_bg.py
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
    'stroma': dict(strip='.title', tab='.tabs-container .tab', label='.label', icon='.icon',
                   close='.tab-actions button', crumbs='.breadcrumbs', crumb='.breadcrumbs .item',
                   crumbLabel='.label', chevron='.separator', actions='.editor-actions'),
    'code': dict(strip='.editor-group-container.active .title', tab='.editor-group-container.active .tabs-container .tab',
                 label='.label-name', icon='.monaco-icon-label', close='.tab-actions .action-label',
                 crumbs='.editor-group-container.active .breadcrumbs-control',
                 crumb='.editor-group-container.active .breadcrumbs-control .monaco-breadcrumb-item',
                 crumbLabel='.monaco-icon-label', chevron='.codicon-breadcrumb-separator',
                 actions='.editor-group-container.active .editor-actions'),
}

# Stroma: two inactive copies of the tab after the real one (removed again by UNCLONE)
CLONE = r"""(() => {
  const t = document.querySelector('.tabs-container .tab.active');
  for (const name of ['beta.txt', 'gamma.txt']) {
    const c = t.cloneNode(true); c.classList.remove('active'); c.classList.add('parity-clone');
    c.setAttribute('aria-selected', 'false'); c.querySelector('.label').textContent = name;
    t.parentElement.appendChild(c);
  }
})()"""
UNCLONE = "document.querySelectorAll('.parity-clone').forEach(e => e.remove())"

SNAPSHOT = r"""(sel => {
  const q = s => document.querySelector(s), r = e => { if (!e) return null; const b = e.getBoundingClientRect(); return [b.left, b.top, b.width, b.height].map(v => Math.round(v * 10) / 10); };
  const pick = (e, ...props) => { if (!e) return null; const s = getComputedStyle(e); return Object.fromEntries(props.map(p => [p, s.getPropertyValue(p)])); };
  const strip = q(sel.strip), tabs = [...document.querySelectorAll(sel.tab)];
  const tab = t => {
    const tb = t.getBoundingClientRect(), label = t.querySelector(sel.label), close = t.querySelector(sel.close);
    const lb = label?.getBoundingClientRect(), cb = close?.getBoundingClientRect();
    const iconEl = t.querySelector('.codicon:not(.codicon-close):not(.codicon-close-small)') || t.querySelector(sel.icon);
    const ib = iconEl?.getBoundingClientRect();
    return {
      name: label?.textContent.trim(), active: t.classList.contains('active'), box: r(t),
      ...pick(t, 'padding-left', 'padding-right', 'font-size', 'font-weight', 'line-height', 'cursor'),
      labelColor: pick(label, 'color').color,
      labelAt: lb ? [Math.round(lb.left - tb.left), Math.round(lb.top - tb.top), Math.round(lb.width), Math.round(lb.height)] : null,
      iconBefore: iconEl ? getComputedStyle(iconEl, '::before').content : null,
      iconAt: ib ? [Math.round(ib.left - tb.left), Math.round(ib.width), Math.round(ib.height)] : null,
      close: close ? { at: [Math.round(cb.left - tb.left), Math.round(cb.top - tb.top), Math.round(cb.width), Math.round(cb.height)],
                       visible: getComputedStyle(close).opacity !== '0' && getComputedStyle(close).visibility !== 'hidden' && getComputedStyle(close.closest('.tab-actions')).opacity !== '0' && getComputedStyle(close.closest('.tab-actions')).visibility !== 'hidden',
                       ...pick(close, 'cursor', 'color', 'border-top-left-radius') } : null,
    };
  };
  const crumbs = q(sel.crumbs), cbx = crumbs?.getBoundingClientRect();
  const items = crumbs ? [...document.querySelectorAll(sel.crumb)] : [];
  return {
    strip: { box: r(strip), ...pick(strip, 'background-color') },
    tabs: tabs.slice(0, 3).map(tab),
    actions: r(q(sel.actions)),
    crumbs: crumbs ? { box: r(crumbs), ...pick(crumbs, 'padding-left', 'background-color', 'color', 'font-size') } : null,
    crumbItems: items.slice(-3).map(e => {
      const b = e.getBoundingClientRect(), ch = e.querySelector(sel.chevron), cr = ch?.getBoundingClientRect();
      return { text: e.textContent.trim(), at: [Math.round(b.left - cbx.left), Math.round(b.width), Math.round(b.height)],
               ...pick(e, 'color', 'cursor', 'padding-right'), chevron: ch ? [Math.round(cr.width), getComputedStyle(ch).display, getComputedStyle(ch).fontSize, getComputedStyle(ch).color] : null };
    }),
  };
})"""

ACTIVE = r"""(sel => { const a = document.querySelector(sel.tab + '.active'), f = document.activeElement;
  return { active: a?.textContent.trim().slice(0, 20), focused: f?.closest?.(sel.tab)?.textContent.trim().slice(0, 20) || f?.className?.toString().slice(0, 40) }; })"""


def run(name, page, sel):
    out = {}
    js = lambda f: page.js(f'({f})({json.dumps(sel)})')  # noqa: E731
    page.keys('Escape')
    page.move(5, 700, 0.2)
    snap = js(SNAPSHOT)
    out.update(snap)
    t0, t1 = snap['tabs'][0]['box'], snap['tabs'][1]['box']
    # pixels: strip, active fill, inactive at rest, divider column between the two inactive tabs
    sx, sy, sw, sh = snap['strip']['box']
    px = lambda x, y: page.capture(x, y, 1, 1).getpixel((0, 0))  # noqa: E731
    out['pixels at rest'] = {'strip (right end)': px(sx + sw - 200, sy + 5), 'active tab': px(t0[0] + 4, t0[1] + 15),
                             'inactive tab': px(t1[0] + 4, t1[1] + 15),
                             'divider column': px(snap['tabs'][2]['box'][0], t1[1] + t1[3] / 2) if len(snap['tabs']) > 2 else None,
                             'seam under inactive': px(t1[0] + 10, t1[1] + t1[3]) if t1[1] + t1[3] < sy + sh else px(t1[0] + 10, sy + sh - 1)}
    image_box = (sx, sy, min(sw, 520), sh + (snap['crumbs']['box'][3] if snap['crumbs'] else 0) + 8)
    rest = page.capture(*image_box)

    # hover an inactive tab
    page.move(t1[0] + t1[2] / 2, t1[1] + t1[3] / 2, 0.4)
    out['pointer: inactive tab'] = page.pointer()
    hov = js(SNAPSHOT)['tabs'][1]
    out['hovered inactive tab'] = {k: hov[k] for k in ('box', 'padding-right', 'labelColor', 'close')}
    out['hovered fill'] = [px(t1[0] + 4, t1[1] + y) for y in (1, 4, 15, t1[3] - 2)]
    hovered = page.capture(*image_box)
    c = hov['close']
    if c:
        cx, cy = t1[0] + c['at'][0] + c['at'][2] / 2, t1[1] + c['at'][1] + c['at'][3] / 2
        page.move(cx, cy, 0.4)
        out['pointer: close button'] = page.pointer()
        out['close button hover fill'] = px(cx - c['at'][2] / 2 + 2, cy)
    out['pointer: active tab'] = page.pointer(t0[0] + 20, t0[1] + 10)
    out['pointer: strip (empty)'] = page.pointer(sx + sw - 200, sy + 10)

    # breadcrumbs
    if snap['crumbItems']:
        cb = snap['crumbs']['box']
        last = snap['crumbItems'][-1]
        lx, ly = cb[0] + last['at'][0] + 10, cb[1] + cb[3] / 2
        page.move(lx, ly, 0.4)
        out['pointer: breadcrumb'] = page.pointer()
        out['hovered breadcrumb colour'] = js(SNAPSHOT)['crumbItems'][-1]['color']
        out['pointer: breadcrumbs (empty)'] = page.pointer(cb[0] + cb[2] - 30, ly)
    page.move(5, 700, 0.2)

    # focus after a click; keys on a tab focused from the keyboard
    page.click(t0[0] + 20, t0[1] + 10, settle=0.3)
    out['focus after clicking a tab'] = js(ACTIVE)['focused']
    page.js(f'document.querySelector({json.dumps(sel["tab"] + ".active")}).focus()')
    seq = []
    for key in ('Right', 'Right', 'Left', 'End', 'Home', 'Enter'):
        page.keys(key, settle=0.3)
        seq.append(f'{key} -> {js(ACTIVE)}')
    out['keys on a focused tab'] = seq
    page.click(t0[0] + 20, t0[1] + 10, settle=0.3)
    page.move(5, 700, 0.2)
    return out, side_by_side([rest, hovered], ['rest', 'inactive hovered'], OUT / f'tabs_{name}.png')


sandbox = CodeSandbox()
sandbox.start()
files = sandbox.HOME / 'files'
for n in ('alpha.txt', 'beta.txt', 'gamma.txt'):
    (files / n).write_text('parity test file\n')
env = {k: v for k, v in os.environ.items() if not k.startswith(('ELECTRON_', 'VSCODE_'))}
subprocess.run([str(sandbox.EXE), '--user-data-dir', str(sandbox.HOME / 'data'), '--extensions-dir',
                str(sandbox.HOME / 'extensions'), '-r', *(str(files / n) for n in ('gamma.txt', 'beta.txt', 'alpha.txt'))],
               env=env, timeout=20)
time.sleep(1.5)

stroma = Page(DEVTOOLS_PORT)
stroma.js(CLONE)
results, images = {}, []
try:
    for name, page in (('stroma', stroma), ('code', sandbox.page)):
        r, img = run(name, page, APPS[name])
        results[name] = r
        images.append(img)
finally:
    stroma.js(UNCLONE)

for key in results['stroma']:
    print(f'== {key}')
    for name in ('stroma', 'code'):
        v = results[name].get(key)
        if isinstance(v, list) and v and isinstance(v[0], (dict, str)):
            print(f'  {name}:')
            for line in v:
                print('     ', line)
        else:
            print(f'  {name}: {v}')
print('captures:', [str(p) for p in images])
