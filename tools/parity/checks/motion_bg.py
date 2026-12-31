"""Motion, in the background (issue #18): every animation and transition that runs when a part moves, in Stroma and the
sandbox VS Code, as the browser reports them (no frame guessing).

A recorder in each page logs every CSS transition and animation as it starts (`transitionrun`, `animationstart`) and
what `getAnimations()` holds right after (for Web Animations): the element, the property or keyframes, duration,
delay and easing. Then each trigger runs in both apps: a menu opening and closing, the command palette, toasts, a
side bar section folding, a tooltip, the find box, a tab and an activity item hovered, a status bar item hovered, the
sash hovered.

    python tools/parity/checks/motion_bg.py
    python tools/parity/checks/motion_bg.py --reduced

--reduced: the same with reduced motion on in both, as Windows' "Animation effects" off would set it: the pages' media
emulates `prefers-reduced-motion: reduce`, which VS Code's `workbench.reduceMotion` "auto" (its default) follows by
putting `.monaco-reduce-motion` on the workbench, and which Stroma's components read.
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, CodeSandbox, Page  # noqa: E402

RECORDER = r"""(() => {
  if (window.__motion) { window.__motion.length = 0; return 'reset'; }
  const log = window.__motion = [];
  const name = e => (e.tagName || '').toLowerCase() + (e.className && typeof e.className === 'string' ? '.' + e.className.trim().split(/\s+/).filter(c => !c.startsWith('s-') && !c.startsWith('svelte-')).slice(0, 3).join('.') : '');
  const timing = (e, prop) => { const a = e.getAnimations().find(a => (a.transitionProperty || a.animationName || '') === prop) || e.getAnimations()[0]; if (!a) return null; const t = a.effect.getTiming(); return [Math.round(t.duration), Math.round(t.delay), t.easing]; };
  // (script animations: Svelte's transitions bake their easing into the keyframes; the halfway frame shows the curve)
  const animate = Element.prototype.animate;
  Element.prototype.animate = function (frames, options) {
    const a = animate.call(this, frames, options), t = a.effect.getTiming();
    const list = Array.isArray(frames) ? frames : [];
    const mid = list[Math.floor(list.length / 2)] || {};
    const props = Object.keys(mid).filter(k => !['offset', 'easing', 'composite'].includes(k));
    log.push(['script animation', name(this), props.join(','), [Math.round(t.duration), Math.round(t.delay), t.easing],
              'halfway: ' + props.map(p => p + ' ' + String(mid[p]).slice(0, 40)).join('; ')]);
    return a;
  };
  document.addEventListener('transitionrun', ev => log.push(['transition', name(ev.target), ev.propertyName, timing(ev.target, ev.propertyName)]), true);
  document.addEventListener('animationstart', ev => log.push(['animation', name(ev.target), ev.animationName, timing(ev.target, ev.animationName)]), true);
  return 'installed';
})()"""

TAKE = r"""(() => { const out = (window.__motion || []).splice(0);
  const extra = document.getAnimations().filter(a => !(a instanceof CSSTransition) && !(a instanceof CSSAnimation)).map(a => { const t = a.effect.getTiming(), e = a.effect.target; return ['web animation', e ? (e.tagName.toLowerCase() + '.' + String(e.className).split(' ').slice(0, 2).join('.')) : '?', a.id || 'keyframes', [Math.round(t.duration), Math.round(t.delay), t.easing]]; });
  const seen = new Set(); return out.concat(extra).filter(r => { const k = JSON.stringify(r); if (seen.has(k)) return false; seen.add(k); return true; }); })()"""

SEL = {
    'stroma': dict(menu='nav.menubar .menu', section='aside.sidebar .pane-header', activity='nav.activity .items button',
                   tab='.tabs-container .tab', status='.status[data-part] .item', sash='.sash',
                   title_button='header.titlebar .icon-button[data-toggle$="Primary Side Bar"]'),
    'code': dict(menu='.menubar-menu-button', section='.part.sidebar .pane-header', activity='.part.activitybar .action-item',
                 tab='.tabs-container .tab', status='.part.statusbar .statusbar-item',
                 sash='.monaco-sash.vertical:not(.disabled)',
                 # (the side bar toggle, as Stroma's; "No Folder Opened": a section with one below it to move - folding
                 # "Open Editors" animates nothing, 2026-11-20)
                 title_button='.part.titlebar .action-item [aria-label^="Toggle Primary Side Bar"]',
                 section_text='No Folder Opened'),
}
TOASTS = {'stroma': 'Developer: Show Test Notifications', 'code': '>Parity: Show Test Notifications'}


def at(page, sel, fx=0.5, fy=0.5, text=''):
    return page.js(f"(() => {{ const e = [...document.querySelectorAll({json.dumps(sel)})].find(e => e.getBoundingClientRect().width > 2 && e.textContent.includes({json.dumps(text)})); if (!e) return null; const b = e.getBoundingClientRect(); return [b.left + b.width * {fx}, b.top + b.height * {fy}]; }})()")


def palette_run(page, name, text):
    page.keys('Ctrl+Shift+P', settle=0.5)
    page.send('Input.insertText', text=text)
    time.sleep(0.5)
    if name == 'code':
        for _ in range(8):
            if page.js(f"(document.querySelector('.quick-input-list .monaco-list-row.focused')?.textContent || '').includes({json.dumps(text.lstrip('>'))})"):
                break
            page.keys('Down', settle=0.15)
    page.keys('Enter', settle=0.05)


def run(name, page, sel):
    out = {}
    page.js(RECORDER)
    page.keys('Escape')
    page.move(5, 5, 0.3)
    page.js(TAKE)

    def step(label, action, wait=0.6):
        page.js(TAKE)
        action()
        time.sleep(wait)
        out[label] = page.js(TAKE)

    p = at(page, sel['menu'])
    step('menu opens', lambda: page.click(*p, settle=0))
    step('menu closes', lambda: page.keys('Escape', settle=0))
    page.keys('Escape', settle=0.3)  # (VS Code's menu bar keeps the focus after its menu closes: the next key reopens it)
    page.move(5, 5, 0.3)
    step('palette opens', lambda: page.keys('Ctrl+Shift+P', settle=0))
    step('palette closes', lambda: page.keys('Escape', settle=0))
    step('toasts appear', lambda: palette_run(page, name, TOASTS[name]), 1.2)
    step('toasts close', lambda: [page.keys('Escape', settle=0.1) for _ in range(3)], 1.0)
    # (with a folder open, as another check may have left it, "Outline" has a section below it)
    p = at(page, sel['section'], 0.3, text=sel.get('section_text', '')) or at(page, sel['section'], 0.3, text='Outline')
    step('section folds', lambda: page.click(*p, settle=0), 0.5)
    step('section opens', lambda: page.click(*p, settle=0), 0.5)
    page.move(5, 5, 0.3)
    p = at(page, sel['activity'])
    step('activity item hovered (and its tooltip)', lambda: page.move(*p, 0), 1.0)
    page.move(5, 5, 0.5)
    p = at(page, sel['title_button'])
    step('title bar button hovered', lambda: page.move(*p, 0), 0.4)
    page.move(5, 5, 0.3)
    p = at(page, sel['tab'])
    if p:
        step('tab hovered', lambda: page.move(*p, 0), 0.4)
        page.move(5, 5, 0.3)
    p = at(page, sel['status'])
    step('status bar item hovered', lambda: page.move(*p, 0), 0.4)
    page.move(5, 5, 0.3)
    p = at(page, sel['sash'])
    if p:
        step('sash hovered', lambda: page.move(*p, 0), 0.8)
        page.move(5, 5, 0.3)
    page.js(TAKE)
    return out


stroma = Page(DEVTOOLS_PORT)
sandbox = CodeSandbox()
sandbox.start()
REDUCED = '--reduced' in sys.argv
for page in (stroma, sandbox.page):
    page.send('Emulation.setEmulatedMedia', features=[{'name': 'prefers-reduced-motion', 'value': 'reduce' if REDUCED else ''}])
time.sleep(0.5)
print('reduced motion:', REDUCED, '- VS Code has .monaco-reduce-motion:', sandbox.page.js("document.querySelector('.monaco-workbench').classList.contains('monaco-reduce-motion')"))
results = {}
for name, page in (('stroma', stroma), ('code', sandbox.page)):
    results[name] = run(name, page, SEL[name])
for key in results['stroma']:
    print(f'== {key}')
    for name in ('stroma', 'code'):
        rows = results[name].get(key)
        print(f'  {name}:' + ('' if rows else ' (nothing)'))
        for r in rows or []:
            print('     ', r)
