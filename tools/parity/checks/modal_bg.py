"""The modal around Settings (issue #21, piece 1), in Stroma and the sandbox VS Code, in the background: the backdrop,
the card's place and size against the window's, its frame, the header (height, colours, title, buttons, separator),
what closes it (Escape, a press on the backdrop), and the keyboard while it is open (the command palette held back,
Tab kept inside).

    python tools/parity/checks/modal_bg.py
-> tools/parity/out/modal_<name>.png
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page  # noqa: E402

SEL = {
    'stroma': dict(block='.modal-block', box='.modal-box', part='.modal-part', header='.modal-header',
                   title='.modal-title', buttons='.modal-actions .icon-button', sep='.modal-actions .separator'),
    'code': dict(block='.monaco-modal-editor-block', box='.modal-editor-resizable', part='.modal-editor-part',
                 header='.modal-editor-header', title='.modal-editor-title',
                 buttons='.modal-editor-action-container .action-label', sep='.modal-editor-action-separator'),
}
MEASURE = r"""((S) => {
  const q = (s) => document.querySelector(s), st = (e) => getComputedStyle(e);
  const rect = (e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(v => Math.round(v * 10) / 10); };
  if (!q(S.block)) return null;
  const part = q(S.part), header = q(S.header), title = q(S.title), sep = q(S.sep);
  const textX = (() => { const w = document.createTreeWalker(title, NodeFilter.SHOW_TEXT); let n; while ((n = w.nextNode())) if (n.textContent.trim()) { const r = document.createRange(); r.selectNodeContents(n); return Math.round(r.getBoundingClientRect().x); } })();
  return {
    window: [innerWidth, innerHeight],
    block: st(q(S.block)).backgroundColor,
    box: rect(q(S.box)),
    part: { border: st(part).borderTopWidth + ' ' + st(part).borderTopColor, radius: st(part).borderTopLeftRadius, bg: st(part).backgroundColor,
            shadow: st(q(S.box).firstElementChild && q(S.box).firstElementChild !== part ? q(S.box).firstElementChild : q(S.box)).boxShadow },
    header: { rect: rect(header), bg: st(header).backgroundColor, fg: st(header).color, border: st(header).borderBottomWidth + ' ' + st(header).borderBottomColor },
    title: { text: title.textContent.trim(), x: Math.round(title.getBoundingClientRect().x), textX, size: st(title).fontSize, weight: st(title).fontWeight },
    buttons: [...document.querySelectorAll(S.buttons)].filter(b => b.getBoundingClientRect().width).map(b => [b.getAttribute('aria-label'), rect(b)]),
    sep: sep ? [rect(sep), st(sep).opacity] : null,
  };
})"""


def is_open(page, name):
    return page.js(f"!!document.querySelector({json.dumps(SEL[name]['block'])})")


def open_modal(page, name):
    page.keys('Escape', settle=0.3)
    if name == 'stroma':
        page.keys('Ctrl+,', settle=0.6)
    else:
        page.keys('Ctrl+Shift+P', settle=0.6)
        page.send('Input.insertText', text='Preferences: Open Settings (UI)')
        time.sleep(0.8)
        page.keys('Enter', settle=2.0)


def run(name, page):
    if not is_open(page, name):
        open_modal(page, name)
    m = page.js(MEASURE + f'({json.dumps(SEL[name])})')
    page.capture().save(OUT / f'modal_{name}.png')
    print(f'== {name}')
    if not m:
        print('   not open')
        return
    w, h = m['window']
    x, y, bw, bh = m['box']
    print(f"   window {w}x{h}; card {bw}x{bh} at {x},{y} = {bw / w:.3f} of the width, centred x: {abs(x - (w - bw) / 2) < 1}")
    for k in ('block', 'part', 'header', 'title', 'buttons', 'sep'):
        print(f'   {k}: {m[k]}')
    # what closes it
    page.keys('Escape', settle=0.4)
    esc = not is_open(page, name)
    open_modal(page, name)
    page.click(5, h - 5, settle=0.4)  # (the backdrop, bottom left)
    backdrop = not is_open(page, name)
    print(f'   Escape closes: {esc}; a press on the backdrop closes: {backdrop}')
    # the keyboard while it is open (piece 2): the window's shortcuts held back, Tab kept inside
    open_modal(page, name)
    held = {}
    for combo in ('Ctrl+Shift+P', 'F1'):
        page.keys(combo, settle=0.5)
        held[combo] = not page.js("!!document.querySelector('.quick-input-widget:not([style*=\"display: none\"])')")
    inside = []
    for _ in range(12):
        page.keys('Tab', settle=0.08)
        inside.append(page.js(f"!!document.activeElement?.closest({json.dumps(SEL[name]['block'])})"))
    print(f'   the command palette held back: {held}; Tab x12 stays inside: {all(inside)}')
    page.keys('Escape', settle=0.4)


if __name__ == '__main__':
    stroma = Page(DEVTOOLS_PORT)
    sb = CodeSandbox()
    sb.start()
    for name, page in (('stroma', stroma), ('code', sb.page)):
        run(name, page)
