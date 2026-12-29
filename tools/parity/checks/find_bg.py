"""The mod list's find box against VS Code's editor find widget, in the background (issue #16 / #17 / #18).

Per app: the widget's place in its part, size, border, corners, background, shadow, the opening motion; the input,
its toggles, the count, the buttons and the close button (boxes, colours, pointers), empty, with matches and with
none; keys (Enter, Shift+Enter, F3, Escape: the count and where the focus goes). The sandbox opens a text file with
the mod names in it; Stroma shows its dev library's "Parity" profile for the run.

    python tools/parity/checks/find_bg.py
"""
import json
import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page, side_by_side  # noqa: E402

NAMES = ['Outfit Manager', 'Quiet Notifications', 'Mouse & Window Fixes', 'Weapon Walk']
APPS = {
    'stroma': dict(part='.mod-table .body', widget='.find-widget', find='.find-part', box='.monaco-findInput', input='.find-widget input',
                   toggle='.monaco-findInput .monaco-custom-toggle', count='.matchesCount', prev='[aria-label="Previous Match"]',
                   next='[aria-label="Next Match"]', close='.find-widget .button.close', sash='.find-widget .sash'),
    'code': dict(part='.editor-group-container.active .editor-container', widget='.editor-group-container.active .find-widget',
                 find='.editor-group-container.active .find-part', box='.editor-group-container.active .find-part .monaco-findInput',
                 input='.editor-group-container.active .find-part textarea, .editor-group-container.active .find-part input',
                 toggle='.editor-group-container.active .find-part .monaco-findInput .monaco-custom-toggle',
                 count='.editor-group-container.active .find-widget .matchesCount',
                 prev='.editor-group-container.active .find-widget .button.previous',
                 next='.editor-group-container.active .find-widget .button.next',
                 close='.editor-group-container.active .find-widget .codicon-widget-close',
                 sash='.editor-group-container.active .find-widget .monaco-sash'),
}

SNAPSHOT = r"""(sel => {
  const q = s => document.querySelector(s), pick = (e, ...props) => { if (!e) return null; const s = getComputedStyle(e); return Object.fromEntries(props.map(p => [p, s.getPropertyValue(p)])); };
  const w = q(sel.widget), part = q(sel.part); if (!w) return null;
  const wb = w.getBoundingClientRect(), pb = part.getBoundingClientRect();
  const rel = e => { if (!e) return null; const b = e.getBoundingClientRect(); return [b.left - wb.left, b.top - wb.top, b.width, b.height].map(v => Math.round(v * 10) / 10); };
  return {
    place: { right: Math.round(pb.right - wb.right), top: Math.round(wb.top - pb.top), w: Math.round(wb.width), h: Math.round(wb.height), visible: getComputedStyle(w).visibility },
    widget: pick(w, 'border-top-width', 'border-top-color', 'border-top-left-radius', 'background-color', 'box-shadow', 'padding-left', 'padding-right', 'transition', 'transform', 'font-size'),
    find: { at: rel(q(sel.find)), ...pick(q(sel.find), 'margin-top', 'margin-left', 'margin-right') },
    box: { at: rel(q(sel.box)), ...pick(q(sel.box), 'background-color', 'border-top-color', 'border-top-width', 'border-top-left-radius', 'outline-color', 'outline-width') },
    input: { at: rel(q(sel.input)), ...pick(q(sel.input), 'font-size', 'line-height', 'color', 'padding-left', 'cursor') },
    placeholder: getComputedStyle(q(sel.input), '::placeholder').color,
    toggles: [...document.querySelectorAll(sel.toggle)].map(t => ({ label: t.getAttribute('aria-label') || t.title, at: rel(t), ...pick(t, 'border-top-left-radius', 'background-color', 'color', 'cursor') })),
    count: { text: q(sel.count)?.textContent, at: rel(q(sel.count)), ...pick(q(sel.count), 'color', 'min-width', 'font-size', 'padding-left', 'line-height') },
    prev: { at: rel(q(sel.prev)), ...pick(q(sel.prev), 'color', 'opacity', 'cursor', 'border-top-left-radius'), disabled: q(sel.prev)?.matches('.disabled, :disabled') },
    next: { at: rel(q(sel.next)), disabled: q(sel.next)?.matches('.disabled, :disabled') },
    close: { at: rel(q(sel.close)), ...pick(q(sel.close), 'color', 'cursor', 'border-top-left-radius') },
    sash: { at: rel(q(sel.sash)), ...pick(q(sel.sash), 'background-color', 'cursor') },
    focus: (document.activeElement?.tagName || '').toLowerCase() + '.' + (document.activeElement?.className?.toString?.() || '').slice(0, 30),
    animations: w.getAnimations({ subtree: true }).map(a => [a.transitionProperty || a.animationName, a.effect.getTiming().duration, a.effect.getTiming().easing]),
  };
})"""


