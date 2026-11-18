"""The empty editor's watermark and the Welcome tab, in the sandbox VS Code (issue #16 / #17; Stroma's side comes when
it has them): with every editor closed, the watermark (letterpress logo: size, place, opacity; the shortcut entries:
icon, label, keys, sizes, colours, gaps, hover, pointer); then Help: Welcome, its tab (label, icon, preview italics)
and the page's footer (the "show on startup" checkbox). Writes captures to out/watermark_code.png.

    python tools/parity/checks/watermark_bg.py
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import OUT, CodeSandbox, side_by_side  # noqa: E402

WATERMARK = r"""(() => {
  const q = s => [...document.querySelectorAll(s)].find(e => e.getBoundingClientRect().width);
  const pick = (e, ...props) => { if (!e) return null; const s = getComputedStyle(e); return Object.fromEntries(props.map(p => [p, s.getPropertyValue(p)])); };
  const ed = q('.part.editor > .content').getBoundingClientRect();
  const rel = e => { if (!e) return null; const b = e.getBoundingClientRect(); return [Math.round(b.left - ed.left), Math.round(b.top - ed.top), Math.round(b.width), Math.round(b.height)]; };
  const lp = q('.editor-group-watermark .letterpress'), box = q('.editor-group-watermark .watermark-box');
  const entries = [...document.querySelectorAll('.editor-group-watermark .watermark-box .action-item, .editor-group-watermark .watermark-entry')].filter(e => e.getBoundingClientRect().width);
  return {
    editor: [Math.round(ed.width), Math.round(ed.height)],
    wrapper: { box: rel(q('.editor-group-watermark')), ...pick(q('.editor-group-watermark'), 'max-width', 'padding', 'display', 'flex-direction', 'align-items', 'justify-content') },
    letterpress: lp && { box: rel(lp), ...pick(lp, 'opacity', 'background-image', 'background-size', 'background-position', 'aspect-ratio', 'width', 'max-width', 'max-height') },
    box: box && { box: rel(box), ...pick(box, 'margin-top', 'padding', 'display', 'gap', 'font-size', 'color') },
    entries: entries.map(e => {
      const icon = e.querySelector('.watermark-icon, .codicon'), label = e.querySelector('.watermark-label, .label, dt'), keys = e.querySelector('.watermark-keybinding, .monaco-keybinding, dd');
      return { text: e.textContent.trim().replace(/\s+/g, ' '), box: rel(e), cls: e.className,
               ...pick(e, 'padding', 'margin', 'gap', 'height', 'line-height', 'border-top-left-radius', 'color', 'cursor', 'font-size'),
               icon: icon && { box: rel(icon), cls: icon.className.slice(0, 60), ...pick(icon, 'font-size', 'color') },
               label: label && pick(label, 'color', 'font-size', 'letter-spacing'),
               keys: keys && { box: rel(keys), html: keys.innerHTML.slice(0, 160), ...pick(keys, 'color', 'font-size') } };
    }),
  };
})()"""

TAB = r"""(() => {
  const t = [...document.querySelectorAll('.tabs-container .tab')].find(e => /Welcome/.test(e.textContent));
  if (!t) return null; const l = t.querySelector('.label-name, .monaco-icon-label'), ic = t.querySelector('.monaco-icon-label');
  const s = getComputedStyle(t.querySelector('.label-name') || t);
  return { text: t.textContent.trim(), cls: t.className, preview: t.classList.contains('preview') || s.fontStyle === 'italic', fontStyle: s.fontStyle,
           iconBefore: ic ? getComputedStyle(ic, '::before').content + ' ' + getComputedStyle(ic, '::before').backgroundImage.slice(0, 80) : null };
})()"""

FOOTER = r"""(() => {
  const f = [...document.querySelectorAll('.gettingStartedContainer .footer, .gettingStartedContainer .showOnStartup, .gettingStartedContainer .getting-started-checkbox')].filter(e => e.getBoundingClientRect().width);
  const ed = document.querySelector('.part.editor > .content').getBoundingClientRect();
  return f.map(e => { const b = e.getBoundingClientRect(), s = getComputedStyle(e); return { cls: e.className, text: e.textContent.trim().slice(0, 60), box: [Math.round(b.left - ed.left), Math.round(b.top - ed.top), Math.round(b.width), Math.round(b.height)], color: s.color, fontSize: s.fontSize, justify: s.justifyContent, html: e.outerHTML.slice(0, 300) }; });
})()"""

sandbox = CodeSandbox()
sandbox.start()
code = sandbox.page
code.keys('Ctrl+Shift+P', settle=0.6)
code.send('Input.insertText', text='>View: Close All Editors')
time.sleep(0.8)
code.keys('Enter', settle=1.5)
w = code.js(WATERMARK)
for k, v in w.items():
    if k == 'entries':
        print('== entries')
        for e in v:
            print('   ', e)
    else:
        print(f'== {k}: {v}')
ed = code.js("(() => { const b = document.querySelector('.part.editor > .content').getBoundingClientRect(); return [b.left, b.top, b.width, b.height]; })()")
shots = [code.capture(*ed)]
if w['entries']:
    e = w['entries'][0]['box']
    x, y = ed[0] + e[0] + e[2] / 2, ed[1] + e[1] + e[3] / 2
    code.move(x, y, 0.4)
    h = code.js(WATERMARK)['entries'][0]
    print('== first entry hovered:', {k: h[k] for k in ('color', 'cursor')}, 'pointer', code.pointer(x, y))
    shots.append(code.capture(*ed))
    code.move(5, 5, 0.2)

code.keys('Ctrl+Shift+P', settle=0.6)
code.send('Input.insertText', text='>Help: Welcome')
time.sleep(0.8)
code.keys('Enter', settle=2.5)
print('== welcome tab:', code.js(TAB))
for f in code.js(FOOTER):
    print('== footer:', f)
shots.append(code.capture(*ed))
print('captures:', side_by_side(shots, ['watermark', 'entry hovered', 'welcome'], OUT / 'watermark_code.png'))
