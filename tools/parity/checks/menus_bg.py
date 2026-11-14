"""Menus, in the background: Stroma's page and the sandbox VS Code (issue #16 / #17 / #18). Nothing touches the user's
mouse, keyboard or screen. Needs `npm run dev:parity` running; starts the sandbox VS Code if it isn't.

Per app: the File menu's structure (container, items, separators, the open animation), the hover (colour, pointer),
pointers on titles / items / disabled items / separators, and a keyboard sequence (what is focused after each key).

    python tools/parity/checks/menus_bg.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page, side_by_side  # noqa: E402

APPS = {
    'stroma': dict(title='.menubar .menu', menu='.monaco-menu-container', item='.action-menu-item',
                   separator='.separator', label='.action-label'),
    'code': dict(title='.menubar .menubar-menu-button', menu='.menubar-menu-items-holder',
                 item='.menubar-menu-items-holder .action-item:not(:has(.separator)) .action-menu-item',
                 separator='.menubar-menu-items-holder .separator', label='.action-label'),
}

SNAPSHOT = r"""(sel => {
  const menu = document.querySelector(sel.menu);
  if (!menu) return null;
  const m = menu.getBoundingClientRect(), cs = getComputedStyle(menu);
  const pick = (e, ...props) => { const s = getComputedStyle(e); return Object.fromEntries(props.map(p => [p, s.getPropertyValue(p)])); };
  const inner = menu.querySelector('.monaco-menu') || menu;
  const items = [...document.querySelectorAll(sel.item)].map(a => {
    const r = a.getBoundingClientRect(), label = a.querySelector(sel.label);
    const li = a.closest('.action-item') || a;
    return { label: (label?.textContent || '').trim(), x: Math.round(r.left - m.left), y: Math.round(r.top - m.top),
             w: Math.round(r.width), h: Math.round(r.height),
             disabled: a.disabled === true || li.classList.contains('disabled'),
             labelPad: label ? pick(label, 'padding-left', 'padding-right', 'font-size') : null,
             radius: getComputedStyle(a).borderRadius, cursor: getComputedStyle(a).cursor };
  });
  const seps = [...document.querySelectorAll(sel.separator)].map(s => {
    const r = s.getBoundingClientRect(); return { y: Math.round(r.top - m.top), h: Math.round(r.height), ...pick(s, 'margin-top', 'margin-bottom', 'border-bottom-color', 'border-bottom-width', 'background-color', 'height') };
  });
  const anims = menu.getAnimations({ subtree: true }).map(a => [a.animationName || a.constructor.name, a.effect.getTiming().duration, a.effect.getTiming().easing, a.effect.target?.className || '', a.effect.pseudoElement || '']);
  return { box: [Math.round(m.left), Math.round(m.top), Math.round(m.width), Math.round(m.height)],
           container: pick(menu, 'border-top-width', 'border-top-color', 'border-top-left-radius', 'box-shadow', 'min-width', 'font-size', 'color'),
           inner: pick(inner, 'padding-top', 'padding-bottom', 'border-top-width', 'border-top-color', 'border-top-left-radius', 'font-size'),
           items, separators: seps, animations: anims };
})"""

FOCUSED = r"""(sel => {
  const a = document.activeElement;
  const focusedItem = document.querySelector('.action-item.focused .action-menu-item') ||
                      (a && a.matches && a.matches(sel.item) ? a : null);
  if (focusedItem) return 'item: ' + (focusedItem.querySelector(sel.label)?.textContent || '').trim();
  if (a && a.closest && a.closest(sel.title)) return 'title: ' + a.textContent.trim();
  if (a && a.closest && a.closest(sel.menu)) return 'the menu itself';
  return 'elsewhere: ' + (a ? a.tagName.toLowerCase() + '.' + [...a.classList].join('.') : 'none');
})"""


def run(name, page, sel):
    out = {}
    js = lambda f: page.js(f'({f})({json.dumps(sel)})')  # noqa: E731
    page.keys('Escape')
    page.keys('Escape')
    tx, ty = page.centre(sel['title'], 0)
    out['title pointer'] = page.pointer(tx, ty)
    page.click(tx, ty, settle=0.05)
    out['animation right after opening'] = js(SNAPSHOT)['animations']
    page.move(tx, ty + 400, 0.6)
    snap = js(SNAPSHOT)
    out['structure'] = {k: snap[k] for k in ('box', 'container', 'inner')}
    out['items'] = [(i['label'], i['x'], i['y'], i['w'], i['h'], i['disabled'], i['radius'], i['cursor'],
                     i['labelPad']['padding-left'] if i['labelPad'] else None) for i in snap['items'][:6]]
    out['separators'] = snap['separators'][:2]
    first = snap['items'][0]
    mx, my = snap['box'][0], snap['box'][1]
    ix, iy = mx + first['x'] + 4, my + first['y'] + first['h'] / 2
    page.move(ix, iy, 0.4)
    out['first item hovered: pointer'] = page.pointer()
    out['first item hovered: fill'] = page.capture(ix - 2, iy - 2, 1, 1).getpixel((0, 0))
    out['first item hovered: focused'] = js(FOCUSED)
    disabled = next((i for i in snap['items'] if i['disabled']), None)
    if disabled:
        out['disabled item pointer'] = page.pointer(mx + disabled['x'] + 30, my + disabled['y'] + disabled['h'] / 2)
    menu_image = page.capture(snap['box'][0] - 10, 0, snap['box'][2] + 20, min(snap['box'][3] + 40, 300))
    page.move(snap['box'][0] + snap['box'][2] + 300, ty + 200, 0.3)  # (outside the menu: nothing hovered)

    # Keyboard, from the menu opened by the pointer (nothing focused yet)
    seq = []
    for key in ('Down', 'Down', 'Up', 'Up', 'End', 'Home', 'Right', 'Left', 'Escape', 'Escape'):
        page.keys(key, settle=0.25)
        seq.append(f'{key} -> {js(FOCUSED)}')
    out['keys'] = seq
    page.keys('Escape')
    return out, menu_image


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
        if isinstance(v, list) and v and isinstance(v[0], (list, tuple, str)) and key in ('items', 'keys'):
            print(f'  {name}:')
            for line in v:
                print('     ', line)
        else:
            print(f'  {name}: {v}')
print('captures:', side_by_side(images, ['Stroma File menu', 'VS Code File menu (sandbox)'], OUT / 'menus_bg.png'))
