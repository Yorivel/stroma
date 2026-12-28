"""The Nexus Mods tab in Stroma's own window, on test data: what it asks Nexus Mods for, and the download history (#108).

    python tools/live/nexustab.py [Stroma.exe]      # without: the debug build

Asks Nexus Mods with the account signed in on this PC (it only reads; nothing is signed out or changed there) and counts the
requests in Stroma's log. The history is made up: a whole list as Stroma 0.65 kept it for Crimson Desert, half a one for
Cyberpunk 2077, which goes on near its end. Pictures in `testing/runs/nexustab`. Ends with 1 when something is another than
expected.
"""
import json
import re
import shutil
import sys
import time
from pathlib import Path

from live import DATA, ROOT, RUNS, Live, on_hidden_desktop, running
from update import moved_here

WORK = RUNS / 'nexustab'
LIBRARY = '0123456789abcdef0123456789abcdef'
CRIMSON, CYBERPUNK = f'{LIBRARY}/Crimson Desert', f'{LIBRARY}/Cyberpunk 2077'
wrong = []


def check(what: str, good: bool, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, f'({shown})' if shown != '' else '')
    if not good:
        wrong.append(what)


class Tab:
    def __init__(self, stroma: Live):
        self.stroma, self.page, self.read = stroma, stroma.page, 0

    def asked(self, action: str = "reading the game's mods") -> int:
        """The requests since the last look, those for `action`."""
        text = (WORK / 'data' / 'Logs' / 'stroma.log').read_text(encoding='utf-8', errors='replace')
        new, self.read = text[self.read:], len(text)
        self.all = re.findall(r'Nexus Mods is asked: (.+)', new)
        return sum(a.strip() == action for a in self.all)

    def once(self, when: str) -> None:
        """The account's own lists were asked for once each, however many parts wanted them."""
        lists = ('reading your tracked mods', 'reading your endorsements', 'reading your content settings')
        times = [self.all.count(name) for name in lists]
        check(f'{when}: the account\'s lists once each', max(times) <= 1, (times, len(self.all), 'requests'))

    def until(self, what: str, js: str, seconds: float = 20):
        end = time.time() + seconds
        while time.time() < end:
            if value := self.page.js(js):
                return value
            time.sleep(0.1)
        check(what, False, self.head())
        return None

    def head(self) -> str:
        return self.page.js("document.querySelector('.nexus-browser .heading')?.innerText.replace(/\\s+/g,' ') ?? ''")

    def names(self) -> list[str]:
        return self.page.js("[...document.querySelectorAll('.nexus-browser .card .name')].map(e => e.textContent)")

    def cards(self, what='cards') -> list[str]:
        self.until(what, "document.querySelectorAll('.nexus-browser .card').length")
        time.sleep(0.4)
        return self.names()

    def button(self, text: str) -> None:
        at = self.page.js("[...document.querySelectorAll('.nexus-browser button')].findIndex(b => "
                          f"(b.getAttribute('aria-label') ?? b.innerText).trim() === {json.dumps(text)})")
        if at < 0:
            return check(f'there is a button {text}', False)
        self.page.click(*self.page.centre('.nexus-browser button', at), settle=0.4)

    def pick(self, menu: str, entry: str) -> list[str]:
        self.button(menu)
        shown = self.page.js("[...document.querySelectorAll('[role^=menuitem]')].map(e => e.innerText.split('\\n')[0].trim())")
        if entry in shown:
            self.page.click(*self.page.centre('[role^=menuitem]', shown.index(entry)), settle=0.5)
        else:
            check(f'{menu} has {entry}', False, shown)
        return shown

    def search(self, text: str) -> None:
        self.page.js("document.querySelector('.nexus-browser .search input').focus()")
        self.page.js("document.querySelector('.nexus-browser .search input').select()")
        self.page.js(f"document.execCommand('insertText', false, {json.dumps(text)})" if text else
                     "document.execCommand('delete')")
        time.sleep(0.6)

    def picture(self, name: str) -> None:
        self.page.capture().save(WORK / f'{name}.png')


