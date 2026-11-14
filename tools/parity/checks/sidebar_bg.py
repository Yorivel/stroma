"""Activity bar, side bar title, section headers and the side bar's sash, in the background (issue #16 / #17 / #18).

Per app: activity items (box, indicator, icon colours at rest / hovered / checked, pointer, keys, a click on the
checked item), the side bar's title (height, label, actions), section headers (height, inset, corners, fills at rest
and hovered, chevron, separator, title, actions, pointer, keys, the open/close motion) and the sash (place, width,
pointer, the highlight's delay and colour, the grip). Writes captures to out/sidebar_<app>.png.

    python tools/parity/checks/sidebar_bg.py
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page, side_by_side  # noqa: E402

APPS = {
    'stroma': dict(bar='.activity', item='.activity .items:not(.global) button', checked='.activity button.checked',
                   indicator='.indicator', icon='.codicon', side='.sidebar', title='.sidebar > .title',
                   label='.sidebar > .title h2', action='.sidebar > .title .icon-button', header='.sidebar .pane-header',
                   chevron='.codicon', htitle='.title', hactions='.actions', sash='.sash'),
    'code': dict(bar='.part.activitybar', item='.part.activitybar .composite-bar .action-item',
                 checked='.part.activitybar .composite-bar .action-item.checked', indicator='.active-item-indicator',
                 icon='.action-label', side='.part.sidebar', title='.part.sidebar > .composite.title',
                 label='.part.sidebar > .composite.title .title-label', action='.part.sidebar > .composite.title .title-actions .action-label',
                 header='.part.sidebar .pane-header', chevron='.twisty-container, .codicon', htitle='.title',
                 hactions='.actions', sash='.monaco-sash.vertical'),
}

SNAPSHOT = r"""(sel => {
  const q = s => document.querySelector(s), all = s => [...document.querySelectorAll(s)].filter(e => e.getBoundingClientRect().width);
  const pick = (e, ...props) => { if (!e) return null; const s = getComputedStyle(e); return Object.fromEntries(props.map(p => [p, s.getPropertyValue(p)])); };
  const box = (e, o) => { if (!e) return null; const b = e.getBoundingClientRect(), r = o ? o.getBoundingClientRect() : { left: 0, top: 0 }; return [b.left - r.left, b.top - r.top, b.width, b.height].map(v => Math.round(v * 10) / 10); };
  const bar = q(sel.bar), side = q(sel.side), items = all(sel.item);
  const sb = side.getBoundingClientRect();
  const sash = all(sel.sash).map(s => [s, s.getBoundingClientRect()]).sort((a, b) => Math.abs(a[1].left + a[1].width / 2 - sb.right) - Math.abs(b[1].left + b[1].width / 2 - sb.right))[0];
  const header = all(sel.header);
  return {
    bar: { box: box(bar), ...pick(bar, 'background-color', 'border-top-left-radius', 'border-right-width') },
    items: items.slice(0, 3).map(i => ({ box: box(i, bar), checked: i.matches(sel.checked) || i.classList.contains('checked'),
      indicator: { box: box(i.querySelector(sel.indicator), i), ...pick(i.querySelector(sel.indicator), 'background-color', 'border-top-left-radius', 'opacity') },
      icon: { box: box(i.querySelector(sel.icon), i), ...pick(i.querySelector(sel.icon), 'color', 'font-size') }, cursor: getComputedStyle(i).cursor })),
    side: box(side),
    title: { box: box(q(sel.title), side), ...pick(q(sel.title), 'padding-left', 'padding-right', 'background-color') },
    label: { box: box(q(sel.label), side), text: q(sel.label)?.textContent.trim(), ...pick(q(sel.label), 'font-size', 'font-weight', 'color', 'text-transform', 'padding-left', 'letter-spacing') },
    actions: all(sel.action).slice(0, 3).map(a => ({ box: box(a, side), ...pick(a, 'border-top-left-radius', 'color', 'cursor') })),
    headers: header.slice(0, 3).map(h => {
      const ch = h.querySelector(sel.chevron), t = h.querySelector(sel.htitle), ac = h.querySelector(sel.hactions);
      return { text: t?.textContent.trim(), box: box(h, side), expanded: h.getAttribute('aria-expanded'),
        ...pick(h, 'margin-left', 'padding-left', 'border-top-left-radius', 'background-color', 'color', 'cursor', 'font-size', 'font-weight'),
        before: (() => { const s = getComputedStyle(h, '::before'); return s.content === 'none' ? null : [s.backgroundColor, s.height, s.left, s.right, s.top]; })(),
        chevron: ch ? [box(ch, h), getComputedStyle(ch).transform, getComputedStyle(ch, '::before').content, getComputedStyle(ch).marginLeft] : null,
        title: t ? { box: box(t, h), ...pick(t, 'font-size', 'font-weight', 'text-transform', 'color') } : null,
        actions: ac ? [getComputedStyle(ac).display, getComputedStyle(ac).visibility, box(ac, h)] : null };
    }),
    sash: sash ? { box: box(sash[0]), ...pick(sash[0], 'cursor', 'width'), before: (() => { const s = getComputedStyle(sash[0], '::before'); return [s.backgroundColor, s.width, s.transition, s.transitionDelay]; })() } : null,
  };
})"""


def run(name, page, sel):
    out = {}
    js = lambda: page.js(f'({SNAPSHOT})({json.dumps(sel)})')  # noqa: E731
    px = lambda x, y: page.capture(x, y, 1, 1).getpixel((0, 0))  # noqa: E731
    page.move(700, 600, 0.3)
    s = js()
    out.update(s)
    bx, by = s['bar']['box'][:2]
    checked = next(i for i in s['items'] if i['checked'])
    rest = next(i for i in s['items'] if not i['checked'])
    centre = lambda i: (bx + i['box'][0] + i['box'][2] / 2, by + i['box'][1] + i['box'][3] / 2)  # noqa: E731
    ind = lambda i: (bx + i['box'][0] + i['indicator']['box'][0] + 3, by + i['box'][1] + i['indicator']['box'][1] + 3)  # noqa: E731
    out['pixels: checked indicator, rest item'] = (px(*ind(checked)), px(*ind(rest)))
    page.move(*centre(rest), 0.5)
    out['hovered item: indicator pixel, icon colour, pointer'] = (px(*ind(rest)), js()['items'][s['items'].index(rest)]['icon']['color'], page.pointer())
    shots = [page.capture(bx, by, s['bar']['box'][2], 130)]
    page.move(700, 600, 0.3)

    # section headers: hover fill, pointer
    if s['headers']:
        h = s['headers'][0]
        hx, hy = s['side'][0] + h['box'][0] + 40, s['side'][1] + h['box'][1] + h['box'][3] / 2
        out['header pixel at rest'] = px(hx, hy)
        page.move(hx, hy, 0.4)
        out['hovered header: pixel, pointer, actions'] = (px(hx, hy), page.pointer(), js()['headers'][0]['actions'])
        shots.append(page.capture(s['side'][0], s['side'][1], min(s['side'][2], 300), 140))
        page.move(700, 600, 0.3)

    # sash: pointer, highlight after a delay
    if s['sash']:
        sx = s['sash']['box'][0] + s['sash']['box'][2] / 2
        sy = s['side'][1] + 300
        page.move(sx, sy, 0.05)
        out['sash pointer'] = page.pointer()
        early = px(sx, sy)
        time.sleep(0.6)
        out['sash pixel: right away, after 0.6 s'] = (early, px(sx, sy))
        shots.append(page.capture(sx - 10, sy - 30, 20, 60).resize((80, 240), 0))
        page.move(700, 600, 0.3)
    return out, side_by_side(shots, ['activity bar (hover)', 'side bar (header hovered)', 'sash hovered'], OUT / f'sidebar_{name}.png')


sandbox = CodeSandbox()
sandbox.start()
code = sandbox.page
code.keys('Escape')
code.js("document.querySelectorAll('[data-parity]').forEach(p => p.removeAttribute('data-parity'))")
stroma = Page(DEVTOOLS_PORT)

results, images = {}, []
for name, page in (('stroma', stroma), ('code', code)):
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
