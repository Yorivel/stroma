"""Accounts, submenus and input boxes, in the background: Stroma's page and the sandbox VS Code (issue #32).

- The Accounts item above Manage: its box next to the gear's, its icon, and its menu (entries, where it opens).
- Submenus: the arrow (size, place), how long hovering takes to open one, where it opens against its item, Right /
  Left from the keyboard. VS Code's: the menu bar's View > Appearance. Stroma's: its Menu component mounted on the page
  with a submenu entry (Stroma's own only shows when signed in).
- The input box of the personal-key sign-in (masked, with a prompt, staying open on focus out): the line under the
  field, its text and styles, the field's type; a click outside. VS Code's: the sandbox extension's
  "Parity: Show Test Input Box" (the same options).

    python tools/parity/checks/accounts_bg.py
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, OUT, CodeSandbox, Page, side_by_side  # noqa: E402

BOX = "(e => { if (!e) return null; const b = e.getBoundingClientRect(); return [b.left, b.top, b.width, b.height].map(v => Math.round(v)); })"

GLOBAL = {
    'stroma': "[...document.querySelectorAll('nav.activity .items.global button')]",
    'code': "[...document.querySelectorAll('ul.actions-container[aria-label=Manage] > li.action-item')]",
}
MENU = {
    'stroma': '.monaco-menu-container',
    'code': '.context-view .monaco-menu-container, .monaco-menu-container',
}
ITEMS = "(c => [...c.querySelectorAll('.action-menu-item, .action-item .action-label')].map(e => e.textContent.trim()).filter(Boolean))"


def menus(page, name):
    """The menus showing: their boxes and entries, outermost first."""
    return page.js(f"""[...document.querySelectorAll('{MENU[name]}')].filter(c => c.getBoundingClientRect().width)
        .map(c => ({{ box: {BOX}(c), items: {ITEMS}(c) }}))""")


def accounts(page, name):
    out = {}
    items = GLOBAL[name]
    out['bottom group'] = page.js(f"{items}.map(e => ({{ box: {BOX}(e), label: e.getAttribute('aria-label'), "
                                  "icon: [...e.querySelectorAll('.codicon, img')].map(i => i.className).join(' ') }))")
    x, y, w, h = out['bottom group'][0]['box']
    page.click(x + w / 2, y + h / 2, settle=0.6)
    out['menu'] = menus(page, name)
    page.keys('Escape', settle=0.3)
    return out


def submenu(page, name):
    """Hovers the submenu's item and records when and where its menu opens; then the keyboard."""
    out = {}
    if name == 'code':
        # (View > Appearance: a submenu short enough to open below its item, as Stroma's test one)
        page.click(*page.centre('.menubar-menu-button[aria-label="View"]'), settle=0.6)
        item = "[...document.querySelectorAll('.monaco-menu .action-menu-item')].find(e => e.textContent.trim().startsWith('Appearance'))"
    else:
        # (Stroma's Menu component on the page, as Vite serves it, with one submenu entry)
        page.js("""(async () => {
            const deps = performance.getEntriesByType('resource').map(e => e.name);
            const svelte = await import(deps.find(n => n.includes('/deps/svelte.js')));
            const Menu = (await import('/src/lib/components/Menu.svelte')).default;
            const host = document.createElement('div'); document.body.append(host);
            window.__parityMenu = svelte.mount(Menu, { target: host, props: { x: 300, y: 200, onclose: () => {},
              entries: [{ label: 'Open File...', run() {} }, { label: 'Appearance', run() {},
                submenu: [{ label: 'Reopen Closed Editor', run() {} }, 'separator', { label: 'More...', run() {} }] },
                'separator', { label: 'Save', run() {} }] } });
        })()""")
        time.sleep(1)
        item = "[...document.querySelectorAll('.monaco-menu .action-menu-item')].find(e => e.textContent.trim().startsWith('Appearance'))"
    box = page.js(f'{BOX}({item})')
    out['item'] = box
    out['arrow'] = page.js(f"""(e => {{ const a = e.querySelector('.submenu-indicator'); if (!a) return null;
        const s = getComputedStyle(a), b = a.getBoundingClientRect(), r = e.getBoundingClientRect();
        const g = getComputedStyle(a, '::before');
        return {{ size: s.fontSize, opacity: s.opacity, padding: s.paddingRight, class: a.className,
                  rightGap: Math.round(r.right - b.right), arrowWidth: Math.round(b.width),
                  glyphMargins: g.marginLeft + ' ' + g.marginRight }}; }})({item})""")
    page.move(box[0] + 40, box[1] + box[3] / 2, 0.02)
    page.move(box[0] + 42, box[1] + box[3] / 2, 0.0)
    start = time.monotonic()
    opened = None
    while time.monotonic() - start < 2:
        if len(menus(page, name)) > 1:
            opened = round((time.monotonic() - start) * 1000)
            break
        time.sleep(0.02)
    out['hover opens after ms (approx.)'] = opened
    shown = menus(page, name)
    if len(shown) > 1:
        sub = shown[-1]['box']
        out['submenu box'] = sub
        out['submenu left - item right'] = sub[0] - (box[0] + box[2])
        out['submenu top - item top'] = sub[1] - box[1]
        out['submenu items'] = shown[-1]['items']
    page.keys('Left', settle=0.4)
    out['after Left: menus'] = len(menus(page, name))
    out['after Left: focused'] = page.js('document.activeElement?.textContent.trim().slice(0, 30)')
    page.keys('Right', settle=0.4)
    out['after Right: menus'] = len(menus(page, name))
    out['after Right: focused'] = page.js('document.activeElement?.textContent.trim().slice(0, 30)')
    image = page.capture(box[0] - 20, box[1] - 60, 640, 200)
    page.keys('Escape', settle=0.2)
    page.keys('Escape', settle=0.2)
    if name == 'stroma':
        page.js("(async () => { const deps = performance.getEntriesByType('resource').map(e => e.name);"
                " (await import(deps.find(n => n.includes('/deps/svelte.js')))).unmount(window.__parityMenu); })()")
    return out, image


