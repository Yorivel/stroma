"""The scrollbar shown when what scrolls changes size (issue #18), in Stroma and the sandbox VS Code, in the background.

VS Code reveals a list's scrollbar for 500 ms whenever its scroll dimensions change (scrollableElement.ts `_onDidScroll`
runs on dimension changes too), not only on a scroll or a hover. Here the command palette opens (its list appears)
and, a moment later, the filter narrows the list; the palette's vertical scrollbar is sampled every 50 ms: when it is
shown ("visible" class, no "invisible"), when it starts fading, and when it is gone. The pointer stays away from it.
Stroma's palette has too few commands to overflow (no bar at all, "none"); there the list is made smaller than its
content instead (a scroll dimension change all the same), measured 2026-11-20: shown 508 ms, then the fade - VS Code
1.147: 509-510 ms, on the palette opening and on the list narrowing.

    python tools/parity/checks/scrollbar_reveal_bg.py
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, CodeSandbox, Page  # noqa: E402

BAR = {
    'stroma': '.quick-input-widget .overlay-scrollbar.vertical',
    'code': '.quick-input-widget .quick-input-list .monaco-scrollable-element > .scrollbar.vertical',
}
STATE = """(() => {{ const b = [...document.querySelectorAll({sel})].filter(e => e.getBoundingClientRect().height).pop();
  if (!b) return 'none';
  const c = b.classList;
  return c.contains('visible') && !c.contains('invisible') ? 'shown' : c.contains('fade') ? 'fading' : 'hidden'; }})()"""


def sample(page, sel, seconds=1.6, step=0.05):
    """The bar's state every `step` s as (ms since the start, state), the changes only."""
    out, last, t0 = [], None, time.perf_counter()
    while time.perf_counter() - t0 < seconds:
        s = page.js(STATE.format(sel=json.dumps(sel)))
        if s != last:
            out.append((round((time.perf_counter() - t0) * 1000), s))
            last = s
        time.sleep(step)
    return out


def shrink(page, px):
    """(Stroma) The palette's list made smaller than its content, as a filter change would in a longer list."""
    page.js(f"document.querySelector('.quick-input-list').style.maxHeight = {json.dumps(f'{px}px' if px else '')}")


def run(name, page):
    page.move(5, 400, 0.3)  # (the pointer away from any list)
    page.keys('Escape', settle=0.3)
    page.keys('Ctrl+Shift+P', settle=0)
    opened = sample(page, BAR[name])
    page.keys('o', settle=0)  # (the list narrows: its content height changes)
    narrowed = sample(page, BAR[name])
    if name == 'stroma':
        shrink(page, 120)
        print(f'   (stroma) list made smaller than its content: {sample(page, BAR[name])}')
        shrink(page, 0)
    page.keys('Escape', settle=0.3)
    print(f'== {name}\n   palette opens: {opened}\n   list narrows:  {narrowed}')


stroma = Page(DEVTOOLS_PORT)
sb = CodeSandbox()
sb.start()
for name, page in (('stroma', stroma), ('code', sb.page)):
    run(name, page)
