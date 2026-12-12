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
                   titlebar='header.titlebar', statusbar='footer.status'),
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


def main() -> None:
    results = {'stroma': measure(Page(DEVTOOLS_PORT), 'stroma')}
    code = CodeSandbox()
    code.start()
    time.sleep(1)
    results['code'] = measure(code.page, 'code')
    print(json.dumps(results, indent=1))


if __name__ == '__main__':
    main()