def run(name, page, sel):
    out = {}
    js = lambda: page.js(f'({SNAPSHOT})({json.dumps(sel)})')  # noqa: E731
    page.keys('Escape', settle=0.3)
    page.keys('Ctrl+F', settle=0.03)
    out['right after Ctrl+F'] = (lambda s: s and (s['place'], s['animations'], s['widget']['transform']))(js())
    time.sleep(0.6)
    s = js()
    out.update({k: s[k] for k in ('place', 'widget', 'find', 'box', 'input', 'placeholder', 'toggles', 'count', 'prev',
                                  'next', 'close', 'sash', 'focus')})
    wb = page.box(sel['widget'])
    shot = lambda: page.capture(wb[0] - 6, wb[1], wb[2] + 12, wb[3] + 8)  # noqa: E731
    images = [shot()]
    for label, at in (('pointer: input', s['input']['at']), ('pointer: toggle', s['toggles'][0]['at'] if s['toggles'] else None),
                      ('pointer: next', s['next']['at']), ('pointer: close', s['close']['at']), ('pointer: sash', s['sash']['at'])):
        if at:
            out[label] = page.pointer(wb[0] + at[0] + at[2] / 2, wb[1] + at[1] + at[3] / 2)
    t = s['toggles'][0]['at']
    page.move(wb[0] + t[0] + t[2] / 2, wb[1] + t[1] + t[3] / 2, 0.4)
    out['toggle hovered: fill'] = page.capture(wb[0] + t[0] + 2, wb[1] + t[1] + 2, 1, 1).getpixel((0, 0))
    page.move(5, 700, 0.3)

    page.send('Input.insertText', text='an')
    time.sleep(0.5)
    s = js()
    out['typed "an"'] = {k: s[k] for k in ('count', 'prev', 'next', 'focus')}
    images.append(shot())
    seq = []
    for key in ('Enter', 'Enter', 'Shift+Enter', 'F3', 'Shift+F3'):
        page.keys(key, settle=0.3)
        c = js()
        seq.append(f"{key} -> {c['count']['text']}; focus {c['focus']}")
    out['keys'] = seq
    page.keys('Ctrl+A', settle=0.1)
    page.send('Input.insertText', text='zzz')
    time.sleep(0.5)
    s = js()
    out['typed "zzz"'] = {k: s[k] for k in ('count', 'prev', 'box')}
    images.append(shot())
    page.keys('Ctrl+A', settle=0.1)
    page.keys('Backspace', settle=0.3)
    page.keys('Escape', settle=0.5)
    s = js()
    out['after Escape'] = s and {'place': s['place'], 'focus': s['focus']}
    out['focus after Escape'] = page.js("(document.activeElement?.className?.toString?.() || document.activeElement?.tagName).slice(0, 40)")
    return out, side_by_side(images, ['open', '"an"', '"zzz"'], OUT / f'find_{name}.png')


sandbox = CodeSandbox()
sandbox.start()
code = sandbox.page
f = sandbox.HOME / 'files' / 'mods.txt'
f.write_text('\n'.join(NAMES) + '\n')
env = {k: v for k, v in os.environ.items() if not k.startswith(('ELECTRON_', 'VSCODE_'))}
subprocess.run([str(sandbox.EXE), '--user-data-dir', str(sandbox.HOME / 'data'), '--extensions-dir',
                str(sandbox.HOME / 'extensions'), '-r', str(f)], env=env, timeout=20)
time.sleep(1.5)
code.click(*code.centre('.editor-group-container.active .view-lines'), settle=0.3)

stroma = Page(DEVTOOLS_PORT)
PICK = "(n => { const b = [...document.querySelectorAll('.pick')].find(b => b.textContent.trim() === n); b && b.click(); return !!b; })"
was = stroma.js("document.querySelector('.breadcrumbs .item:nth-child(2) .label')?.textContent.trim()") or 'Default'
stroma.js("document.querySelector('[aria-label=Refresh]').click()")
time.sleep(1)
assert stroma.js(f'{PICK}("Parity")'), 'no Parity profile in the dev library'
time.sleep(1)
r = stroma.box('.mod-table .body .monaco-list-row', 1)
stroma.click(r[0] + 150, r[1] + 11, settle=0.3)

results, images = {}, []
try:
    for name, page in (('stroma', stroma), ('code', code)):
        r, img = run(name, page, APPS[name])
        results[name] = r
        images.append(img)
finally:
    stroma.js(f'{PICK}({json.dumps(was)})')

for key in results['stroma']:
    print(f'== {key}')
    for name in ('stroma', 'code'):
        v = results[name].get(key)
        if isinstance(v, list):
            print(f'  {name}:')
            for line in v:
                print('     ', line)
        else:
            print(f'  {name}: {v}')
print('captures:', [str(p) for p in images])
