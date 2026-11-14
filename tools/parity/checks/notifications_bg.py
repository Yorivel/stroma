"""Notification toasts, in the background (issue #16 / #17 / #18).

Both apps raise the same three toasts (info, warning, error; OK on each, Don't Show Again on the warning): Stroma by
its dev-only "Developer: Show Test Notifications", the sandbox by the parity extension's "Parity: Show Test
Notifications". Per app: the motion, the place (right edge, above the status bar), order, each toast's box, glass,
border, corners, shadow, the item's rows, icon, message, source, buttons (order, size, colours, hover), close button,
pointers, a hovered toast holding, how long each stays, Escape. Writes captures to out/notifications_<app>.png.

    python tools/parity/checks/notifications_bg.py
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page, side_by_side  # noqa: E402

APPS = {
    'stroma': dict(command='Developer: Show Test Notifications', status='.status', toasts='.notifications-toasts',
                   toast='.notification-toast', item='.notification-list-item', icon='.icon', message='.message',
                   source='.source', button='.buttons .monaco-button', close='.toolbar .icon-button'),
    'code': dict(command='>Parity: Show Test Notifications', status='.part.statusbar', toasts='.notifications-toasts',
                 toast='.notification-toast', item='.notification-list-item', icon='.notification-list-item-icon',
                 message='.notification-list-item-message', source='.notification-list-item-source',
                 button='.notification-list-item-buttons-container .monaco-button',
                 close='.notification-list-item-toolbar-container .action-label'),
}

SNAPSHOT = r"""(sel => {
  const pick = (e, ...props) => { if (!e) return null; const s = getComputedStyle(e); return Object.fromEntries(props.map(p => [p, s.getPropertyValue(p)])); };
  const r = (e, o) => { if (!e) return null; const b = e.getBoundingClientRect(), q = o ? o.getBoundingClientRect() : { left: 0, top: 0 }; return [b.left - q.left, b.top - q.top, b.width, b.height].map(v => Math.round(v * 10) / 10); };
  const toasts = [...document.querySelectorAll(sel.toast)].filter(t => t.getBoundingClientRect().height > 2);
  const status = document.querySelector(sel.status).getBoundingClientRect();
  return { count: toasts.length, toasts: toasts.map(t => {
    const b = t.getBoundingClientRect(), item = t.querySelector(sel.item), glass = getComputedStyle(t, '::before');
    return { message: t.querySelector(sel.message)?.textContent.trim().slice(0, 26),
             rightGap: Math.round(innerWidth - b.right), aboveStatus: Math.round(status.top - b.bottom), box: r(t),
             ...pick(t, 'border-top-color', 'border-top-width', 'border-top-left-radius', 'box-shadow', 'background-color', 'margin-top', 'opacity', 'transform'),
             glass: glass.content !== 'none' ? glass.backgroundColor + ' ' + glass.backdropFilter : null,
             item: { box: r(item, t), ...pick(item, 'padding-top', 'padding-left', 'line-height', 'font-size') },
             icon: { box: r(t.querySelector(sel.icon), t), ...pick(t.querySelector(sel.icon), 'color', 'margin-left', 'margin-right', 'font-size') },
             msg: { box: r(t.querySelector(sel.message), t), ...pick(t.querySelector(sel.message), 'color', 'font-size', 'line-height') },
             source: { box: r(t.querySelector(sel.source), t), text: t.querySelector(sel.source)?.textContent.trim(), ...pick(t.querySelector(sel.source), 'color', 'font-size', 'opacity') },
             buttons: [...t.querySelectorAll(sel.button)].map(x => ({ text: x.textContent.trim(), box: r(x, t), ...pick(x, 'background-color', 'color', 'border-top-color', 'border-top-width', 'border-top-left-radius', 'font-size', 'padding-left', 'cursor') })),
             close: [...t.querySelectorAll(sel.close)].filter(x => x.getBoundingClientRect().width).map(x => ({ label: x.getAttribute('aria-label'), box: r(x, t), visible: getComputedStyle(x).visibility !== 'hidden' && getComputedStyle(x).opacity !== '0' })) };
  }) };
})"""


def run(name, page, sel):
    out = {}
    js = lambda f: page.js(f'({f})({json.dumps(sel)})')  # noqa: E731
    page.keys('Escape')
    page.move(300, 300, 0.2)
    page.keys('Ctrl+Shift+P', settle=0.5)
    page.send('Input.insertText', text=sel['command'])
    time.sleep(0.6)
    page.keys('Enter', settle=0.05)
    out['motion right after'] = page.js(f"[...document.querySelectorAll({json.dumps(sel['toast'])})].flatMap(t => t.getAnimations({{subtree: true}}).map(a => [a.animationName || a.transitionProperty || a.constructor.name, a.effect.getTiming().duration, a.effect.getTiming().easing])).slice(0, 4)")
    t_shown = time.monotonic()
    time.sleep(0.8)
    s = js(SNAPSHOT)
    out['count'] = s['count']
    out['order (top to bottom)'] = [t['message'] for t in s['toasts']]
    out['toasts'] = s['toasts']
    first = s['toasts'][0]
    x, y, w, h = first['box']
    shots = [page.capture(x - 10, s['toasts'][0]['box'][1] - 10, w + 20, sum(t['box'][3] for t in s['toasts']) + 40)]
    if first['buttons']:
        bx, by, bw, bh = first['buttons'][0]['box']
        page.move(x + bx + bw / 2, y + by + bh / 2, 0.4)
        out['pointer: button'] = page.pointer()
        out['primary button hovered: fill'] = page.capture(x + bx + 2, y + by + 2, 1, 1).getpixel((0, 0))
    page.move(x + 40, y + 10, 0.3)
    out['pointer: message'] = page.pointer()
    page.move(300, 300, 0.2)

    # how long each stays (the warning held by the pointer for 3 s first)
    gone = {}
    warn = next(t for t in js(SNAPSHOT)['toasts'] if 'warning' in t['message'])
    page.move(warn['box'][0] + 40, warn['box'][1] + 10, 0)
    held_until = time.monotonic() + 3
    while time.monotonic() - t_shown < 18 and len(gone) < 3:
        if time.monotonic() > held_until:
            page.move(300, 300, 0)
            held_until = float('inf')
        now = [t['message'] for t in js(SNAPSHOT)['toasts']]
        for m in ('Parity info message.', 'Parity warning message.', 'Parity error message.'):
            if m not in gone and m not in now:
                gone[m] = round(time.monotonic() - t_shown, 1)
        time.sleep(0.2)
    out['gone after (s) (warning hovered for its first 3 s)'] = gone
    out['document has focus'] = page.js('document.hasFocus()')
    for t in js(SNAPSHOT)['toasts']:  # (leftovers)
        page.keys('Escape')
    return out, side_by_side(shots, ['toasts'], OUT / f'notifications_{name}.png')


sandbox = CodeSandbox()
sandbox.stop()  # (restarted so it loads the parity extension's latest commands)
time.sleep(4)
sandbox.start()
time.sleep(3)
results, images = {}, []
for name, page in (('stroma', Page(DEVTOOLS_PORT)), ('code', sandbox.page)):
    r, img = run(name, page, APPS[name])
    results[name] = r
    images.append(img)
for key in results['stroma']:
    print(f'== {key}')
    for name in ('stroma', 'code'):
        v = results[name].get(key)
        if isinstance(v, list) and v and isinstance(v[0], dict):
            print(f'  {name}:')
            for line in v:
                print('     ', line)
        else:
            print(f'  {name}: {v}')
print('captures:', [str(p) for p in images])
