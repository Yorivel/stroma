"""The welcome page, in the background (issue #16 / #17): Stroma with no game set up, and the sandbox VS Code's
Welcome editor.

Stroma shows its welcome page only while no game is set up, so the check starts the debug build with empty user data
(STROMA_USER_DATA: a folder of its own, with a version recorded so the first start's onboarding stays away) and its
own WebView2 profile and DevTools port; it uses the running dev server (`npm run dev:parity`) and is closed again at
the end. The dev user data and library are never touched.

Per app, against the editor area it sits in: the grid (columns, rows, maximum width, padding), the header's place
(a fraction of the height), the title, subtitle and section headings (size, weight, colour, line height, margins),
the Start list's links (colour, size, icon, gap, pointer, hover colour and underline), and the page's font. Writes
captures to out/welcome_<app>.png.

    python tools/parity/checks/welcome_bg.py
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import OUT, CodeSandbox, Page, side_by_side  # noqa: E402

PORT = 9335  # (the DevTools of the Stroma with empty user data)
REPO = Path(__file__).resolve().parents[3]

SEL = {
    'stroma': dict(editor='main', page='.gettingStartedContainer', grid='.gettingStartedCategoriesContainer'),
    'code': dict(editor='.editor-group-container.active .editor-container', page='.gettingStartedContainer',
                 grid='.gettingStartedCategoriesContainer'),
}

SNAPSHOT = r"""(sel => {
  const q = s => [...document.querySelectorAll(s)].find(e => e.getBoundingClientRect().width);
  const pick = (e, ...props) => { if (!e) return null; const s = getComputedStyle(e); return Object.fromEntries(props.map(p => [p, s.getPropertyValue(p)])); };
  const ed = q(sel.editor).getBoundingClientRect(), page = q(sel.page), grid = q(sel.grid);
  const rel = e => { if (!e) return null; const b = e.getBoundingClientRect(); return [Math.round(b.left - ed.left), Math.round(b.top - ed.top), Math.round(b.width), Math.round(b.height)]; };
  const h1 = q('.header h1, h1.product-name'), sub = q('.subtitle'), h2 = q('.start-container h2, .index-list h2');
  const link = q('.start-container .button-link'), icon = link && link.querySelector('.codicon, .icon-widget'), li = link && link.closest('li');
  const cols = [...document.querySelectorAll('.categories-column')].filter(e => e.getBoundingClientRect().width);
  return {
    editor: [Math.round(ed.width), Math.round(ed.height)],
    page: { box: rel(page), ...pick(page, 'font-family', 'font-size', 'color', 'background-color', 'overflow-y') },
    grid: { box: rel(grid), ...pick(grid, 'display', 'grid-template-columns', 'grid-template-rows', 'max-width', 'padding', 'column-gap', 'row-gap') },
    'header top / editor height': h1 ? Math.round(rel(h1)[1] / ed.height * 1000) / 1000 : null,
    columns: cols.map(c => rel(c)),
    h1: h1 && { text: h1.textContent.trim(), box: rel(h1), ...pick(h1, 'font-size', 'font-weight', 'color', 'line-height', 'margin', 'letter-spacing') },
    subtitle: sub && { box: rel(sub), ...pick(sub, 'font-size', 'font-weight', 'color', 'line-height', 'margin') },
    h2: h2 && { text: h2.textContent.trim(), box: rel(h2), ...pick(h2, 'font-size', 'font-weight', 'color', 'line-height', 'margin', 'padding') },
    li: li && pick(li, 'line-height', 'padding', 'margin', 'list-style-type', 'font-size'),
    link: link && { text: link.textContent.trim(), box: rel(link), ...pick(link, 'color', 'font-size', 'padding', 'cursor', 'text-decoration-line', 'background-color', 'border-top-width') },
    icon: icon && { box: rel(icon), ...pick(icon, 'font-size', 'padding-right', 'color', 'vertical-align') },
  };
})"""


def run(name, page, sel):
    js = lambda: page.js(f'({SNAPSHOT})({json.dumps(sel)})')  # noqa: E731
    page.move(5, 5, 0.3)
    out = js()
    lb = out['link'] and out['link']['box']
    shots = []
    if lb:
        ed = page.js(f"(() => {{ const b = document.querySelector({json.dumps(sel['editor'])}).getBoundingClientRect(); return [b.left, b.top]; }})()")
        x, y = ed[0] + lb[0] + lb[2] / 2, ed[1] + lb[1] + lb[3] / 2
        page.move(x, y, 0.4)
        h = js()['link']
        out['link hovered: colour, underline, pointer'] = (h['color'], h['text-decoration-line'], page.pointer(x, y))
        g = out['grid']['box']
        shots.append(page.capture(ed[0] + g[0], ed[1] + g[1], min(g[2], 900), min(g[3], 500)))
        page.move(5, 5, 0.3)
    return out, side_by_side(shots, ['link hovered'], OUT / f'welcome_{name}.png')


# Stroma with empty user data
folder = Path(tempfile.mkdtemp(prefix='stroma-welcome-'))
(folder / 'data' / 'User').mkdir(parents=True)
(folder / 'data' / 'User' / 'State.toml').write_text('last-version = "0.0.0"\n', encoding='utf-8')
exe = REPO / 'src-tauri/target/debug/stroma.exe'
env = {k: v for k, v in os.environ.items() if not k.startswith('STROMA_')}
env.update(STROMA_USER_DATA=str(folder / 'data'), WEBVIEW2_USER_DATA_FOLDER=str(folder / 'webview'),
           WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f'--remote-debugging-port={PORT} --disable-features=CalculateNativeWinOcclusion '
                                                 '--disable-renderer-backgrounding --disable-background-timer-throttling')
proc = subprocess.Popen([str(exe)], cwd=folder, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    stroma = Page(PORT, 'localhost')
    deadline = time.monotonic() + 40
    while True:
        try:
            if stroma.js("!!document.querySelector('.gettingStartedContainer')"):
                break
        except (RuntimeError, StopIteration, OSError):
            stroma._ws = None
        if time.monotonic() > deadline:
            raise TimeoutError("Stroma with empty user data didn't show its welcome page")
        time.sleep(1)
    time.sleep(1)

    # VS Code: its Welcome editor, in the sandbox
    sandbox = CodeSandbox()
    sandbox.start()
    code = sandbox.page
    code.keys('Ctrl+Shift+P', settle=0.6)
    code.send('Input.insertText', text='>Help: Welcome')
    time.sleep(0.8)
    code.keys('Enter', settle=2.5)

    results, images = {}, []
    for name, page in (('stroma', stroma), ('code', code)):
        r, img = run(name, page, SEL[name])
        results[name] = r
        images.append(img)
finally:
    proc.kill()
    proc.wait(10)
    shutil.rmtree(folder, ignore_errors=True)

for key in results['stroma']:
    print(f'== {key}')
    for name in ('stroma', 'code'):
        print(f'  {name}: {results[name].get(key)}')
print('captures:', [str(p) for p in images])
