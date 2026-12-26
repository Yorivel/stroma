"""The window's frame and cards, in the background (issue #16): the shell between the cards, the title and status bars,
and each card (activity bar, side bar, editor): where it sits against the window and its neighbours (the gaps, not the
sizes, as the two windows differ in size), its corners per side, border, background and shadow.

    python tools/parity/checks/frame_bg.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, CodeSandbox, Page  # noqa: E402

SEL = {
    'stroma': dict(title='header.titlebar', activity='nav.activity', sidebar='aside.sidebar', editor='main.editor',
                   status='.status[data-part]', shell='.app'),
    'code': dict(title='.part.titlebar', activity='.part.activitybar', sidebar='.part.sidebar', editor='.part.editor',
                 status='.part.statusbar', shell='.monaco-workbench'),
}

SNAP = r"""(sel => {
  const q = s => [...document.querySelectorAll(s)].find(e => e.getBoundingClientRect().width);
  const box = e => { const b = e.getBoundingClientRect(); return { l: b.left, t: b.top, r: b.right, b: b.bottom, w: b.width, h: b.height }; };
  const p = (e, ...k) => { const s = getComputedStyle(e); return Object.fromEntries(k.map(x => [x, s.getPropertyValue(x)])); };
  const parts = Object.fromEntries(['title', 'activity', 'sidebar', 'editor', 'status'].map(k => [k, q(sel[k])]));
  const B = Object.fromEntries(Object.entries(parts).map(([k, e]) => [k, box(e)]));
  const W = innerWidth, H = innerHeight, r = v => Math.round(v * 10) / 10;
  const card = k => ({ ...p(parts[k], 'border-top-left-radius', 'border-top-right-radius', 'border-bottom-left-radius', 'border-bottom-right-radius',
                         'border-top-width', 'border-top-color', 'border-left-color', 'border-right-color', 'background-color', 'box-shadow') });
  return {
    'title bar height': r(B.title.h), 'status bar height': r(B.status.h), 'status bar bottom gap': r(H - B.status.b),
    shell: p(q(sel.shell), 'background-color').__proto__ ? getComputedStyle(q(sel.shell)).backgroundColor : null,
    'activity: from left, below title, above status': [r(B.activity.l), r(B.activity.t - B.title.b), r(B.status.t - B.activity.b)],
    'gap activity -> side bar': r(B.sidebar.l - B.activity.r),
    'side bar: below title, above status': [r(B.sidebar.t - B.title.b), r(B.status.t - B.sidebar.b)],
    'gap side bar -> editor': r(B.editor.l - B.sidebar.r),
    'editor: below title, above status, from right': [r(B.editor.t - B.title.b), r(B.status.t - B.editor.b), r(W - B.editor.r)],
    'activity width': r(B.activity.w),
    'activity card': card('activity'), 'side bar card': card('sidebar'), 'editor card': card('editor'),
  };
})"""

stroma = Page(DEVTOOLS_PORT)
sandbox = CodeSandbox()
sandbox.start()
results = {name: page.js(f'({SNAP})({json.dumps(SEL[name])})') for name, page in (('stroma', stroma), ('code', sandbox.page))}
for key in results['stroma']:
    a, b = results['stroma'][key], results['code'][key]
    mark = '  ' if a == b else '!='
    if isinstance(a, dict):
        print(f'== {key}')
        for k in a:
            m = '  ' if a[k] == b.get(k) else '!='
            print(f'  {m} {k}: {a[k]}' + ('' if a[k] == b.get(k) else f'   | VS Code {b.get(k)}'))
    else:
        print(f'{mark} {key}: {a}' + ('' if a == b else f'   | VS Code {b}'))
