"""Script mods that go together (#169), on a desktop nobody sees, with a made-up Witcher 3 and two mods for one script.

    python tools/live/scripts_together.py [Stroma.exe] [folder]      # without: the debug build, `testing/runs/scripts-together`

The notification once per game with the way to the walkthrough and to the conflicts, the walkthrough by mouse and keyboard, the
Help menu, a narrow window, and no second notification after a start anew. Pictures in the folder. Ends with 1 when something
is another way.
"""
import shutil
import sys
import time
from pathlib import Path

from live import ROOT, RUNS, Live, made_library, made_steam, on_hidden_desktop

OWN = 'class A\n{\n\tfunction One()\n\t{\n\t\tx = 1;\n\n\n\t\ty = 2;\n\t}\n}\n'
LONG = 'A Mod With a Very Long Name That Goes on and on Until Nobody Can Read It Any More in One Line'
NOTICE = "[...document.querySelectorAll('.notification-list-item')].find(e => e.innerText.includes('change the same script'))"
CARD = "document.querySelector('.onboarding-a-card')"
TITLE = f"{CARD}?.querySelector('h1')?.innerText ?? null"
FOCUS = 'document.activeElement?.innerText?.trim()'
wrong = []


def check(what: str, good, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({shown})', flush=True)
    if not good:
        wrong.append(what)


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    to = RUNS / (sys.argv[2] if len(sys.argv) > 2 else 'scripts-together')
    on_hidden_desktop(150)
    shutil.rmtree(to, ignore_errors=True)
    game = made_steam(to / 'steam', 'The Witcher 3', 292030, 'bin/x64_dx12/witcher3.exe')
    script = Path('content/content0/scripts/game/player.ws')
    (game / script).parent.mkdir(parents=True)
    (game / script).write_text(OWN)
    setup = made_library(to, 'The Witcher 3', 292030, game, '3' * 32)
    # (both change one line, and the lower one another as well)
    for name, text in (('Better Horse', OWN.replace('y = 2', 'y = 20')), (LONG, OWN.replace('y = 2', 'y = 200').replace('x = 1', 'x = 10'))):
        own = setup / 'Mods' / name / 'Mods' / f'mod{len(name)}' / 'content/scripts/game/player.ws'
        own.parent.mkdir(parents=True)
        own.write_text(text)
    (setup / 'Profiles/Default/Load order.toml').write_text(
        ''.join(f'[[entry]]\nmod = "{name}"\nenabled = true\n\n' for name in ('Better Horse', LONG)), encoding='utf-8')

    def start() -> Live:
        stroma = Live(exe, to / 'user', STROMA_STEAM=str(to / 'steam'))
        page = stroma.page
        page.send('Emulation.setDeviceMetricsOverride', width=1600, height=900, deviceScaleFactor=1, mobile=False)
        page.js("window.__errors = []; addEventListener('error', e => __errors.push(String(e.error?.stack ?? e.message)))")
        return stroma

    def until(expression: str, seconds: float = 8):
        end = time.time() + seconds
        while not (found := stroma.page.js(expression)) and time.time() < end:
            time.sleep(0.05)
        return found

    def look(name: str) -> None:
        time.sleep(0.5)
        stroma.page.capture().save(to / f'{name}.png')
        if errors := stroma.page.js('__errors.splice(0)'):
            check(f'{name}: no error', False, errors)

    def press(text: str, inside: str = 'document') -> None:
        stroma.page.click(*stroma.page.js(
            f"(r => [r.left + r.width / 2, r.top + r.height / 2])([...{inside}.querySelectorAll('button, a.monaco-button, [role=button]')]"
            f".find(b => b.innerText.trim() === {text!r}).getBoundingClientRect())"), settle=0.6)

    def enter() -> None:
        # (with its letter, as a keyboard sends it: without it a button isn't pressed)
        key = {'key': 'Enter', 'code': 'Enter', 'windowsVirtualKeyCode': 13}
        stroma.page.send('Input.dispatchKeyEvent', type='keyDown', text='\r', **key)
        stroma.page.send('Input.dispatchKeyEvent', type='keyUp', **key)
        time.sleep(0.6)

    stroma = start()
    try:
        page = stroma.page
        check('the notification comes by itself', until(f'!!{NOTICE}', 20))
        said = page.js(f'{NOTICE}.innerText')
        check('it names both mods', 'Better Horse' in said and LONG[:20] in said, said)
        look('1-notification')

        # the walkthrough, by mouse
        press('Show How It Works', NOTICE)
        check('the walkthrough opens', until(TITLE) == 'Your Script Mods Work Together', page.js(TITLE))
        check('its main button has the focus', page.js(FOCUS) == 'Continue', page.js(FOCUS))
        check('the example is of the own mods', 'Better Horse' in page.js(f'{CARD}.innerText'))
        look('2-step-1')
        press('Continue', CARD)
        check('the script is named', 'player.ws' in page.js(f'{CARD}.innerText'), page.js(f'{CARD}.innerText'))
        look('3-step-2')
        # by keyboard
        enter()
        check('Enter goes on', page.js(TITLE) == 'You Choose Where They Disagree', page.js(TITLE))
        check('the last button has the focus', page.js(FOCUS) == 'Got It', page.js(FOCUS))
        look('4-step-3')
        press('Back', CARD)
        check('back', page.js(TITLE) == 'Stroma Combines Their Changes', page.js(TITLE))
        check('the focus stays in the card', page.js(f'{CARD}.contains(document.activeElement)'))
        enter()
        press('Show Conflicts', CARD)
        check('it leads to the conflicts', until("document.querySelector('[data-part=sidebar]')?.innerText.includes('player.ws') || document.querySelector('[data-part=side]')?.innerText.includes('player.ws') || document.body.innerText.includes('player.ws')"))
        check('the card is gone', not page.js(f'!!{CARD}'))
        look('5-conflicts')

        # from the command palette, with Escape
        page.keys('Ctrl+Shift+P', settle=0.5)
        page.send('Input.insertText', text='script mods work')
        time.sleep(0.5)
        look('6-palette')
        enter()
        check('the command opens it', until(TITLE) == 'Your Script Mods Work Together', page.js(TITLE))
        for width, height in ((900, 600), (500, 420)):
            page.send('Emulation.setDeviceMetricsOverride', width=width, height=height, deviceScaleFactor=1, mobile=False)
            enter()
            look(f'7-{width}')
            check(f'its buttons are in sight at {width}', page.js(f"[...{CARD}.querySelectorAll('.onboarding-a-footer-right button')].every(b => b.getBoundingClientRect().bottom <= innerHeight && b.getBoundingClientRect().right <= innerWidth && b.getBoundingClientRect().left >= 0)"))
        page.send('Emulation.setDeviceMetricsOverride', width=1600, height=900, deviceScaleFactor=1, mobile=False)
        page.keys('Escape', settle=0.8)
        check('Escape closes it', not page.js(f'!!{CARD}'))
        print('closed', stroma.close(), flush=True)

        # a start anew: said once
        stroma = start()
        until("document.body.innerText.includes('Better Horse')", 20)
        time.sleep(4)
        check('it is said once', not stroma.page.js(f'!!{NOTICE}'))
        stroma.page.send('Emulation.setDeviceMetricsOverride', width=1600, height=900, deviceScaleFactor=1, mobile=False)
        stroma.page.js("document.querySelector('[role=menubar] [role=menuitem]:last-of-type')?.focus()")
        stroma.page.keys('Alt+H', settle=0.6)
        look('8-help-menu')
        check('the Help menu has it', stroma.page.js("document.body.innerText.includes('How Script Mods Work Together')"))
    finally:
        print('closed', stroma.close(), flush=True)
    print('all as it should be' if not wrong else f'WRONG: {wrong}')
    return bool(wrong)


if __name__ == '__main__':
    sys.exit(main())
