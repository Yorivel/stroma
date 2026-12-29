"""Right-clicks everywhere, in the background (issue #17): which parts open a context menu, and with which entries, in
Stroma and in the sandbox VS Code. Each spot is right-clicked through DevTools (no real input), the menu read, then
closed with Escape.

    python tools/parity/checks/contextmenus_bg.py
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, CodeSandbox, Page  # noqa: E402

# The same spot in both apps: (name, Stroma selector, VS Code selector, where in the element: fraction x, y)
SPOTS = [
    ('title bar (empty)', 'header.titlebar', '.part.titlebar', (0.62, 0.5)),
    ('activity bar item', 'nav.activity .items button', '.part.activitybar .action-item', (0.5, 0.5)),
    ('activity bar (empty)', 'nav.activity', '.part.activitybar', (0.5, 0.6)),
    ('side bar title', 'aside.sidebar > .title', '.part.sidebar > .composite.title', (0.3, 0.5)),
    ('section header', 'aside.sidebar .pane-header', '.part.sidebar .pane-header', (0.5, 0.5)),
    ('list row', '.mod-table .body .monaco-list-row', '.explorer-folders-view .monaco-list-row', (0.5, 0.5)),
    ('editor tab', '.tabs-container .tab', '.tabs-container .tab', (0.4, 0.5)),
    ('tab strip (empty)', '.tabs-and-actions, .editor-tabs, .tabs-container', '.title.tabs .tabs-container', (0.95, 0.5)),
    ('breadcrumbs', '.breadcrumbs .item', '.breadcrumbs-control .monaco-breadcrumb-item', (0.5, 0.5)),
    ('status bar item', '.status[data-part] .item', '.part.statusbar .statusbar-item', (0.5, 0.5)),
    ('status bar (empty)', '.status[data-part]', '.part.statusbar', (0.5, 0.5)),
]

MENU = r"""(() => { const m = [...document.querySelectorAll('.monaco-menu-container, .context-view .monaco-menu, [role=menu]')].find(e => e.getBoundingClientRect().height > 4);
  if (!m) return null;
  return [...m.querySelectorAll(':scope .action-item, :scope [role=menuitem]:not(.action-item *), :scope [role=menuitemcheckbox]:not(.action-item *), :scope .separator:not(.action-item *)')]
    .map(i => i.matches('.separator, .action-label.separator') || i.querySelector('.action-label.separator') ? '---' : (i.querySelector('.action-label, .label')?.textContent || i.textContent).trim())
    .filter((t, k, a) => t && !(t === '---' && a[k - 1] === '---')); })()"""


def spot(page, sel, fx, fy):
    return page.js(f"(() => {{ const e = [...document.querySelectorAll({json.dumps(sel)})].find(e => e.getBoundingClientRect().width > 2); if (!e) return null; const b = e.getBoundingClientRect(); return [b.left + b.width * {fx}, b.top + b.height * {fy}]; }})()")


def right_click(page, x, y):
    for kind in ('mousePressed', 'mouseReleased'):
        page.send('Input.dispatchMouseEvent', type=kind, x=x, y=y, button='right', buttons=2 if kind == 'mousePressed' else 0, clickCount=1)
    time.sleep(0.6)


stroma = Page(DEVTOOLS_PORT)
sandbox = CodeSandbox()
sandbox.start()
code = sandbox.page
code.keys('Ctrl+Shift+E', settle=0.6)  # (the Explorer, for its rows)
code.keys('Ctrl+N', settle=0.8)  # (an editor, for its tab)
stroma.keys('Ctrl+Shift+P', settle=0.5)  # (the mod list, for its rows and tab)
stroma.send('Input.insertText', text='Open Mod List')
time.sleep(0.5)
stroma.keys('Enter', settle=0.8)

for name, s_sel, c_sel, (fx, fy) in SPOTS:
    row = []
    for page, sel in ((stroma, s_sel), (code, c_sel)):
        at = spot(page, sel, fx, fy)
        if not at:
            row.append('(not there)')
            continue
        page.move(*at, 0.1)
        right_click(page, *at)
        menu = page.js(MENU)
        row.append(menu if menu else '(no menu)')
        page.keys('Escape', settle=0.3)
        page.move(5, 5, 0.1)
    print(f'== {name}\n   Stroma : {row[0]}\n   VS Code: {row[1]}')
