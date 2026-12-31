"""Overlay scrollbars on a long list, in the background (issue #16 / #17 / #18): Stroma's mod list and the sandbox
VS Code's Explorer, each with more rows than fit.

Per app: when the bar shows (pointer over the list, a wheel scroll), the bar and slider (place, size, corners), the
slider's fill at rest / hovered / dragged, the pointer over it, the fade after the pointer leaves (opacity sampled every
50 ms: when it starts, how long it takes), the shadow under the top edge once scrolled, and a click on the track below
the slider (where the slider lands). Writes captures to out/scrollbars_<app>.png.

    python tools/parity/checks/scrollbars_bg.py
"""
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page, side_by_side  # noqa: E402

ROWS = 120  # (files in the sandbox's folder, and test mods in Stroma's test library, see below)

APPS = {
    'stroma': dict(area='.mod-table .body', bar='.mod-table .body .overlay-scrollbar.vertical', slider='.mod-table .body .overlay-scrollbar.vertical > .slider',
                   shadow='.mod-table .body .scroll-shadow', row='.mod-table .body .monaco-list-row'),
    'code': dict(area='.explorer-folders-view', bar='.explorer-folders-view .monaco-scrollable-element > .scrollbar.vertical',
                 slider='.explorer-folders-view .monaco-scrollable-element > .scrollbar.vertical > .slider',
                 shadow='.explorer-folders-view .monaco-scrollable-element > .shadow.top',
                 row='.explorer-folders-view .monaco-list-row'),
}

SNAPSHOT = r"""(sel => {
  const q = s => [...document.querySelectorAll(s)].find(e => e.getBoundingClientRect().height) || document.querySelector(s);
  const pick = (e, ...props) => { if (!e) return null; const s = getComputedStyle(e); return Object.fromEntries(props.map(p => [p, s.getPropertyValue(p)])); };
  const box = (e, o) => { if (!e) return null; const b = e.getBoundingClientRect(), r = o ? o.getBoundingClientRect() : { left: 0, top: 0 }; return [b.left - r.left, b.top - r.top, b.width, b.height].map(v => Math.round(v * 10) / 10); };
  const area = q(sel.area), bar = q(sel.bar), slider = q(sel.slider), shadow = q(sel.shadow);
  const ab = area.getBoundingClientRect();
  return {
    area: box(area), areaRight: Math.round(ab.right),
    bar: bar && { box: box(bar), rightGap: Math.round(ab.right - bar.getBoundingClientRect().right), cls: bar.className,
                  ...pick(bar, 'opacity', 'transition', 'background-color', 'cursor') },
    slider: slider && { box: box(slider, bar), ...pick(slider, 'background-color', 'border-top-left-radius', 'cursor', 'transition') },
    shadow: shadow && shadow.getBoundingClientRect().width ? { box: box(shadow), cls: shadow.className, ...pick(shadow, 'box-shadow', 'top', 'height') } : null,
  };
})"""


def run(name, page, sel):
    out = {}
    js = lambda: page.js(f'({SNAPSHOT})({json.dumps(sel)})')  # noqa: E731
    page.move(5, 700, 0.6)
    s = js()
    ax, ay, aw, ah = s['area']
    inside = (ax + aw / 2, ay + ah / 2)
    out['area'] = s['area']
    out['bar while away'] = s['bar'] and s['bar']['opacity']
    page.move(*inside, 0.4)
    s = js()
    out['bar with the pointer over the list'] = s['bar']
    out['slider'] = s['slider']
    bx, by, bw, bh = s['bar']['box']
    sx, sy, sw, sh = s['slider']['box']
    sl = (bx + sx + sw / 2, by + sy + sh / 2)
    out['slider pixel at rest'] = page.capture(*sl, 1, 1).getpixel((0, 0))
    out['pointer over the slider'] = page.pointer(*sl)
    page.move(*sl, 0.3)
    out['slider pixel hovered'] = page.capture(*sl, 1, 1).getpixel((0, 0))
    out['slider fill hovered'] = js()['slider']['background-color']
    page.down()
    time.sleep(0.25)
    out['slider pixel pressed'] = page.capture(*sl, 1, 1).getpixel((0, 0))
    page.up()
    shots = [page.capture(ax, ay, aw, min(ah, 400))]

    # the fade: pointer away, opacity every 50 ms
    page.move(5, 700, 0.0)
    t0, samples = time.monotonic(), []
    while time.monotonic() - t0 < 2.2:
        samples.append((round(time.monotonic() - t0, 2), js()['bar']['opacity']))
        time.sleep(0.05)
    first = next((t for t, o in samples if float(o) < 0.99), None)
    gone = next((t for t, o in samples if float(o) < 0.01), None)
    out['fade: starts / gone (s)'] = (first, gone)

    # one wheel notch (deltaY 100 = wheelDelta 120): how far a row moves; the bar shows; the top shadow
    ROW = "(sel => { const r = [...document.querySelectorAll(sel.row)].map(e => [e.textContent.trim(), e.getBoundingClientRect().top]); return r; })"
    rows = lambda: dict(page.js(f'({ROW})({json.dumps(sel)})'))  # noqa: E731
    before = rows()
    page.send('Input.dispatchMouseEvent', type='mouseWheel', x=inside[0], y=inside[1], deltaX=0, deltaY=100)
    time.sleep(0.4)
    after = rows()
    moved = sorted({round(before[t] - after[t], 1) for t in before if t in after})
    s = js()
    out['one wheel notch: rows moved (px), bar opacity'] = (moved, s['bar']['opacity'])
    out['top shadow once scrolled'] = s['shadow']
    shots.append(page.capture(ax, ay, aw, min(ah, 400)))

    # a click on the track below the slider: where the slider lands (its top, and its middle against the click)
    page.move(*inside, 0.3)
    s = js()
    sy, sh = s['slider']['box'][1], s['slider']['box'][3]
    click_y = by + min(bh - 10, sy + sh + 80)
    page.click(bx + bw / 2, click_y, settle=0.5)
    s2 = js()
    ny, nh = s2['slider']['box'][1], s2['slider']['box'][3]
    out['track click: slider top before / after, its middle vs the click'] = (sy, ny, round(by + ny + nh / 2 - click_y, 1))

    # back to the top
    page.send('Input.dispatchMouseEvent', type='mouseWheel', x=inside[0], y=inside[1], deltaX=0, deltaY=-100000)
    page.move(5, 700, 0.3)
    return out, side_by_side(shots, ['hovered slider', 'scrolled'], OUT / f'scrollbars_{name}.png')