def before(name: str, value: dict) -> None:
    folder = WORK / 'data' / 'Cache' / 'Nexus Mods'
    folder.mkdir(parents=True, exist_ok=True)
    (folder / f'{name}.json').write_text(json.dumps(value), encoding='utf-8')


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    on_hidden_desktop(110)
    if running('Stroma.exe'):
        sys.exit('Stroma runs already: close it first')
    shutil.rmtree(WORK, ignore_errors=True)
    shutil.copytree(DATA / 'update', WORK)
    (WORK / 'data' / 'Logs' / 'stroma.log').unlink(missing_ok=True)
    user = WORK / 'data' / 'User'
    moved_here(user / 'Libraries.toml', WORK / 'lib')
    version = json.loads((ROOT / 'package.json').read_text(encoding='utf-8'))['version']
    state = (user / 'State.toml').read_text(encoding='utf-8')
    state = re.sub('last-version = .*', f'last-version = "{version}"', state)
    (user / 'State.toml').write_text(state.replace(f'active-tab = "profile:{CYBERPUNK}', f'active-tab = "profile:{CRIMSON}'),
                                     encoding='utf-8')
    settings = (user / 'Settings.toml').read_text(encoding='utf-8')
    (user / 'Settings.toml').write_text(settings + '\nlog-level = "debug"\n', encoding='utf-8')
    day = '2026-01-02T03:04:05Z'
    # (999999999: a page Nexus Mods doesn't have)
    made = [{'modId': 999999999, 'name': 'Zz Gone Page', 'downloaded': day}, {'modId': 5, 'name': 'Never Had'}]
    before('crimsondesert', {'scanned': 1790000000, 'cards': made})

    stroma = Live(exe, WORK / 'data')
    try:
        time.sleep(2.5)
        tab = Tab(stroma)
        if not stroma.ask('nexus_account')['account']:
            sys.exit('no one is signed in to Nexus Mods on this PC')
        tab.asked()
        tab.once('at the start')
        tab.page.keys('ctrl+shift+n', settle=0.5)
        first = tab.cards()
        check('opening the tab: one request for the mods', tab.asked() == 1, tab.all)
        check('a page of 80, of all there are', bool(re.search(r'All Mods [\d,.]{4,} mods', tab.head())), tab.head())
        tab.picture('1-all')
        tab.button('Page 2')
        second = tab.cards()
        check('a page further: one more, other mods', tab.asked() == 1 and second[:3] != first[:3], tab.all)
        tab.button('Page 1')
        check('and back: none', tab.cards()[:3] == first[:3] and tab.asked() == 0, tab.all)
        tab.search('inventory')
        check('a search: one', tab.asked() == 1 and bool(tab.cards()), (tab.all, tab.head(), tab.names()[:3]))
        tab.picture('2-search')
        tab.search('x')
        shown = tab.page.js("document.querySelector('.nexus-browser .view-message:not([hidden])')?.innerText ?? ''")
        check('one letter: none, and it says why', tab.asked() == 0 and 'two letters' in shown, shown)
        tab.search('')
        check('cleared: none', tab.cards()[:3] == first[:3] and tab.asked() == 0, tab.all)
        orders = tab.pick('Sort', 'Newest')
        check('another order: one', bool(tab.cards()) and tab.asked() == 1 and 'Last Downloaded' not in orders, orders)

        for source in ('Tracked', 'Endorsed', 'Updates'):
            tab.pick('Show', source)
            time.sleep(1)
            print(f'     {source}:', tab.head(), 'requests', tab.asked())
        tab.picture('3-updates')

        # the list from before is taken over
        tab.pick('Show', 'Download History')
        names = tab.cards()
        time.sleep(0.8)
        check('the history from the list kept before', names == ['Zz Gone Page'], names)
        check('its pages are asked for once', tab.asked() == 1, tab.all)
        badge = tab.page.js("document.querySelector('.nexus-browser .badge')?.innerText")
        check('a page that is gone is marked', badge == 'Removed from Nexus Mods', badge)
        check('nothing to look up', not tab.page.js("!!document.querySelector('.nexus-browser .lookup')"))
        orders = tab.pick('Sort', 'Last Downloaded')
        check('sorted by the last download', 'Last Downloaded' in orders)
        tab.button('More Actions...')
        tab.picture('4-history')
        shown = tab.page.js("[...document.querySelectorAll('[role^=menuitem]')].map(e => e.innerText.trim())")
        check('Read Again is in its menu', any('Read Again' in s for s in shown), shown)
        tab.page.keys('escape')
        kept = list((user / 'Download History').rglob('crimsondesert.toml'))
        check('the old list is gone, the new file there', len(kept) == 1 and not (WORK / 'data/Cache/Nexus Mods/crimsondesert.json').exists())

        # half a list from before: it goes on when told to, stops and goes on again
        total = stroma.ask('nexus_mods', game=CYBERPUNK, query={'sort': 'created', 'offset': 0})['total']
        before('cyberpunk2077', {'scanned': None, 'cards': [], 'partial': {'next': total - 6000, 'total': total, 'cards': made}})
        row = tab.page.js("[...document.querySelectorAll('.tab')].findIndex(t => t.innerText.includes('Cyberpunk'))")
        tab.page.click(*tab.page.centre('.tab', row), settle=1)
        tab.page.keys('ctrl+shift+n', settle=0.5)
        tab.cards()
        tab.pick('Show', 'Download History')
        tab.cards()
        tab.asked()
        check('it says how far it was', 'was stopped after' in (tab.page.js("document.querySelector('.lookup')?.innerText") or ''))
        tab.picture('5-stopped')
        tab.button('Go On')
        tab.until('it runs', "!!document.querySelector('.lookup [role=progressbar]')")
        tab.picture('6-reading')
        tab.button('Stop')
        tab.until('it stops', "[...document.querySelectorAll('.lookup button')].some(b => b.innerText.trim() === 'Go On')")
        some = tab.asked()
        check('stopped before the end', 4 <= some < 72, some)
        tab.button('Go On')
        tab.until('it ends', "!document.querySelector('.lookup')", 45)
        rest = tab.asked()
        # (75 for 6000 mods; each start goes a page back and asks four at a time; the pages on the screen once or twice)
        check('and goes on instead of beginning again', 74 <= some + rest <= 95, (some, rest))
        tab.picture('7-whole')
        view = stroma.ask('nexus_history', game=CYBERPUNK)
        ids = [c['modId'] for c in view['cards']]
        check('whole, each mod once', view['read'] and not view['stopped'] and len(ids) == len(set(ids)), (len(ids), view['stopped']))
    finally:
        print(stroma.close())

    # the day after: a list and a history that are days old
    for file in (user / 'Download History').rglob('*.toml'):
        file.write_text(re.sub(r'^read = \d+', 'read = 1700000000', file.read_text(encoding='utf-8'), flags=re.M), encoding='utf-8')
    (WORK / 'data' / 'Logs' / 'stroma.log').unlink(missing_ok=True)
    stroma = Live(exe, WORK / 'data')
    try:
        tab = Tab(stroma)
        tab.cards('the tab came back')
        time.sleep(4)
        # (the two open tabs show a history each: only the one on the screen asks for its pages)
        check('the day after: only the pages on the screen', tab.asked() <= 1, tab.all)
        tab.once('the day after')
        view = stroma.ask('nexus_history', game=CYBERPUNK)
        check('and no read by itself', view['reading'] is None and view['read'] == 1700000000)
    finally:
        print(stroma.close())
    print('GOOD' if not wrong else f'NOT GOOD: {len(wrong)}')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
