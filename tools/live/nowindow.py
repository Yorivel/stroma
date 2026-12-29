"""Stroma when Windows doesn't give it its window (#138), on a desktop nobody sees, with no library.

    python tools/live/nowindow.py [Stroma.exe]      # without: the debug build

A first Stroma holds the WebView2 folder; a second one, with other browser arguments, is refused there. Let go after two
seconds: the second one's window has to come. Kept: it has to say so and end. Ends with 1 when something is another way.
"""
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from live import PORT, ROOT, RUNS, Live, on_hidden_desktop, press, ran_before, started, texts, user32, windows

WORK = RUNS / 'nowindow'
wrong = []


def check(what: str, good: bool, shown='') -> None:
    print('ok   ' if good else 'WRONG', what, '' if good else f'({shown})', flush=True)
    if not good:
        wrong.append(what)


def second(exe: Path, name: str) -> tuple[subprocess.Popen, Path]:
    data = WORK / name
    ran_before(data)
    env = os.environ | {'STROMA_USER_DATA': str(data), 'WEBVIEW2_USER_DATA_FOLDER': str(RUNS / 'webview'),
                        'WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS': f'--remote-debugging-port={PORT + 1}'}
    process = subprocess.Popen([exe], env=env)
    started(process.pid)
    return process, data


def said(data: Path, what: str, seconds: float) -> bool:
    """Whether its log says so by then."""
    end = time.time() + seconds
    while time.time() < end:
        if any(what in log.read_text(encoding='utf-8', errors='replace') for log in data.rglob('*.log')):
            return True
        time.sleep(0.1)
    return False


def main() -> int:
    exe = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'src-tauri/target/debug/Stroma.exe'
    on_hidden_desktop(110)
    shutil.rmtree(WORK, ignore_errors=True)

    for name in ('first', 'let-go', 'kept'):
        (WORK / name / 'User').mkdir(parents=True)
        (WORK / name / 'User' / 'State.toml').write_text('last-version = "0.65.0"\n', encoding='utf-8')

    first = Live(exe, WORK / 'first')
    process, data = second(exe, 'let-go')
    check('refused at first', said(data, 'trying again', 15))
    for window in windows(first.process.pid):  # (its own only: `close` ends every Stroma of this program)
        user32.PostMessageW(window, 0x10, 0, 0)
    check('the first one closes', wait_for(lambda: first.process.poll() is not None, 10) or False)
    check('its window comes once the folder is free', wait_for(lambda: windows(process.pid), 15) or False, process.poll())
    check('without a word', not said(data, 'no main window', 0.5))
    process.kill()
    process.wait(10)
    time.sleep(2)  # (its browser goes)

    first = Live(exe, WORK / 'first')
    try:
        process, data = second(exe, 'kept')
        check('it gives up', said(data, 'no main window', 25))
        found = wait_for(lambda: windows(process.pid, untitled=True), 10) or []
        check('it says so', bool(found), found)
        for window in found:
            print('     ', texts(window).replace('\n', ' | '))
            press(window, 0x0D)
        try:
            check('and ends', process.wait(10) == 1, process.returncode)
        except subprocess.TimeoutExpired:
            check('and ends', False, 'still there')
            process.kill()
    finally:
        print(first.close())
    print('GOOD' if not wrong else f'{len(wrong)} WRONG: {wrong}')
    return 1 if wrong else 0


def wait_for(what, seconds: float):
    end = time.time() + seconds
    while time.time() < end:
        if found := what():
            return found
        time.sleep(0.1)
    return None


if __name__ == '__main__':
    sys.exit(main())
