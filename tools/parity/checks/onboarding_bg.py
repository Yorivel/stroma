"""The first start's onboarding, in the background (#36): Stroma without a game, and the sandbox VS Code's
"Welcome Onboarding 2026" (what a new install of VS Code shows while `workbench.welcomePage.experimentalOnboarding`
is on, its default), opened through its Developer command.

The parts both cards share: the card, its close button, the footer and its secondary button (box, type, colours, border,
corners). What is in Stroma's card is its own since #125 (setups and games instead of a sign-in and a theme), so the
button's width differs. Writes a capture to out/onboarding.png.

Stroma: the debug build (`npx tauri build --debug --no-bundle`, or the dev server with `npm run dev:parity`), started
with user data of its own and closed again at the end. That data counts as used before and the card is opened through its
command: a real first start looks for libraries on every drive, and so would work in the user's own. VS Code's onboarding is closed again (Escape).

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

PORT = 9336  # (the DevTools of the Stroma of this check)
REPO = Path(__file__).resolve().parents[3]

SNAPSHOT = r"""(() => {
  const at = s => [...document.querySelectorAll(s)].find(e => e.getBoundingClientRect().width);
  const card = at('.onboarding-a-card').getBoundingClientRect();
  const look = s => { const e = at(s); if (!e) return null; const b = e.getBoundingClientRect(), c = getComputedStyle(e);
    return { box: [b.x - card.x, b.y - card.y, b.width, b.height].map(Math.round), type: `${c.fontSize} ${c.fontWeight} ${c.lineHeight}`,
             colour: c.color, bg: c.backgroundColor, border: `${c.borderTopWidth} ${c.borderTopColor}`, radius: c.borderTopLeftRadius }; };
  return Object.fromEntries(['.onboarding-a-card', '.onboarding-a-close-btn', '.onboarding-a-footer', '.onboarding-a-footer-right',
    '.onboarding-a-footer-right .onboarding-a-btn-secondary'].map(s => [s, look(s)]));
})()"""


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
(folder / 'data' / 'User').mkdir(parents=True)
(folder / 'data' / 'User' / 'State.toml').write_text('last-version = "0.0.0"\n', encoding='utf-8')
env = {k: v for k, v in os.environ.items() if not k.startswith('STROMA_')}
env.update(STROMA_USER_DATA=str(folder / 'data'), WEBVIEW2_USER_DATA_FOLDER=str(folder / 'webview'),
           WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f'--remote-debugging-port={PORT} --disable-features=CalculateNativeWinOcclusion '
                                                 '--disable-renderer-backgrounding --disable-background-timer-throttling')
proc = subprocess.Popen([str(REPO / 'src-tauri/target/debug/stroma.exe')], env=env, stdout=subprocess.DEVNULL,
                        stderr=subprocess.DEVNULL)
try:
    stroma = Page(PORT)
    wait_for(stroma, "!!document.querySelector('.monaco-workbench, main')", "Stroma's window didn't come up")
    time.sleep(2)
    if games := stroma.js("window.__TAURI_INTERNALS__.invoke('games').then(all => all.length)"):
        sys.exit(f"{games} games in this check's own user data: stopped")
    stroma.keys('Ctrl+Shift+P', settle=0.8)
    stroma.send('Input.insertText', text='Help: Get Started')
    time.sleep(0.8)
    stroma.keys('Enter')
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

    wait_for(stroma, "!!document.querySelector('.first-start :is(.box, .cover)')", "Stroma didn't show what it found")
    s, c = stroma.js(SNAPSHOT), code.js(SNAPSHOT)
    w, h = stroma.js('[innerWidth, innerHeight]')
    side_by_side([stroma.capture(0, 0, w, h), code.capture(0, 0, w, h)], ['stroma', 'code'], OUT / 'onboarding.png')
    code.keys('Escape')
finally:
    proc.kill()
    proc.wait(10)

for key in s:
    print('  ' if s[key] == c[key] else '!=', key)
    if s[key] != c[key]:
        print(f'     stroma: {s[key]}')
        print(f'     code:   {c[key]}')
print('capture:', OUT / 'onboarding.png')
