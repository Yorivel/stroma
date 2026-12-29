"""The Settings editor (issue #21), in Stroma and the sandbox VS Code, in the background: the header (search box,
the "User" tab, Stroma's "All Games") placed against the modal's content, then a choice row (VS Code's workbench.startupEditor found by
search, Stroma's startup-editor) - its title, description, dropdown, gear and (once modified) modified bar against
the row - and the open dropdown
(rows, the "default" mark, the description pane). Every number is relative to the part it sits in, so the two
windows needn't be the same size.

    python tools/parity/checks/settings_bg.py
-> tools/parity/out/settings_<name>.png, settings_<name>_dropdown.png
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page  # noqa: E402
from modal_bg import open_modal  # noqa: E402

SEL = {
    'stroma': dict(part='.modal-part .settings-editor', search='.settings-header .search-container',
                   input='.settings-header input', tab='.settings-tabs-widget .pill-tab.checked',
                   row='.setting-item[data-key="startup-editor"]', contents='.setting-item-contents',
                   select='.monaco-select-box', list='.monaco-select-box-dropdown-container',
                   rows='.monaco-select-box-dropdown-container .row', details='.monaco-select-box-dropdown-container .details',
                   gear='.setting-toolbar', count='.settings-count-widget', clear='.codicon-clear-all',
                   filter='.codicon-filter', none='.no-results-message',
                   list_row='.setting-item[data-key="dismissed-notices"]'),
    'code': dict(part='.modal-editor-part .settings-editor', search='.settings-header .suggest-input-container',
                 input='.settings-header .view-lines', tab='.settings-tabs-widget .action-label.checked',
                 row='.setting-item-contents[data-key="workbench.startupEditor"]', contents='.setting-item-contents',
                 select='.monaco-select-box', list='.monaco-select-box-dropdown-container.visible',
                 rows='.monaco-select-box-dropdown-container.visible .monaco-list-row',
                 details='.monaco-select-box-dropdown-container.visible .select-box-details-pane',
                 gear='.setting-toolbar-container', count='.settings-count-widget',
                 clear='.codicon-preferences-clear-input', filter='.codicon-preferences-filter',
                 none='.no-results-message',
                 list_row='.setting-item-contents[data-key="search.exclude"]'),
}
PROPS = ['fontSize', 'fontWeight', 'lineHeight', 'color', 'backgroundColor', 'padding', 'borderRadius', 'opacity']
MEASURE = r"""((S, P, what) => {
  const q = (s, root = document) => root.querySelector(s);
  const rect = (e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; };
  const rel = (e, to) => { if (!e || !to) return null; const a = rect(e), b = rect(to); return [a[0] - b[0], a[1] - b[1], a[2], a[3]].map(v => Math.round(v * 10) / 10); };
  const st = (e) => { if (!e) return null; const s = getComputedStyle(e), o = {}; for (const k of P) o[k] = s[k]; return o; };
  const textX = (el) => { if (!el) return null; const w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT); let n; while ((n = w.nextNode())) if (n.textContent.trim()) { const r = document.createRange(); r.selectNodeContents(n); return Math.round(r.getBoundingClientRect().x - el.getBoundingClientRect().x); } return null; };
  const part = q(S.part);
  if (what === 'header') {
    const tab = q(S.tab);
    return { search: rel(q(S.search), part), searchStyle: st(q(S.search)), tab: rel(tab, part), tabStyle: st(tab), tabText: textX(tab) };
  }
  if (what === 'search') {
    const box = q(S.search), none = q(S.none);
    return { count: [q(S.count).textContent, rel(q(S.count), box), st(q(S.count))], clear: [rel(q(S.clear), box), getComputedStyle(q(S.clear)).color],
      filter: [rel(q(S.filter), box), getComputedStyle(q(S.filter)).color],
      none: none && getComputedStyle(none).display !== 'none' ? [none.innerText, rel(none, part), st(none)] : null };
  }
  if (what === 'row') {
    let row = q(S.row); if (!row) return null; const c = row.matches(S.contents) ? row : q(S.contents, row);
    const out = { contents: rel(c, part), contentsStyle: st(c) };
    for (const k of ['.setting-item-modified-indicator', S.gear, '.setting-item-title', '.setting-item-category', '.setting-item-label', '.setting-item-description', '.setting-item-value'])
      out[k] = [rel(q(k, c), c), st(q(k, c))];
    const sel = q(S.select, c);
    out.select = [rel(sel, c), st(sel), textX(sel)];
    out.modified = [c.classList.contains('is-configured'), getComputedStyle(q('.setting-item-modified-indicator', c)).borderLeft];
    const chev = [...c.querySelectorAll('*')].find(e => (getComputedStyle(e).fontFamily.includes('codicon') && e !== sel) || getComputedStyle(e, '::after').content.includes(''));
    out.chevronRight = sel && chev ? (() => { const box = sel.getBoundingClientRect(); const after = getComputedStyle(chev, '::after').content !== 'none'; const r = chev.getBoundingClientRect(); return after ? 'pseudo right ' + getComputedStyle(chev, '::after').right : [Math.round(box.right - r.right), Math.round(r.top - box.top), Math.round(r.height)]; })() : null;
    return out;
  }
  if (what === 'list') {
    const c = q(S.list_row), w = q('[role=list]', c), rows = [...w.querySelectorAll('[role=listitem]')];
    if (!rows.length) return null;
    const value = q('.setting-list-value', rows[0]), action = [...rows[0].querySelectorAll('.action-label')].at(-1);
    return { rows: rows.map(r => rel(r, w)), value: [rel(value, rows[0]), getComputedStyle(value).lineHeight],
      hover: [getComputedStyle(rows[0]).backgroundColor, rel(action, rows[0]), getComputedStyle(action).padding, getComputedStyle(action).borderRadius] };
  }
  if (what === 'dropdown') {
    const list = q(S.list); if (!list) return null; const sel = q(S.row + ' ' + S.select);
    const rows = [...document.querySelectorAll(S.rows)];
    return { list: rel(list, sel), listStyle: st(list), border: getComputedStyle(list).border, shadow: getComputedStyle(list).boxShadow,
      rows: rows.map(r => [r.innerText.replace(/\n/g, ' | '), rel(r, list), textX(r), getComputedStyle(r).backgroundColor, getComputedStyle(r).color]),
      details: [rel(q(S.details), list), st(q(S.details)), q(S.details)?.innerText, q(S.details) && getComputedStyle(q(S.details)).borderTop] };
  }
})"""


def show_settings(name: str, page) -> None:
    if not page.js(f"!!document.querySelector({json.dumps(SEL[name]['part'])})"):
        open_modal(page, name)


def search(name: str, page, text: str) -> None:
    """Types into the search box (Stroma's settings have other ids: VS Code's id searched for is Stroma's too)."""
    if name == 'stroma':
        text = {'workbench.startupEditor': '@id:startup-editor'}.get(text, text)
    page.click(*page.centre(SEL[name]['search']))
    page.keys('Ctrl+A', settle=0.1)
    if text:
        page.send('Input.insertText', text=text)
    else:
        page.keys('Delete')
    time.sleep(1.5)


def measure(name: str, page, what: str):
    return page.js(MEASURE + f'({json.dumps(SEL[name])}, {json.dumps(PROPS)}, {json.dumps(what)})')


def run(name: str, page) -> None:
    show_settings(name, page)
    search(name, page, '')
    print(f'== {name}')
    for k, v in (measure(name, page, 'header') or {}).items():
        print(f'   header {k}: {v}')
    for k, v in (measure(name, page, 'search') or {}).items():
        print(f'   empty search {k}: {v}')
    search(name, page, 'zzqqxx')
    for k, v in (measure(name, page, 'search') or {}).items():
        print(f'   nothing found {k}: {v}')
    search(name, page, 'workbench.startupEditor')
    page.capture().save(OUT / f'settings_{name}.png')
    for k, v in (measure(name, page, 'row') or {}).items():
        print(f'   row {k}: {v}')
    page.click(*page.centre(f"{SEL[name]['row']} {SEL[name]['select']}"), settle=0.6)
    for k, v in (measure(name, page, 'dropdown') or {}).items():
        print(f'   dropdown {k}: {v}')
    page.capture().save(OUT / f'settings_{name}_dropdown.png')
    page.keys('Escape', settle=0.3)
    # a list row hovered (VS Code's search.exclude has rows by default; Stroma's list gets two for the check)
    if name == 'stroma':
        page.js("window.__TAURI_INTERNALS__.invoke('set_setting', { key: 'dismissed-notices', value: ['desktop', 'temp'] })")
        page.send('Page.reload')
        time.sleep(4)
        show_settings(name, page)
    search(name, page, '@id:dismissed-notices' if name == 'stroma' else '@id:search.exclude')
    page.move(*page.centre(f"{SEL[name]['list_row']} [role=listitem]"), settle=0.5)
    for k, v in (measure(name, page, 'list') or {}).items():
        print(f'   list {k}: {v}')
    if name == 'stroma':
        page.js("window.__TAURI_INTERNALS__.invoke('set_setting', { key: 'dismissed-notices', value: [] })")
        page.send('Page.reload')
        time.sleep(4)
        show_settings(name, page)
    search(name, page, '')


if __name__ == '__main__':
    sb = CodeSandbox()
    sb.start()
    for name, page in (('stroma', Page(DEVTOOLS_PORT)), ('code', sb.page)):
        run(name, page)
