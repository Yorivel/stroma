"""What each gesture on each thing does to the rest of the window (#130), in Stroma's own window, on test data.

    python tools/live/gestures.py [Stroma.exe]      # without: the debug build

Starts each time from the same place (the mod list scrolled down with one mod selected, nothing beside it), does one
gesture on one row of a view and notes what changed: tab, side bar, card on the right, panel, window over everything, focus,
selection, scroll place, width of the list, and how long it took. Only looks: no mod is switched, moved or deleted.
The library is `testing/data/w3lib`, its mods' files linked instead of copied. The table goes into `testing/runs/gestures/table.md`,
pictures beside it. It judges nothing: ends with 1 only when a gesture couldn't be done.
"""
import json
import os
import re
import shutil
import sys
import time
import zipfile
from pathlib import Path

from live import DATA, ROOT, RUNS, Live, on_hidden_desktop
from update import moved_here

WORK = RUNS / 'gestures'
GAME = '0123456789abcdef0123456789abcdef/The Witcher 3'
START = 'W3LoadFix - Faster Loading Times'

# Nothing may start a program or open a folder: Windows Explorer would come up on the user's own desktop. Noted instead (`save_action` shows a save's folder).
BLOCK = r"""(() => {
    const real = window.fetch;
    window.__outside = [];
    window.fetch = async (to, how) => {
        const url = String(to?.url ?? to), command = decodeURIComponent(url.split('/').pop());
        if (!url.includes('ipc.localhost') || !/^(reveal_|open_(?!questions)|run_|launch_|play_|restart_|save_action$)/.test(command)) return real(to, how);
        window.__outside.push(command);
        return new Response('null', { headers: { 'Content-Type': 'application/json', 'Tauri-Response': 'ok' } });
    };
})()"""

STATE = r"""
window.__state = () => {
    const at = (s, of = document) => of.querySelector(s), seen = e => !!e && e.getClientRects().length > 0;
    const right = at('[data-part=secondary]'), panel = at('[data-part=panel]'), side = at('[data-part=sidebar]');
    const list = [...document.querySelectorAll('main [role=tree]')].find(e => seen(e) && at('[data-name]', e));
    let scroller = list;
    while (scroller && scroller.scrollHeight <= scroller.clientHeight + 1) scroller = scroller.parentElement;
    const a = document.activeElement, part = a?.closest('.modal-block, [role=menu], [data-part]');
    const place = !part ? 'window' : part.dataset?.part ?? (part.matches('.modal-block') ? 'the window over it' : 'menu');
    const named = r => (r.dataset.name ?? r.getAttribute('aria-label') ?? '').slice(0, 50);
    return {
        tab: at('main .tab[aria-selected=true]')?.dataset.id ?? null,
        tabs: document.querySelectorAll('main .tab[data-id]').length,
        over: seen(at('.modal-block')) ? 'window' : seen(at('.monaco-dialog-modal-block')) ? 'question' : null,
        menu: seen(at('[role=menu]')) ? at('[role^=menuitem]')?.innerText.trim().split('\n')[0] : null,
        side: seen(side) ? at('[data-part=activity] [role=tab][aria-selected=true]')?.dataset.viewId ?? null : null,
        right: seen(right) ? at('.tab[aria-selected=true]', right)?.dataset.id + ': ' + (at('.content', right)?.innerText.trim().split('\n')[0] ?? '').slice(0, 50) : null,
        panel: seen(panel),
        outside: window.__outside.join(', '),
        focus: place,
        row: named(at('.focused[role=treeitem], .focused[role=option]', part ?? document) ?? document.body),
        listed: list ? [...list.querySelectorAll('[aria-selected=true]')].map(named).join(', ') : null,
        picked: seen(side) ? [...side.querySelectorAll('[role=treeitem][aria-selected=true], [role=option][aria-selected=true]')].map(named).join(', ') : null,
        scroll: list ? Math.round(scroller?.scrollTop ?? 0) : null,
        width: list ? Math.round(list.getBoundingClientRect().width) : null,
        rows: seen(side) ? side.querySelectorAll('[role=treeitem], [role=option]').length : 0,
    };
};
window.__watch = () => {
    const from = performance.now(), before = JSON.stringify(__state()), seen = { first: null, last: null };
    let was = before;
    window.__seen = seen;
    window.__stop = false;
    const look = () => {
        const now = JSON.stringify(__state());
        if (now !== was) { was = now; seen.last = performance.now() - from; seen.first ??= seen.last; }
        if (!window.__stop) requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
};
"""

