"""The Keyboard Shortcuts page (issue #22), in Stroma and the sandbox VS Code, in the background: each opened in its
modal (Ctrl+K Ctrl+S), then the search box and its buttons, the header row, the first rows (cells, key caps,
every other row's colour) placed against the page, and the hovered and selected row's colours. Every number is
relative to the page, so the two windows needn't be the same size. VS Code's When column has no counterpart.

    python tools/parity/checks/keybindings_bg.py
-> tools/parity/out/keybindings_<name>.png
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page  # noqa: E402

SEL = {
    'stroma': dict(th='.header .monaco-table-th', search='.search-container', input='.search-container input',
                   buttons='.keybindings-search-actions-container .icon-button'),
    'code': dict(th='.monaco-table-th', search='.search-container .monaco-inputbox', input='.search-container input',
                 buttons='.keybindings-search-actions-container .action-label, .keybindings-search-actions-container .monaco-custom-toggle'),
}
MEASURE = r"""((S) => {
  const ed = document.querySelector('.keybindings-editor'); const E = ed.getBoundingClientRect();
  const rel = (e) => { if (!e) return null; const r = e.getBoundingClientRect(); return [r.x - E.x, r.y - E.y, r.width, r.height].map(v => Math.round(v * 10) / 10); };
  const st = (e, ks) => { if (!e) return null; const s = getComputedStyle(e), o = {}; for (const k of ks) o[k] = s[k]; return o; };
  const rows = [...ed.querySelectorAll('.monaco-list-row')].slice(0, 3);
  const tr = (r) => r.querySelector('.monaco-table-tr') || r;
  return {
    editor: getComputedStyle(ed).padding,
    search: [rel(ed.querySelector(S.search)), st(ed.querySelector(S.search), ['backgroundColor', 'borderRadius'])],
    input: st(ed.querySelector(S.input), ['padding', 'fontSize', 'lineHeight']),
    buttons: [...ed.querySelectorAll(S.buttons)].map(b => [b.getAttribute('aria-label'), rel(b)]),
    th: [...ed.querySelectorAll(S.th)].map(t => [t.innerText, rel(t)[0], rel(t)[1], rel(t)[3], st(t, ['paddingLeft', 'fontWeight', 'backgroundColor'])]),
    rows: rows.map(r => [rel(r), getComputedStyle(tr(r)).backgroundColor, getComputedStyle(r).backgroundColor]),
    cells: [...rows[0].querySelectorAll('.monaco-table-td')].map(td => [rel(td)[0], st(td, ['paddingLeft'])]),
    key: rel(rows[0].querySelector('.monaco-keybinding-key')),
  };
})"""


def measure(page: Page, name: str) -> dict:
    return page.js(f'{MEASURE}({json.dumps(SEL[name])})')


def open_page(page: Page) -> None:
    if not page.js("!!document.querySelector('.keybindings-editor')"):
        page.keys('Ctrl+K')
        page.keys('Ctrl+S')
        time.sleep(1.5)


def main() -> None:
    stroma = Page(DEVTOOLS_PORT)
    code = CodeSandbox()
    code.start()
    out = {}
    for name, page in (('stroma', stroma), ('code', code.page)):
        open_page(page)
        out[name] = measure(page, name)
        box = page.box('.keybindings-editor')
        page.capture(box[0], box[1], box[2], min(box[3], 300)).save(OUT / f'keybindings_{name}.png')
    for key in out['stroma']:
        print(f'{key}:\n  stroma {json.dumps(out["stroma"][key])}\n  code   {json.dumps(out["code"][key])}')


if __name__ == '__main__':
    main()
