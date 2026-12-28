"""Stroma's questions (#109) in its own window, on test data: the cards, their keys, the core's, several at once.

    python tools/live/questions.py [Stroma.exe]      # without: the debug build

Asks through the interface (deleting a mod) and through the core (About, Remove from Stroma), measures the cards and keeps
pictures in `testing/runs/questions`. The Recycle Bin refuses nothing on demand: its question is handed to the page in the
core's place. Ends with 1 when something is another than expected.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import time
import zipfile
from pathlib import Path

import win32con
import win32gui

from live import DATA, ROOT, RUNS, Live, on_hidden_desktop, running, user32, windows
from update import moved_here

WORK = RUNS / 'questions'
GAME = '0123456789abcdef0123456789abcdef/Crimson Desert'
CARD = '[role=alertdialog]'
REFUSED = "couldn't move {} to the Recycle Bin: the file is too large"
LONG = 'A Mod with a Very Long Name That Somebody Wrote without a Single Thought for Anyone_' + 'x' * 120
wrong = []


def check(what: str, good: bool, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({shown})')
    if not good:
        wrong.append(what)


class Window:
    def __init__(self, stroma: Live):
        self.stroma, self.page = stroma, stroma.page
        self.handle, self.made = windows(stroma.process.pid)[0], 0

    def until(self, js: str, seconds: float = 8):
        end = time.time() + seconds
        while time.time() < end:
            if value := self.page.js(js):
                return value
            time.sleep(0.05)
        return None

    def card(self, but: str = '') -> str:
        """The question that shows (another than `but`)."""
        return self.until(f"(t => t && t !== {json.dumps(but)} ? t : '')"
                          f"(document.querySelector('{CARD} .dialog-message')?.innerText)") or ''

    def gone(self) -> bool:
        return bool(self.until(f"!document.querySelector('{CARD}')"))

    def tell(self, command: str, **args) -> None:
        """Runs a command that waits for the user, without waiting for it: its answer is in `answers`."""
        self.page.js(f"(window.answers ??= {{}}, window.__TAURI_INTERNALS__.invoke({json.dumps(command)}, {json.dumps(args)})"
                     f".then(v => window.answers[{json.dumps(command)}] = JSON.stringify(v ?? null),"
                     f" e => window.answers[{json.dumps(command)}] = 'failed: ' + JSON.stringify(e)), 0)")

    def answer(self, command: str) -> str | None:
        said = self.until(f"window.answers?.[{json.dumps(command)}]")
        self.page.js(f"delete window.answers?.[{json.dumps(command)}]")
        return said

    def for_good(self, name: str, checkbox: bool = True) -> None:
        """The core's question for what the Recycle Bin refused (question.rs `ask_for_good`), as if it had asked it."""
        self.made += 1
        asked = {'id': 10 ** 6 + self.made, 'kind': 'warning', 'buttons': ['&Delete Permanently'], 'default': None, 'cancel': True,
                 'message': 'Failed to delete using the Recycle Bin. Do you want to permanently delete instead?',
                 'detail': f"{REFUSED.format(name)}\n\nThis action is irreversible!",
                 'checkbox': 'Do not ask me again' if checkbox else None}
        self.page.js("""(asked => {
            if (!window.made) { window.made = []; window.replies = []; const real = window.fetch;
                window.fetch = async (url, sent) => {
                    const said = (v) => new Response(JSON.stringify(v), { headers: { 'Tauri-Response': 'ok', 'content-type': 'application/json' } });
                    const command = new URL(url).pathname.slice(1), args = command === 'answer_question' ? JSON.parse(sent.body) : {};
                    if (args.id > 1e6) { window.made = window.made.filter(q => q.id !== args.id); window.replies.push(args); return said(null); }
                    return command === 'open_questions' ? said([...await (await real(url, sent)).json(), ...window.made]) : real(url, sent); }; }
            window.made.push(asked);
            void window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'question', payload: null }); })(%s)""" % json.dumps(asked))

    def install(self, exe: Path, archive: Path) -> str | None:
        """Hands the archive to the running Stroma as Explorer's menu does: the title of the dialog that asks about it."""
        started = [exe, '--install', str(archive)]
        subprocess.Popen(started, env=stroma_env(), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).wait(15)
        return self.until("document.querySelector('.monaco-dialog-box[role=dialog] .dialog-message')?.innerText", 10)

    def enter(self) -> None:
        """Enter with its character, without which a button isn't pressed."""
        for kind in ('keyDown', 'keyUp'):
            more = {'text': '\r'} if kind == 'keyDown' else {}
            self.page.send('Input.dispatchKeyEvent', type=kind, key='Enter', code='Enter', windowsVirtualKeyCode=13, **more)
        time.sleep(0.15)

    def reply(self) -> list | None:
        said = self.until("window.replies?.[0] && [window.replies[0].chosen, window.replies[0].checked]")
        self.page.js("window.replies?.shift(), 0")
        return said

    def focused(self) -> str:
        return self.page.js("(a => a?.getAttribute('aria-label') || a?.innerText?.trim() || a?.tagName)(document.activeElement)")

    def buttons(self) -> list[str]:
        return self.page.js("[...document.querySelectorAll('.dialog-buttons button')].map(b => b.innerText + (b.classList.contains('primary') ? '*' : ''))")

    def picture(self, name: str) -> None:
        time.sleep(0.4)  # (its fade)
        self.page.capture().save(WORK / f'{name}.png')

    def measured(self, what: str, card: str = '.monaco-dialog-box') -> None:
        """The card's margins and lines (whole pixels but for a rounding)."""
        time.sleep(0.4)
        m = self.page.js("""(() => {
            const card = document.querySelector('%s'), r = e => e?.getBoundingClientRect(), c = r(card);
            const q = s => r(card.querySelector(s)), row = q('.dialog-buttons-row');
            const text = document.createRange(); text.selectNodeContents(card.querySelector('.dialog-message'));
            const buttons = [...card.querySelectorAll('.dialog-buttons button')].map(r);
            const icon = r(card.querySelector('.dialog-icon').firstElementChild), box = q('.dialog-checkbox-row .monaco-checkbox'), t = q('.dialog-message');
            const detail = q('.dialog-message-detail'), last = buttons.at(-1), mid = b => (b.top + b.bottom) / 2;
            return { left: icon.left - c.left, top: icon.top - c.top, right: c.right - last.right,
                titleLeft: t.left, detailLeft: detail?.left ?? t.left, heights: buttons.map(b => b.height), tops: buttons.map(b => b.top),
                above: last.top - row.top, below: c.bottom - last.bottom, boxLeft: box ? box.left - c.left : null,
                boxMid: box ? mid(box) - mid(last) : 0, inWindow: c.left >= 0 && c.right <= innerWidth && c.top >= 0 && c.bottom <= innerHeight,
                width: c.width, aside: Math.abs((c.left + c.right) / 2 - innerWidth / 2), overflow: card.scrollWidth > card.clientWidth + 1 };
        })()""" % card)
        near = lambda a, b: abs(a - b) < 1.1  # noqa: E731
        good = (near(m['left'], m['right']) and near(m['left'], m['top']) and near(m['titleLeft'], m['detailLeft'])
                and all(near(h, 31) for h in m['heights']) and len({round(t) for t in m['tops']}) == 1 and m['inWindow']
                and m['aside'] < 1.1 and not m['overflow'] and abs(m['boxMid']) < 1.1
                and (m['boxLeft'] is None or near(m['boxLeft'], m['left'])))
        check(f'measured: {what}', good, m)