# view, what the row is, which of the view's rows (JavaScript, `rows`: those in sight)
SIDE = "[...document.querySelectorAll('[data-part=sidebar] [role=treeitem], [data-part=sidebar] [role=option]')]"
LIST = "[...document.querySelectorAll('main [role=treeitem][data-name]')].filter(e => { const r = e.getBoundingClientRect(), l = e.closest('main').getBoundingClientRect(); return r.top > l.top + 120 && r.bottom < l.bottom - 40; })"
THINGS = [
    ('list', 'mod', f"{LIST}.find(e => e.ariaSelected !== 'true' && !e.ariaExpanded)"),
    ('list', 'separator', f'{LIST}.find(e => e.ariaExpanded)'),
    ('downloads', 'download', f'{SIDE}[1]'),
    ('conflicts', 'first row (a mod or pair)', f'{SIDE}[0]'),
    ('conflicts', 'file', f'{SIDE}.find(e => !e.ariaExpanded)'),
    ('explorer', 'folder', f'{SIDE}.find(e => e.ariaExpanded)'),
    ('explorer', 'file', f'{SIDE}.find(e => !e.ariaExpanded)'),
    ('saves', 'first row', f'{SIDE}[0]'),
    ('saves', 'inner row', f'{SIDE}.find(e => !e.ariaExpanded)'),
    ('tools', 'tool', f'{SIDE}[0]'),
    ('collections', 'collection', f'{SIDE}.find(e => e.ariaLabel)'),
    ('mods', 'first row', f'{SIDE}[0]'),
]
GESTURES = ['click', 'double click', 'Enter', 'middle click', 'right click', 'Down']


def linked(source: Path, to: Path) -> None:
    """The library again: a mod's files as links (they are only read), the rest as copies."""
    for at, _, files in os.walk(source):
        there = to / Path(at).relative_to(source)
        there.mkdir(parents=True, exist_ok=True)
        for name in files:
            place = 'Mods' in Path(at).relative_to(source).parts
            (os.link if place and not name.endswith('.toml') else shutil.copy2)(os.path.join(at, name), there / name)


class Window:
    def __init__(self, page):
        self.page = page
        page.js(STATE)
        # (the mod list's tab has the game's name, with the profile's after it while two of them are open: then the one shown)
        self.list = page.js("(tabs => (tabs.find(t => t.classList.contains('active')) ?? tabs[0]).dataset.id)([...document.querySelectorAll('main .tab[data-id]')].filter(t => t.innerText.trim().startsWith('The Witcher 3')))")

    def state(self) -> dict:
        return self.page.js('__state()')

    def at(self, row: str):
        return self.page.js(f"""(e => {{ if (!e) return null; const r = e.getBoundingClientRect();
            return [r.left + Math.min(r.width / 2, 120), r.top + r.height / 2, (e.dataset.name ?? e.ariaLabel ?? '').slice(0, 40)]; }})({row})""")

    def click_on(self, selector: str, settle: float = 0.3) -> bool:
        if at := self.page.js(f"(e => {{ if (!e?.getClientRects().length) return null; const r = e.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; }})(document.querySelector({json.dumps(selector)}))"):
            self.page.click(*at, settle=settle)
        return bool(at)

    def base(self, view: str) -> None:
        """The same start for every gesture."""
        self.page.js('window.__outside.length = 0')
        for _ in range(3):
            s = self.state()
            if not (s['over'] or s['menu']):
                break
            self.page.keys('Escape', settle=0.2)
        if self.state()['right']:
            self.click_on('[data-part=secondary] button[aria-label^="Hide "]')
        if self.state()['panel']:
            self.click_on('[data-part=panel] button[aria-label^="Hide "]')
        self.click_on(f'main .tab[data-id="{self.list}"]', 0.15)
        for tab in self.page.js("[...document.querySelectorAll('main .tab[data-id]')].map(t => t.dataset.id)"):
            if tab != self.list:
                self.page.js(f"document.querySelector('main .tab[data-id={json.dumps(tab)}] .tab-actions button')?.click()")
                time.sleep(0.1)
        want = 'mods' if view == 'list' else view
        if self.state()['side'] != want:
            self.click_on(f'[data-part=activity] [data-view-id="{want}"]', 0.4)
        self.page.js("""(() => { const l = document.querySelector('main [role=tree]'); let s = l;
            while (s && s.scrollHeight <= s.clientHeight + 1) s = s.parentElement; if (s) s.scrollTop = 900; })()""")
        time.sleep(0.05)
        if at := self.at(f'{LIST}.filter(e => !e.ariaExpanded)[4]'):
            self.page.click(*at[:2], settle=0.1)
        self.page.move(5, 5)

    def middle(self, x: float, y: float) -> None:
        for kind in ('mousePressed', 'mouseReleased'):
            self.page.send('Input.dispatchMouseEvent', type=kind, x=x, y=y, button='middle', buttons=4 if kind == 'mousePressed' else 0, clickCount=1)

    def twice(self, x: float, y: float) -> None:
        for count in (1, 2):
            for kind in ('mousePressed', 'mouseReleased'):
                self.page.send('Input.dispatchMouseEvent', type=kind, x=x, y=y, button='left', buttons=1 if kind == 'mousePressed' else 0, clickCount=count)
            time.sleep(0.06)

    def do(self, gesture: str, x: float, y: float) -> tuple[dict, dict, dict]:
        """Before, after, and when things changed (ms)."""
        self.page.move(x, y, 0.1)
        if gesture in ('Enter', 'Down'):
            self.page.click(x, y, settle=0.4)
        before = self.state()
        self.page.js('__watch()')
        if gesture == 'click':
            self.page.click(x, y, settle=0)
        elif gesture == 'right click':
            self.page.click(x, y, right=True, settle=0)
        elif gesture == 'double click':
            self.twice(x, y)
        elif gesture == 'middle click':
            self.middle(x, y)
        else:
            self.page.keys(gesture, settle=0)
        # (until nothing has changed for 0.4 s: a slow answer still counts, a quick one isn't waited for)
        self.page.js('''new Promise(done => { const from = performance.now(), look = () => {
            const now = performance.now() - from; now > 2500 || now - (__seen.last ?? 0) > 400 ? done(__stop = true) : setTimeout(look, 30); }; look(); })''')
        return before, self.state(), self.page.js('__seen')


