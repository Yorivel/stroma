"""The first start's onboarding, in the background (#36): Stroma with new user data, and the sandbox VS Code's
"Welcome Onboarding 2026" (what a new install of VS Code shows while `workbench.welcomePage.experimentalOnboarding`
is on, its default), opened through its Developer command.

Both steps, per app: the card, its close button, the progress dots, the step's title and subtitle (with the key
labels), the theme section, the first theme card and its label, the footer and its buttons (box, type, colours,
border, corners). Stroma is signed in when this PC has a Nexus key and VS Code isn't, so the sign-in step's own
buttons differ; everything else should match but where noted (Stroma's four themes in one row, as VS Code's four
when it leaves out Solarized; VS Code's six in two rows of three). Writes captures to out/onboarding_<step>.png.

Stroma: the debug build (`npx tauri build --debug --no-bundle`, or the dev server with `npm run dev:parity`), started
with empty user data of its own and closed again at the end. VS Code's onboarding is closed again (Escape).

    python tools/parity/checks/onboarding_bg.py
"""
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import OUT, CodeSandbox, Page, side_by_side  # noqa: E402

PORT = 9336  # (the DevTools of the Stroma with new user data)
REPO = Path(__file__).resolve().parents[3]

SNAPSHOT = r"""(() => {
  const at = s => [...document.querySelectorAll(s)].find(e => e.getBoundingClientRect().width);
  const card = at('.onboarding-a-card').getBoundingClientRect();
  const look = s => { const e = at(s); if (!e) return null; const b = e.getBoundingClientRect(), c = getComputedStyle(e);
    return { box: [b.x - card.x, b.y - card.y, b.width, b.height].map(Math.round), type: `${c.fontSize} ${c.fontWeight} ${c.lineHeight}`,
             colour: c.color, bg: c.backgroundColor, border: `${c.borderTopWidth} ${c.borderTopColor}`, radius: c.borderTopLeftRadius }; };
  return Object.fromEntries(['.onboarding-a-card', '.onboarding-a-close-btn', '.onboarding-a-progress-dot.active',
    '.onboarding-a-progress-dot:not(.active)', '.onboarding-a-signin-brand-icon', '.onboarding-a-signin-title',
    '.onboarding-a-signin-subtitle', '.onboarding-a-signin-footer', '.onboarding-a-signin-disclaimer',
    '.onboarding-a-signin-disclaimer a', '.onboarding-a-step-title', '.onboarding-a-step-subtitle', '.onboarding-a-kbd',
    '.onboarding-a-section-label', '.onboarding-a-theme-hint', '.onboarding-a-theme-card', '.onboarding-a-theme-label',
    '.onboarding-a-footer', '.onboarding-a-footer-right .onboarding-a-btn-secondary',
    '.onboarding-a-footer-right .onboarding-a-btn-primary'].map(s => [s, look(s)]));
})()"""
NEXT = "document.querySelector('.onboarding-a-footer-right .onboarding-a-btn:last-child')"


def centre(page: Page, js: str) -> tuple[float, float]:
    return page.js(f'(() => {{ const b = {js}.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; }})()')


def wait_for(page: Page, js: str, what: str, seconds: float = 40) -> None:
    deadline = time.monotonic() + seconds
    while True:
        try:
            if page.js(js):
                return
        except (RuntimeError, StopIteration, OSError):
            page._ws = None
        if time.monotonic() > deadline:
            raise TimeoutError(what)
        time.sleep(0.5)


folder = Path(tempfile.mkdtemp(prefix='stroma-onboarding-'))
env = {k: v for k, v in os.environ.items() if not k.startswith('STROMA_')}
env.update(STROMA_USER_DATA=str(folder / 'data'), WEBVIEW2_USER_DATA_FOLDER=str(folder / 'webview'),
           WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f'--remote-debugging-port={PORT} --disable-features=CalculateNativeWinOcclusion '
                                                 '--disable-renderer-backgrounding --disable-background-timer-throttling')
proc = subprocess.Popen([str(REPO / 'src-tauri/target/debug/stroma.exe')], env=env, stdout=subprocess.DEVNULL,
                        stderr=subprocess.DEVNULL)
try:
    stroma = Page(PORT)
    wait_for(stroma, "!!document.querySelector('.onboarding-a-overlay.visible')", "Stroma didn't show its onboarding")

    sandbox = CodeSandbox()
    sandbox.start()
    code = sandbox.page
    code.keys('Escape', settle=0.8)  # (its onboarding, if a run left it open)
    code.keys('Ctrl+Shift+P', settle=0.8)
    code.send('Input.insertText', text='>Developer: Welcome Onboarding 2026')
    time.sleep(1.2)
    rows = code.js("[...document.querySelectorAll('.quick-input-list .monaco-list-row')].map(e => e.innerText.split('\\n')[0])")
    assert 'Developer: Welcome Onboarding 2026' in rows, f'not in the palette: {rows}'
    for _ in range(rows.index('Developer: Welcome Onboarding 2026')):
        code.keys('ArrowDown', settle=0.1)
    code.keys('Enter')
    wait_for(code, "!!document.querySelector('.onboarding-a-overlay.visible')", "VS Code didn't show its onboarding")
    time.sleep(0.6)  # (both cards' entrance transitions: 300 ms)

    results = {}
    for step in ('signin', 'personalize'):
        for name, page in (('stroma', stroma), ('code', code)):
            results[(step, name)] = page.js(SNAPSHOT)
        w, h = stroma.js('[innerWidth, innerHeight]')
        side_by_side([stroma.capture(0, 0, w, h), code.capture(0, 0, w, h)], ['stroma', 'code'], OUT / f'onboarding_{step}.png')
        if step == 'signin':
            for page in (stroma, code):
                page.click(*centre(page, NEXT), settle=0.8)
    code.keys('Escape')
finally:
    proc.kill()
    proc.wait(10)

for step in ('signin', 'personalize'):
    print(f'=== {step}')
    s, c = results[(step, 'stroma')], results[(step, 'code')]
    for key in s:
        mark = '  ' if s[key] == c[key] else '!='
        print(f'{mark} {key}')
        if s[key] != c[key]:
            print(f'     stroma: {s[key]}')
            print(f'     code:   {c[key]}')
print('captures:', [str(OUT / f'onboarding_{s}.png') for s in ('signin', 'personalize')])
