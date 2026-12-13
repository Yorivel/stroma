"""The panel with the Output view (issue #24), in Stroma and the sandbox VS Code, in the background: the card and its
sash against the editor area, the title strip (height, colours, the Output tab), every action in the strip (place
against the strip's right end, size, colours), and the output text (font, margin, line height, the log colours).
Every number is relative to the part it sits in, so the two windows needn't be the same size.

    python tools/parity/checks/panel_bg.py
-> tools/parity/out/panel_<name>.png (the strip and the first lines)
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page  # noqa: E402

SEL = {
    'stroma': dict(panel='section.panel[aria-label=Panel]', title='section.panel[aria-label=Panel] .title',
                   tab='section.panel[aria-label=Panel] .tab', actions='section.panel[aria-label=Panel] .editor-actions', editor='main.editor', text='.output',
                   line='.output .line'),
    'code': dict(panel='.part.panel', title='.part.panel > .title', tab='.part.panel .composite-bar .action-item.checked',
                 actions='.part.panel > .title > .title-actions', editor='.part.editor',
                 text='.part.panel .output-view .view-lines', line='.part.panel .output-view .view-line'),
}
PROPS = ['fontFamily', 'fontSize', 'lineHeight', 'color', 'backgroundColor', 'padding', 'borderRadius', 'border',
         'cursor']
MEASURE = r"""((S, P) => {
  const q = (s, root = document) => root.querySelector(s);
  const rect = (e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; };
  const rel = (e, to) => { if (!e || !to) return null; const a = rect(e), b = rect(to); return [a[0] - b[0], a[1] - b[1], a[2], a[3]].map(v => Math.round(v * 10) / 10); };
  const st = (e) => { if (!e) return null; const s = getComputedStyle(e), o = {}; for (const k of P) o[k] = s[k]; return o; };
  const panel = q(S.panel), title = q(S.title), editor = q(S.editor);
  if (!panel) return null;
  const tr = title.getBoundingClientRect();
  // (the visible pieces of the strip's right end, by what they show: boxes, buttons, the separator)
  const pieces = [...q(S.actions).querySelectorAll('input, .monaco-select-box, a.action-label, button, [role=separator], .action-item.select-container select')]
    .filter(e => e.getBoundingClientRect().width > 0)
    .map(e => { const r = e.getBoundingClientRect(); return [e.getAttribute('aria-label') || e.className.toString().slice(0, 40),
      Math.round(tr.right - r.right), Math.round(r.top - tr.top), Math.round(r.width), Math.round(r.height)]; });
  const line = q(S.line);
  return { panel: rel(panel, editor.parentElement), editor: rel(editor, editor.parentElement), panelStyle: st(panel),
    title: rel(title, panel), titleStyle: st(title), tab: rel(q(S.tab), panel), tabStyle: st(q(S.tab)), pieces,
    text: rel(q(S.text), panel), line: line ? [rel(line, q(S.text)), st(line)] : null };
})"""


def measure(page: Page, name: str) -> dict:
    return page.js(f'{MEASURE}({json.dumps(SEL[name])}, {json.dumps(PROPS)})')


def main() -> None:
    results = {}
    stroma = Page(DEVTOOLS_PORT)
    if not (stroma.box('section.panel[aria-label=Panel]') or [0, 0, 0])[2]:
        stroma.keys('Ctrl+J')
        time.sleep(0.5)
    results['stroma'] = measure(stroma, 'stroma')

    code = CodeSandbox()
    code.start()
    if not (code.page.box('.part.panel .output-view') or [0, 0, 0])[2]:
        code.page.keys('Ctrl+Shift+U')
        time.sleep(1.5)
    results['code'] = measure(code.page, 'code')

    for name, page in (('stroma', stroma), ('code', code.page)):
        box = page.box(SEL[name]['panel'])
        if box:
            page.capture(box[0], box[1], box[2], min(box[3], 140)).save(OUT / f'panel_{name}.png')
    print(json.dumps(results, indent=1))


if __name__ == '__main__':
    main()