def told(before: dict, after: dict) -> str:
    """The differences, in words."""
    words = {'tab': 'open tab', 'over': 'over everything', 'side': 'side bar', 'right': 'card', 'focus': 'focus', 'row': 'focused row', 'listed': 'selected in the list',
             'picked': 'selected in the view', 'scroll': 'list scrolled', 'width': 'list width', 'panel': 'panel', 'menu': 'menu, first entry', 'outside': 'would open outside', 'rows': 'rows in the view', 'tabs': 'tabs'}
    return '; '.join(f'{words[k]}: {before[k] or "-"} → {after[k] or "-"}' for k in words if before[k] != after[k]) or 'nothing'


def prepared(work: Path) -> Path:
    """The test library and user data in `work`, some downloads with them; where the user data is."""
    shutil.rmtree(work, ignore_errors=True)
    shutil.copytree(DATA / 'w3data', work / 'data', ignore=shutil.ignore_patterns('Logs', 'VFS'))
    linked(DATA / 'w3lib', work / 'lib')
    downloads = work / 'lib' / 'The Witcher 3' / 'Downloads'
    for name in ('Better Torches-1234-1-0', 'Friendly HUD-365-9-1', 'Nicer Roach-77-2-0', 'Über Lights-88-1-1'):
        with zipfile.ZipFile(downloads / f'{name}.zip', 'w') as out:
            out.writestr('modExample/content/readme.txt', name)
    moved_here(work / 'data' / 'User' / 'Libraries.toml', work / 'lib')
    state = work / 'data' / 'User' / 'State.toml'
    version = json.loads((ROOT / 'package.json').read_text(encoding='utf-8'))['version']
    state.write_text(re.sub('last-version = .*', f'last-version = "{version}"', state.read_text(encoding='utf-8')), encoding='utf-8')
    return work / 'data'


def opened(stroma: Live) -> 'Window':
    """Its window with what would start other programs held back."""
    page = stroma.page
    page.send('Emulation.setDeviceMetricsOverride', width=1600, height=900, deviceScaleFactor=1, mobile=False)
    page.send('Page.enable')
    page.send('Page.addScriptToEvaluateOnNewDocument', source=BLOCK)
    page.js('location.reload()')
    time.sleep(4)
    if page.js("window.__TAURI_INTERNALS__.invoke('open_logs_folder').then(() => window.__outside.join())") != 'open_logs_folder':
        sys.exit('what opens other programs is not held back: nothing was clicked')
    w = Window(page)
    w.click_on('.notification-list-item .codicon-close')  # (that the library is in a folder of its own)
    return w


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    on_hidden_desktop(560)
    data = prepared(WORK)
    began = time.time()
    stroma, lines, failed = Live(exe, data), [], []
    try:
        w = opened(stroma)
        page = w.page
        w.base('list')
        print(json.dumps(w.state(), ensure_ascii=False), w.list)
        page.capture().save(WORK / 'start.png')
        for view, thing, row in THINGS:
            for gesture in GESTURES:
                try:
                    w.base(view)
                    end = time.time() + 6  # (collections come from the web)
                    while not (at := w.at(row)) and time.time() < end:
                        time.sleep(0.1)
                    if not at:
                        failed.append(f'{view} {thing}: none here')
                        print('WRONG', failed[-1])
                        page.capture().save(WORK / f'none-{view}.png')
                        break
                    before, after, when = w.do(gesture, *at[:2])
                    took = '' if when['first'] is None else f"{when['first']:.0f}-{when['last']:.0f} ms"
                    said = told(before, after)
                    print(f'{view} | {thing} "{at[2]}" | {gesture} | {said} | {took}', flush=True)
                    lines.append(f'| {view} | {thing} | {gesture} | {said} | {took} |')
                    page.capture().save(WORK / re.sub('[^a-z0-9]+', '-', f'{view}-{thing}-{gesture}'.lower()).__add__('.png'))
                except Exception as error:  # noqa: BLE001 (the others go on)
                    failed.append(f'{view} {thing} {gesture}: {error!r}')
                    print('WRONG', failed[-1])
    finally:
        print(stroma.close())
    head = '| View | Thing | Gesture | What changed | First and last change |\n| --- | --- | --- | --- | --- |\n'
    (WORK / 'table.md').write_text(head + '\n'.join(lines) + '\n', encoding='utf-8')
    print(f'{len(lines)} gestures, {len(failed)} failed, {time.time() - began:.0f} s')
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