INPUT = """(() => {
  const w = document.querySelector('.quick-input-widget'); if (!w || !w.getBoundingClientRect().width) return null;
  const m = w.querySelector('.quick-input-message'), i = w.querySelector('.quick-input-box input'),
        s = m && getComputedStyle(m), b = e => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.width, r.height].map(Math.round); };
  return { message: m && m.textContent.trim(), messageBox: m && b(m), padding: s && s.padding, marginTop: s && s.marginTop,
           color: s && s.color, background: s && s.backgroundColor, border: s && s.borderTopWidth + ' ' + s.borderTopStyle,
           input: { type: i.type, placeholder: i.placeholder, box: b(i) }, widget: b(w) };
})()"""


def input_box(page, name):
    out = {}
    if name == 'code':
        page.keys('Ctrl+Shift+P', settle=0.6)
        page.send('Input.insertText', text='>Parity: Show Test Input Box')
        time.sleep(0.6)
        page.keys('Enter', settle=0.8)
    else:
        page.js("""(async () => {
            const deps = performance.getEntriesByType('resource').map(e => e.name);
            const svelte = await import(deps.find(n => n.includes('/deps/svelte.js')));
            const Quick = (await import('/src/lib/components/QuickInput.svelte')).default;
            const host = document.createElement('div'); document.body.append(host);
            window.__parityQuick = svelte.mount(Quick, { target: host, props: { request: {
              placeholder: 'Paste your Personal API Key', prompt: 'Nexus Mods Personal API Key', password: true,
              ignoreFocusOut: true, onsubmit() {} } } });
        })()""")
        time.sleep(1)
    out['open'] = page.js(INPUT)
    page.send('Input.insertText', text='abc')
    time.sleep(0.3)
    out['typed: field value shows as'] = page.js("document.querySelector('.quick-input-box input').type")
    image = page.capture(*[v - d for v, d in zip(out['open']['widget'][:2], (10, 6))], out['open']['widget'][2] + 20, 120) if out['open'] else None
    page.click(40, 500, settle=0.5)
    out['after a click outside'] = 'open' if page.js(INPUT) else 'closed'
    page.keys('Escape', settle=0.4)
    out['after Escape'] = 'open' if page.js(INPUT) else 'closed'
    if name == 'stroma':
        page.js("(async () => { const deps = performance.getEntriesByType('resource').map(e => e.name);"
                " (await import(deps.find(n => n.includes('/deps/svelte.js')))).unmount(window.__parityQuick); })()")
    return out, image


sandbox = CodeSandbox()
sandbox.start()
results, images = {}, []
for name, page in (('stroma', Page(DEVTOOLS_PORT)), ('code', sandbox.page)):
    r = {'accounts': accounts(page, name)}
    r['submenu'], img = submenu(page, name)
    images.append(img)
    r['input box'], img = input_box(page, name)
    if img:
        images.append(img)
    results[name] = r

for part in results['stroma']:
    print(f'=== {part}')
    for key in results['stroma'][part]:
        print(f'== {key}')
        for name in ('stroma', 'code'):
            print(f'  {name}: {json.dumps(results[name][part].get(key))}')
print('captures:', side_by_side(images, ['Stroma submenu', 'Stroma input box', 'VS Code submenu', 'VS Code input box'][:len(images)],
                                OUT / 'accounts_bg.png'))