def two_parts() -> Path:
    """An archive with two variants, which the install dialog asks about."""
    archive = WORK / 'Two Kinds.zip'
    with zipfile.ZipFile(archive, 'w') as made:
        for part in ('Dark', 'Light'):
            made.writestr(f'{part}/ui/hud.xml', f'<hud kind="{part}"/>')
    return archive


def with_steps() -> Path:
    """An archive with an installer that asks (FOMOD): eleven choices, so its list is long."""
    archive = WORK / 'Steps.zip'
    choices = ''.join(f'<plugin name="Choice {n}"><description>What choice {n} does.</description><files/>'
                      '<typeDescriptor><type name="Optional"/></typeDescriptor></plugin>' for n in range(1, 12))
    with zipfile.ZipFile(archive, 'w') as made:
        made.writestr('ui/hud.xml', '<hud/>')
        made.writestr('fomod/info.xml', '<fomod><Name>Steps</Name><Author>Ann</Author><Version>1.0</Version></fomod>')
        made.writestr('fomod/ModuleConfig.xml', '<config><moduleName>Steps</moduleName><requiredInstallFiles><folder source="ui" destination="ui"/>'
                      '</requiredInstallFiles><installSteps order="Explicit"><installStep name="Looks"><optionalFileGroups order="Explicit">'
                      f'<group name="Which" type="SelectAny"><plugins order="Explicit">{choices}</plugins></group>'
                      '</optionalFileGroups></installStep></installSteps></config>')
    return archive


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    on_hidden_desktop(110)
    if running('Stroma.exe'):
        sys.exit('Stroma runs already: close it first')
    shutil.rmtree(WORK, ignore_errors=True)
    shutil.copytree(DATA / 'update', WORK)
    user = WORK / 'data' / 'User'
    moved_here(user / 'Libraries.toml', WORK / 'lib')
    version = json.loads((ROOT / 'package.json').read_text(encoding='utf-8'))['version']
    state = re.sub('last-version = .*', f'last-version = "{version}"', (user / 'State.toml').read_text(encoding='utf-8'))
    (user / 'State.toml').write_text(re.sub('active-tab = .*', f'active-tab = "profile:{GAME}|Default"', state), encoding='utf-8')

    stroma = Live(exe, WORK / 'data')
    try:
        time.sleep(2)
        w = Window(stroma)
        page = w.page

        # the interface's own: deleting a mod
        rows = '.mod-table [role=treeitem]:not([aria-hidden])'
        page.click(*page.centre(f'{rows} .name', 0))
        name = page.js(f"document.querySelector('{rows}').dataset.name")
        page.keys('delete')
        check('Delete asks', name in w.card(), w.card())
        check('its button is the blue one and has the keyboard', w.buttons() == ['Move to Recycle Bin*', 'Cancel']
              and w.focused() == 'Move to Recycle Bin', (w.buttons(), w.focused()))
        w.measured('two buttons')
        w.picture('1-delete-mod')
        went = []
        for _ in range(4):
            page.keys('tab')
            went.append(w.focused())
        check('Tab stays inside', went == ['Cancel', 'Close Dialog', 'Move to Recycle Bin', 'Cancel'], went)
        page.keys('left')
        page.keys('left')
        check('the arrows go round the buttons', w.focused() == 'Cancel', w.focused())
        page.click(5, 300)
        check('a press beside it changes nothing', w.focused() == 'Cancel' and bool(w.card()), w.focused())
        page.keys('ctrl+shift+p')
        check("the window's shortcuts wait", not page.js("!!document.querySelector('.quick-input-widget input')?.checkVisibility()"))
        page.keys('escape')
        check('Escape: no, and the keyboard is back in the list', w.gone() and page.js("!!document.activeElement.closest('.mod-table')"),
              page.js('document.activeElement.outerHTML.slice(0, 200)'))
        check('the mod is still there', page.js(f"document.querySelector('{rows}').dataset.name") == name)
        page.keys('delete')
        w.card()
        page.keys('alt+m')
        went = w.until(f"document.querySelector('{rows}').dataset.name !== {json.dumps(name)} ? 'gone' :"
                       f" document.querySelector('{CARD} .dialog-message')?.innerText.startsWith('Failed to delete') && 'refused'")
        check('Alt with its letter: yes', bool(went))
        if went == 'refused':  # (the Recycle Bin may be off on this drive: then the core's own question for that comes)
            check('for good, asked by the core: Enter is Cancel', w.focused() == 'Cancel', w.focused())
            w.enter()
            check('and nothing is deleted', w.gone() and page.js(f"document.querySelector('{rows}').dataset.name") == name)
            page.click(*page.centre(f'{rows} .name', 0))
        page.keys('ctrl+a')
        page.keys('delete')
        w.card()
        w.measured('a list of names')
        page.keys('ctrl+a')
        chosen = page.js('getSelection().toString()')
        check('Ctrl+A takes the text of the question', chosen.startswith('Are you sure') and 'Priority' not in chosen, chosen)
        w.picture('2-delete-many')
        page.keys('escape')
        w.gone()

        # the core's
        w.tell('about', date='2026-12-28')
        check('About', w.card() == 'Stroma' and w.buttons() == ['Copy*', 'OK'], w.buttons())
        w.picture('3-about')
        page.keys('escape')
        check('About is answered', w.gone() and w.answer('about') == 'null')
        w.tell('remove_game', game=GAME)
        check('a question of the core with three buttons', len(w.buttons() if w.card() else []) in (2, 3), w.buttons())
        w.measured('Remove from Stroma')
        w.picture('4-remove-game')
        page.keys('escape')
        check('Cancel reaches the core', w.answer('remove_game') == 'false' and w.gone())

        # what can't be undone
        w.for_good('Mods\\Better Rain')
        w.card()
        check('for good: Cancel is the blue one', w.buttons() == ['Delete Permanently', 'Cancel*'] and w.focused() == 'Cancel', w.buttons())
        w.measured('a checkbox')
        w.picture('5-for-good')
        w.enter()
        check('Enter alone deletes nothing', w.reply() == [None, False] and w.gone())
        w.for_good('Mods\\' + LONG)
        w.card()
        w.measured('a very long name')
        w.picture('6-long-name')
        page.click(*page.centre('.dialog-checkbox-message'))
        page.keys('escape')
        check('the tick and the no reach who asked', w.reply() == [None, True])
        w.gone()

        # two at once, and one that was open while the page is loaded again
        w.tell('about', date=None)
        first = w.card()
        w.tell('remove_game', game=GAME)
        time.sleep(0.5)
        check('two at once: one shows', page.js(f"document.querySelectorAll('{CARD}').length") == 1 and w.card() == first)
        page.keys('escape')
        check('then the other', w.card(but=first).startswith('Remove '), w.card())
        page.js('(setTimeout(() => location.reload()), 0)')
        time.sleep(2.5)
        w.until("document.querySelector('main.editor') && 1", 20)
        check('it is still asked after the page was loaded again', w.card().startswith('Remove '), w.card())
        # (Tauri sends a call again that the loading cut off: the core then asks twice, one after the other)
        for _ in range(2):
            page.keys('escape', settle=0.5)
        check('and its answer still reaches the core', w.gone() and stroma.ask('open_questions') == [])

        # closing
        w.tell('about', date=None)
        w.card()
        win32gui.ShowWindow(w.handle, win32con.SW_MINIMIZE)
        time.sleep(0.5)
        user32.PostMessageW(w.handle, 0x10, 0, 0)
        time.sleep(1)
        check('asked to close with a question open: it stays, out of the taskbar', stroma.process.poll() is None
              and not win32gui.IsIconic(w.handle) and w.card() == 'Stroma')
        page.keys('escape')
        w.gone()

        # over the install dialog
        shown = w.install(exe, two_parts())
        check('the install dialog', bool(shown), shown)
        if shown:
            w.measured('the install dialog')
            check("the mod's picture has its place", page.box('.dialog-icon .picture')[2:] == [128, 72], page.box('.dialog-icon .picture'))
            w.picture('7-install')
            before = w.focused()
            w.tell('about', date=None)
            check('a question over it', w.card() == 'Stroma' and w.focused() == 'Copy')
            w.picture('8-over-install')
            page.keys('escape')
            w.gone()
            check('the keyboard is back in it, the title bar still dim', w.focused() == before
                  and page.js("'modal' in document.documentElement.dataset"), (w.focused(), before))
            page.keys('escape')
            w.until("!document.querySelector('.monaco-dialog-box')")
        check("the installer's steps", bool(w.install(exe, with_steps())))
        w.measured("the installer's steps")
        w.picture('7-steps')
        check("its long list has Stroma's own scrollbar", page.js("(e => e.scrollHeight > e.clientHeight && e.offsetWidth === e.clientWidth)"
              "(document.querySelector('.step .choices'))"))
        page.keys('escape')
        time.sleep(0.5)
        check('without a choice made it closes unasked', not page.js("!!document.querySelector('.monaco-dialog-box')"))

        # the themes, and a narrow window
        for theme in ('light-modern', 'dark-hc', 'light-hc'):
            page.js(f"document.documentElement.dataset.theme = {json.dumps(theme)}")
            w.for_good('Mods\\Better Rain')
            w.card()
            w.picture(f'9-{theme}')
            page.keys('escape')
            w.gone()
        page.send('Emulation.setDeviceMetricsOverride', width=480, height=420, deviceScaleFactor=1, mobile=False)
        for name in ('for good', 'remove'):
            w.for_good('Mods\\' + LONG * 4) if name == 'for good' else w.tell('remove_game', game=GAME)
            w.card()
            w.picture(f'10-narrow {name}')
            fits = page.js("""(() => { const c = document.querySelector('.monaco-dialog-box'), b = [...c.querySelectorAll('button')];
                const r = c.getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight
                && b.every(x => { const s = x.getBoundingClientRect(); return s.right <= r.right && s.bottom <= r.bottom && s.left >= r.left; }); })()""")
            check(f'a narrow window: {name} fits with all its buttons', fits)
            page.keys('escape')
            w.gone()
        page.send('Emulation.clearDeviceMetricsOverride')

        # a page that doesn't take the question: Windows' dialog asks
        page.js("""(() => { const real = window.fetch; window.back = () => window.fetch = real;
            window.fetch = (url, sent) => String(url).endsWith('/open_questions') ? new Promise(() => {}) : real(url, sent); })()""")
        w.tell('about', date=None)
        dialog = 0
        for _ in range(80):
            if dialog := next((h for h in windows(stroma.process.pid, untitled=True) if win32gui.GetClassName(h) == '#32770'), 0):
                break
            time.sleep(0.1)
        check("no answer from the page: Windows' dialog asks", bool(dialog))
        if dialog:
            user32.PostMessageW(dialog, 0x400 + 102, 1, 0)  # (TDM_CLICK_BUTTON, OK)
            check('and its answer counts', w.answer('about') == 'null')
        page.js('window.back()')
    finally:
        print(stroma.close())
    print('GOOD' if not wrong else f'NOT GOOD: {len(wrong)}')
    return 1 if wrong else 0


def stroma_env() -> dict[str, str]:
    """What a second start of the test's Stroma needs to find the first."""
    return os.environ | {'STROMA_USER_DATA': str(WORK / 'data'), 'WEBVIEW2_USER_DATA_FOLDER': str(RUNS / 'webview')}


if __name__ == '__main__':
    sys.exit(main())
