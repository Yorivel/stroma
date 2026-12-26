"""The layout controls and the secondary side bar (issue #32), in Stroma and the sandbox VS Code, in the background.

- The title bar's layout toggles: their order, labels (with the keys), pressed state, icon glyphs, size, and place
  against the window's right edge.
- Ctrl+Alt+B shows the secondary side bar: the card's place (gaps to the window's right edge, the title bar and the
  status bar), width, colours, border and corners; the title strip's height; its actions' labels; the toggle's pressed
  state and glyph afterwards. Ctrl+Alt+B again hides it.
Every number is relative to the window, so the two windows needn't be the same size.

    python tools/parity/checks/layout_bg.py
-> tools/parity/out/layout_<name>.png (the secondary side bar's top)
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page  # noqa: E402

SEL = {
    'stroma': dict(toggles='.titlebar .layout [data-toggle]', icon='.codicon',
                   aux="section.panel[aria-label='Secondary Side Bar']",
                   title="section.panel[aria-label='Secondary Side Bar'] > .title",
                   actions="section.panel[aria-label='Secondary Side Bar'] button[aria-label]",
                   titlebar='header.titlebar', statusbar='.status[data-part]'),
    'code': dict(toggles='.titlebar-right .action-label[aria-label^=Toggle], .titlebar-right .action-label[aria-label^=Customize]',
                 icon=None, aux='.part.auxiliarybar', title='.part.auxiliarybar > .title',
                 actions='.part.auxiliarybar > .title .title-actions .action-label[aria-label]',
                 titlebar='.part.titlebar', statusbar='.part.statusbar'),
}
STYLE = ['backgroundColor', 'borderTopWidth', 'borderTopColor', 'borderRadius']


def toggles(page, name):
    s = SEL[name]
    icon = f"e.querySelector('{s['icon']}')" if s['icon'] else 'e'
    return page.js(f"""[...document.querySelectorAll("{s['toggles']}")].map(e => {{ const b = e.getBoundingClientRect();
        const i = {icon}; return {{ label: e.getAttribute('aria-label'), pressed: e.getAttribute('aria-pressed'),
        glyph: getComputedStyle(i, '::before').content, fromRight: Math.round(innerWidth - b.left), top: Math.round(b.top),
        size: [Math.round(b.width), Math.round(b.height)] }}; }})""")


def aux(page, name):
    s = SEL[name]
    return page.js(f"""(() => {{ const a = document.querySelector("{s['aux']}"); if (!a || !a.getBoundingClientRect().width) return null;
        const b = a.getBoundingClientRect(), st = getComputedStyle(a);
        const t = document.querySelector("{s['titlebar']}").getBoundingClientRect();
        const f = document.querySelector("{s['statusbar']}").getBoundingClientRect();
        const title = document.querySelector("{s['title']}");
        return {{ rightGap: Math.round(innerWidth - b.right), belowTitleBar: Math.round(b.top - t.bottom),
                  aboveStatusBar: Math.round(f.top - b.bottom), width: Math.round(b.width),
                  style: Object.fromEntries({json.dumps(STYLE)}.map(k => [k, st[k]])),
                  titleHeight: title && Math.round(title.getBoundingClientRect().height),
                  actions: [...document.querySelectorAll("{s['actions']}")].map(e => e.getAttribute('aria-label')) }}; }})()""")


def measure(page, name):
    out = {'toggles before': toggles(page, name)}
    if aux(page, name):
        page.keys('Ctrl+Alt+B', settle=0.8)
    out['hidden at start'] = aux(page, name) is None
    page.keys('Ctrl+Alt+B', settle=0.8)
    out['secondary side bar'] = aux(page, name)
    out['toggles shown'] = [t for t in toggles(page, name) if 'Secondary' in (t['label'] or '')]
    box = page.box(SEL[name]['aux'])
    if box:
        page.capture(box[0], box[1], box[2], min(box[3], 120)).save(OUT / f'layout_{name}.png')
    page.keys('Ctrl+Alt+B', settle=0.8)
    out['hidden again'] = aux(page, name) is None
    return out


PICK = {
    'stroma': dict(open=".titlebar [data-toggle='Customize Layout...']", widget='.quick-input-widget',
                   titlebar='.quick-input-titlebar', buttons='.quick-input-titlebar .action-bar.right button',
                   list='.quick-input-list', row='.quick-input-list .row', focused='.quick-input-list .row.focused',
                   icon='.label .codicon', button='.item-actions button', sep='.separator', keys='.keys',
                   sidebar='aside.sidebar, .sidebar'),
    'code': dict(open=".titlebar-right .action-label[aria-label^='Customize Layout']", widget='.quick-input-widget',
                 titlebar='.quick-input-titlebar', buttons='.quick-input-right-action-bar .action-label',
                 list='.quick-input-list', row='.quick-input-list .monaco-list-row',
                 focused='.quick-input-list .monaco-list-row.focused', icon='.label-name .codicon',
                 button='.quick-input-list-entry-action-bar .action-label', sep='.quick-input-list-separator',
                 keys='.quick-input-list-entry-keybinding', sidebar='.part.sidebar'),
}


def picker(page, name):
    s = PICK[name]
    rel = "((e, r) => { if (!e) return null; const b = e.getBoundingClientRect(); return [Math.round(b.left - r.left), Math.round(b.top - r.top), Math.round(r.right - b.right), Math.round(b.width), Math.round(b.height)]; })"
    rows = f"[...document.querySelectorAll(\"{s['row']}\")]"
    out = {}
    hidden = not (page.box(s['sidebar']) or [0, 0, 0])[2]
    if hidden:
        page.keys('Ctrl+B', settle=0.6)
    page.click(*page.centre(s['open']), settle=1.0)
    out['open'] = page.js(f"!!document.querySelector('{s['widget']}') && document.querySelector('{s['widget']}').getBoundingClientRect().height > 0")
    out['frame'] = page.js(f"""(w => {{ const r = w.getBoundingClientRect(); return {{
        titlebar: {rel}(w.querySelector('{s['titlebar']}'), r), buttons: [...w.querySelectorAll("{s['buttons']}")].map(e => [e.getAttribute('aria-label'), {rel}(e, r)]),
        listTop: Math.round(w.querySelector("{s['row']}").getBoundingClientRect().top - w.querySelector('{s['titlebar']}').getBoundingClientRect().bottom),
        bottom: Math.round(r.bottom - w.querySelector('{s['list']}').getBoundingClientRect().bottom) }}; }})(document.querySelector('{s['widget']}'))""")
    out['rows'] = page.js(f"{rows}.map(r => r.getAttribute('aria-label'))")
    out['row parts'] = page.js(f"""{rows}.slice(0, 7).map(r => {{ const b = r.getBoundingClientRect();
        return {{ icons: [...r.querySelectorAll("{s['icon']}")].map(e => {rel}(e, b)), sep: {rel}(r.querySelector("{s['sep']}"), b),
                  keys: {rel}(r.querySelector("{s['keys']}") && r.querySelector("{s['keys']}").getBoundingClientRect().width ? r.querySelector("{s['keys']}") : null, b),
                  button: {rel}(r.querySelector("{s['button']}") && r.querySelector("{s['button']}").getBoundingClientRect().width ? r.querySelector("{s['button']}") : null, b),
                  focused: r.matches("{s['focused']}") }}; }})""")
    eye = f"{rows}.find(r => (r.getAttribute('aria-label') || '').startsWith('Activity Bar'))"
    page.move(*page.js(f"(b => [b.left + 60, b.top + b.height / 2])({eye}.getBoundingClientRect())"), settle=0.4)
    out['hovered row button'] = page.js(f"(e => e && e.getBoundingClientRect().width > 0)({eye}.querySelector(\"{s['button']}\"))")
    page.click(*page.js(f"(b => [b.left + b.width / 2, b.top + b.height / 2])({eye}.querySelector(\"{s['button']}\").getBoundingClientRect())"), settle=1.0)
    out['after eye: rows'] = page.js(f"{rows}.slice(0, 3).map(r => [r.getAttribute('aria-label'), r.matches(\"{s['focused']}\")])")
    out['after eye: side bar'] = page.box(s['sidebar'])
    page.keys('Enter', settle=1.0)
    out['after Enter: rows'] = page.js(f"{rows}.slice(0, 3).map(r => [r.getAttribute('aria-label'), r.matches(\"{s['focused']}\")])")
    page.keys('Escape', settle=0.6)
    out['closed by Escape'] = not page.js(f"!!document.querySelector('{s['widget']}') && document.querySelector('{s['widget']}').getBoundingClientRect().height > 0")
    if hidden:
        page.keys('Ctrl+B', settle=0.6)
    return out


PARTS = {
    'stroma': dict(activity='nav.activity', sidebar='aside.sidebar', aux="section.panel[aria-label='Secondary Side Bar']",
                   editor='main.editor', toggles=".titlebar .layout [data-toggle^='Toggle']", glyph='.codicon',
                   aux_key='Ctrl+Alt+B'),
    'code': dict(activity='.part.activitybar', sidebar='.part.sidebar', aux='.part.auxiliarybar', editor='.part.editor',
                 toggles=".titlebar-right .action-label[aria-label^='Toggle']", glyph=None, aux_key='Ctrl+Alt+B'),
}


def sides(page, name):
    s, k = PARTS[name], PICK[name]
    box = "(e => { if (!e || !e.getBoundingClientRect().width) return null; const b = e.getBoundingClientRect(); return [Math.round(b.left), Math.round(innerWidth - b.right), Math.round(b.width)]; })"
    rows = f"[...document.querySelectorAll(\"{k['row']}\")]"

    def state():
        glyph = f"e.querySelector('{s['glyph']}')" if s['glyph'] else 'e'
        return page.js(f"""({{ parts: Object.fromEntries([['activity', "{s['activity']}"], ['sidebar', "{s['sidebar']}"], ['aux', "{s['aux']}"], ['editor', "{s['editor']}"]]
              .map(([n, sel]) => [n, {box}(document.querySelector(sel))])),
            toggles: [...document.querySelectorAll("{s['toggles']}")].map(e => [e.getAttribute('aria-label'), getComputedStyle({glyph}, '::before').content]) }})""")

    def pick(label, group):
        page.click(*page.centre(k['open']), settle=1.0)
        icons = page.js(f"{rows}.slice(1, 4).map(r => getComputedStyle(r.querySelector(\"{k['icon']}\"), '::before').content)")
        row = f"{rows}.filter(r => (r.getAttribute('aria-label') || '').startsWith('{label}'))[{group}]"
        page.click(*page.js(f"(b => [b.left + 60, b.top + b.height / 2])({row}.getBoundingClientRect())"), settle=1.0)
        page.keys('Escape', settle=0.5)
        return icons

    out = {}
    hidden_side = not (page.box(s['sidebar']) or [0, 0, 0])[2]
    hidden_aux = not (page.box(s['aux']) or [0, 0, 0])[2]
    if hidden_side:
        page.keys('Ctrl+B', settle=0.6)
    if hidden_aux:
        page.keys(s['aux_key'], settle=0.8)
    out['left'] = state()
    out['picker icons (left)'] = pick('Right', 0)  # (the first "Right": Primary Side Bar Position's)
    out['right'] = state()
    out['picker icons (right)'] = pick('Left', 0)
    out['left again'] = state()
    if hidden_aux:
        page.keys(s['aux_key'], settle=0.6)
    if hidden_side:
        page.keys('Ctrl+B', settle=0.6)
    return out


def alignments(page, name):
    s, k = PARTS[name], PICK[name]
    panel = {'stroma': 'section.panel[aria-label=Panel]', 'code': '.part.panel'}[name]
    box = "(e => { if (!e || !e.getBoundingClientRect().width) return null; const b = e.getBoundingClientRect(); return [Math.round(b.left), Math.round(innerWidth - b.right), Math.round(b.top), Math.round(innerHeight - b.bottom)]; })"
    rows = f"[...document.querySelectorAll(\"{k['row']}\")]"
    parts = [('activity', s['activity']), ('sidebar', s['sidebar']), ('aux', s['aux']), ('editor', s['editor']), ('panel', panel)]
    state = lambda: page.js(f"Object.fromEntries({json.dumps(parts)}.map(([n, sel]) => [n, {box}(document.querySelector(sel))]))")
    shown = {}
    for key, sel in (('Ctrl+B', s['sidebar']), (s['aux_key'], s['aux']), ('Ctrl+J', panel)):
        shown[key] = bool((page.box(sel) or [0, 0, 0])[2])
        if not shown[key]:
            page.keys(key, settle=0.8)
    out = {}
    for label, nth in (('Left', 1), ('Right', 1), ('Justify', 0), ('Center', 0)):
        page.click(*page.centre(k['open']), settle=1.0)
        row = f"{rows}.filter(r => (r.getAttribute('aria-label') || '').startsWith('{label}'))[{nth}]"
        page.click(*page.js(f"(b => [b.left + 60, b.top + b.height / 2])({row}.getBoundingClientRect())"), settle=1.0)
        page.keys('Escape', settle=0.5)
        out[f'align {label}'] = state()
    for key, was in shown.items():
        if not was:
            page.keys(key, settle=0.6)
    return out


def positions(page, name):
    s = PARTS[name]
    panel = {'stroma': 'section.panel[aria-label=Panel]', 'code': '.part.panel'}[name]
    maximize = {'stroma': panel + " button[aria-label='Maximize Panel']", 'code': ".part.panel .action-label[aria-label^='Maximize Panel']"}[name]
    box = "(e => { if (!e || !e.getBoundingClientRect().width) return null; const b = e.getBoundingClientRect(); return [Math.round(b.left), Math.round(innerWidth - b.right), Math.round(b.top), Math.round(innerHeight - b.bottom)]; })"
    parts = [('activity', s['activity']), ('sidebar', s['sidebar']), ('aux', s['aux']), ('editor', s['editor']), ('panel', panel)]
    shown = {}
    for key, sel in (('Ctrl+B', s['sidebar']), (s['aux_key'], s['aux']), ('Ctrl+J', panel)):
        shown[key] = bool((page.box(sel) or [0, 0, 0])[2])
        if not shown[key]:
            page.keys(key, settle=0.8)
    out = {}
    for where in ('Left', 'Right', 'To Top', 'To Bottom'):
        page.keys('Ctrl+Shift+P', settle=0.6)
        text = ('>' if name == 'code' else '') + f'View: Move Panel {where}'
        page.js(f"(i => {{ i.value = {json.dumps(text)}; i.dispatchEvent(new Event('input', {{ bubbles: true }})); }})(document.querySelector('.quick-input-box input'))")
        time.sleep(0.8)
        page.keys('Enter', settle=1.2)
        out[f'panel {where}'] = page.js(f"Object.fromEntries({json.dumps(parts)}.map(([n, sel]) => [n, {box}(document.querySelector(sel))]))")
        out[f'panel {where}: maximize'] = bool(page.js(f"!!document.querySelector({json.dumps(maximize)})"))
    for key, was in shown.items():
        if not was:
            page.keys(key, settle=0.6)
    return out


def main() -> None:
    stroma = Page(DEVTOOLS_PORT)
    results = {'stroma': measure(stroma, 'stroma') | picker(stroma, 'stroma') | sides(stroma, 'stroma') | alignments(stroma, 'stroma') | positions(stroma, 'stroma')}
    code = CodeSandbox()
    code.start()
    time.sleep(1)
    results['code'] = measure(code.page, 'code') | picker(code.page, 'code') | sides(code.page, 'code') | alignments(code.page, 'code') | positions(code.page, 'code')
    print(json.dumps(results, indent=1))


if __name__ == '__main__':
    main()