# The sandbox: a folder with ROWS files, the Explorer showing it
sandbox = CodeSandbox()
sandbox.start()
root = sandbox.HOME / 'long'
root.mkdir(parents=True, exist_ok=True)
for i in range(ROWS):
    (root / f'file{i:03}.txt').write_text('x\n')
env = {k: v for k, v in os.environ.items() if not k.startswith(('ELECTRON_', 'VSCODE_'))}
subprocess.run([str(sandbox.EXE), '--user-data-dir', str(sandbox.HOME / 'data'), '--extensions-dir',
                str(sandbox.HOME / 'extensions'), '-r', str(root)], env=env, timeout=20)
time.sleep(2.5)
code = sandbox.page
code.keys('Ctrl+Shift+E', settle=0.8)

# Stroma: ROWS empty test mods in the library of the game it shows, which has to be a test's own (they are in its list for
# as long as this runs); afterwards they go, and the lists are as they were.
stroma = Page(DEVTOOLS_PORT)
game = stroma.js("window.__TAURI_INTERNALS__.invoke('games').then(v => v[0])")
HOME = Path(game['library']) / game['id'].split('/', 1)[1]
if not {'testing', 'target'} & set(HOME.parts):
    sys.exit(f'{HOME} is not a test library: nothing done')
test_mods = [HOME / 'Mods' / f'Scroll test {i:03}' for i in range(ROWS)]
lists = {f: f.read_bytes() for f in (HOME / 'Profiles').glob('*/Load order.toml')}


def refresh():
    button = "document.querySelector('.sidebar [aria-label=Refresh]')"
    items = "document.querySelectorAll('.activity .items:not(.global) button')"
    for i in range(stroma.js(f'{items}.length')):  # (not every view has it)
        if stroma.js(f'!!{button}'):
            break
        stroma.js(f'{items}[{i}].click()')
        time.sleep(0.6)
    stroma.js(f'{button}.click()')
    time.sleep(1.2)


def clean_up():
    for m in test_mods:
        shutil.rmtree(m, ignore_errors=True)
    for f, was in lists.items():
        f.write_bytes(was)
    refresh()


for m in test_mods:
    m.mkdir(parents=True, exist_ok=True)
refresh()
rows = stroma.js("document.querySelectorAll('.mod-table .body .monaco-list-row').length")
overflow = stroma.js("(() => { const b = document.querySelector('.mod-table .body .overlay-scrollbar.vertical'); return !!b && !b.hidden; })()")
if not overflow:
    clean_up()
    sys.exit(f"Stroma's mod list doesn't overflow ({rows} rows shown)")

results, images = {}, []
try:
    for name, page in (('stroma', stroma), ('code', code)):
        r, img = run(name, page, APPS[name])
        results[name] = r
        images.append(img)
finally:
    clean_up()

for key in results['stroma']:
    print(f'== {key}')
    for name in ('stroma', 'code'):
        print(f'  {name}: {results[name].get(key)}')
print('captures:', [str(p) for p in images])
