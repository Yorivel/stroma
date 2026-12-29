"""What Definitive Mod Manager makes of mods, to compare Stroma with: mounts lists of mods in a DMM of its own on a copy of
the game, on the hidden desktop, and keeps what it made. It is watched from outside only.

    python tools/live/dmm.py --setup <the game's folder> <DMM.exe's folder>
    python tools/live/dmm.py <lists.json> [name of a list ...]

`--setup` makes the copy, or adds what it lacks (about 30 GB, `testing/games` can be deleted after); the game is only read.
`lists.json`: `{"name": ["mod folder", ...]}`, the folders in `testing/games/dmm/app/mods`, first in the load order first. (Changes in a
file with the name of one about the mod are only turned on when it is listed itself: `"mod folder/modinfo.json"`.)
What came of each: `testing/runs/dmm/<name>` (`dmm/files`: the files it made, `mount_log.txt`: what it said about them).

`testing/games/dmm` holds `app` (DMM, unpacked), `steamapps/common/Crimson Desert` (of the game: every `.pamt`, `meta`, `bin64` without
Stroma's files, and the packs in `PACKS`; the DLC's the same),
`steamapps/appmanifest_3321460.acf` (DMM reads there whether the DLC is installed) and `webview`. The settings DMM shares between its copies and its nxm link are put back afterwards.
"""
from __future__ import annotations

import contextlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
import winreg
from pathlib import Path

import psutil

import live
from live import BACKUPS, HIDDEN, PORT, RUNS, TESTING, Page

HOME = TESTING / 'games' / 'dmm'
APP, GAME, OUT = HOME / 'app', HOME / 'steamapps' / 'common' / 'Crimson Desert', RUNS / 'dmm'
LOG = APP / 'mount_log.txt'
KEPT = BACKUPS / 'dmm'
UNFINISHED = KEPT / 'not put back'  # there from the copy until all is as before
# Rendering, sounds and the English voices (of the other languages the archive with most sound banks), tables, action charts, the interface,
# texts; and of the characters the archives with most of their looks and sockets. What lies
# elsewhere DMM takes for files the game doesn't have.
PACKS = ('0003', '0004', '0006', '0008', '0010', '0012', '0020', '0005/0.paz', '0035/0.paz', *(f'0009/{n}.paz' for n in (0, 6, 12, 20, 25, 28, 31, 36)))
A_SECOND = 200 << 20  # bytes to copy at most, as a game may be running from the same drive
STROMAS = {'stromavfs.toml', 'pdh.dll'}  # (what Stroma put beside the game's exe)
LONGEST = int(os.environ.get('DMM_LONGEST', 120))  # seconds for one list
NXM = r'HKCU\Software\Classes\nxm'
SHARED = {name: Path(os.path.expandvars(at)) for name, at in {
    'roaming': r'%APPDATA%\DefinitiveModManager', 'roaming-com': r'%APPDATA%\com.definitive.modmanager',
    'local-com': r'%LOCALAPPDATA%\com.definitive.modmanager'}.items()}


def setup(game: Path, dmm: Path) -> None:
    """Makes the copy of the game and of DMM, without what Stroma put into the game's folder."""
    steam = game.parent.parent
    for path in game.rglob('*'):
        at = path.relative_to(game)
        parts = [part for part in at.parts if part not in ('dlc', 'dlc_01')]
        wanted = parts and (path.suffix == '.pamt' or parts[0] in ('meta', *PACKS) or '/'.join(parts) in PACKS
                            or parts[0] == 'bin64' and len(parts) == 2)
        if path.is_file() and wanted and path.name.lower() not in STROMAS and not (GAME / at).exists():
            copy(path, GAME / at)
    if not APP.exists():
        shutil.copy2(steam / 'appmanifest_3321460.acf', HOME / 'steamapps')
        APP.mkdir()
        shutil.copy2(dmm / 'DMM.exe', APP)
        (APP / 'mods').mkdir()


def copy(path: Path, to: Path) -> None:
    """Copies `path`, not too fast; only a whole one gets the name `to`."""
    to.parent.mkdir(parents=True, exist_ok=True)
    part = to.with_name(to.name + '.part')
    with path.open('rb') as old, part.open('wb') as new:
        while block := old.read(A_SECOND // 10):
            new.write(block)
            time.sleep(0.1)
    shutil.copystat(path, part)
    part.replace(to)


def links_open_with() -> str:
    """The command Windows runs for an nxm link; empty when there is none."""
    try:
        return winreg.QueryValue(winreg.HKEY_CLASSES_ROOT, r'nxm\shell\open\command')
    except OSError:
        return ''


def keep() -> None:
    """Copies what every DMM on this PC shares. What a run that was cut short left goes back first."""
    if UNFINISHED.exists():
        put_back()
    # (kept as the state before, it would come back after every run: what had the links is lost then)
    if str(APP).lower() in links_open_with().lower():
        sys.exit("nxm links open with the test's DMM: give them back to the program that had them first")
    shutil.rmtree(KEPT, ignore_errors=True)
    KEPT.mkdir(parents=True)
    for name, folder in SHARED.items():
        if folder.is_dir():
            shutil.copytree(folder, KEPT / name)
    subprocess.run(['reg', 'export', NXM, str(KEPT / 'nxm.reg'), '/y'], capture_output=True)
    UNFINISHED.touch()


def put_back() -> None:
    """Undoes what this run changed of it, and says what still differs."""
    if not UNFINISHED.exists():
        return  # (nothing was kept for this run: what lies there is from an older one)
    for name, folder in SHARED.items():
        kept = KEPT / name
        if not kept.is_dir():
            continue
        before = {f.relative_to(kept): f for f in kept.rglob('*') if f.is_file()}
        for path in [f for f in folder.rglob('*') if f.is_file()]:
            of = before.get(path.relative_to(folder))
            if of is None:
                path.unlink()
            elif of.read_bytes() != path.read_bytes():
                shutil.copy2(of, path)
        for at, of in before.items():
            if not (folder / at).exists():
                (folder / at).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(of, folder / at)
    if (KEPT / 'nxm.reg').exists():
        now = RUNS / 'nxm-now.reg'
        subprocess.run(['reg', 'export', NXM, str(now), '/y'], capture_output=True)
        if now.read_bytes() != (KEPT / 'nxm.reg').read_bytes():
            subprocess.run(['reg', 'delete', NXM, '/f'], capture_output=True)
            subprocess.run(['reg', 'import', str(KEPT / 'nxm.reg')], capture_output=True)
        now.unlink()
    UNFINISHED.unlink(missing_ok=True)
    if str(APP).lower() in links_open_with().lower():
        print("NOT put back: nxm links open with the test's DMM")


def config(mods: list[str]) -> dict:
    """DMM's settings with `mods` turned on, in this order."""
    changes, files, order = [], [], []
    for mod in mods:
        if mod.lower().endswith('.json'):
            changes.append(mod)
            order.append(mod)
            continue
        there = list((APP / 'mods' / mod).iterdir())
        own = [f'{mod}/{f.name}' for f in there
               if f.suffix.lower() == '.json' and f.name.lower() not in ('modinfo.json', 'manifest.json', 'mod.json')]
        changes += own
        order += own
        if any(f.is_dir() and (f.name == 'files' or re.fullmatch(r'\d{4}', f.name)) for f in there):
            files.append(mod)
            order.append(f'browser:{mod}')
    return {'gamePath': str(GAME), 'modsPath': str(APP / 'mods'),
            'activeMods': [{'fileName': f, 'disabledIndices': []} for f in changes], 'activeAsiMods': [],
            'activeTextures': [], 'activeBrowserMods': files, 'selectedLanguage': 'english',
            'definitiveLoadOrder': order, 'configVersion': 1}


def mount(name: str, mods: list[str]) -> str:
    """Has DMM mount `mods`, and keeps what it made as `name`. What it said."""
    out, settings = OUT / name, config(mods)
    if not settings['activeMods'] and not settings['activeBrowserMods']:
        return 'SKIPPED: nothing in it DMM could turn on this way'
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    LOG.unlink(missing_ok=True)
    (APP / 'config.json.bak').unlink(missing_ok=True)
    (APP / 'config.json').write_text(json.dumps(settings, indent=1), encoding='utf-8')
    env = os.environ | {'WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS': f'--remote-debugging-port={PORT}',
                        'WEBVIEW2_USER_DATA_FOLDER': str(HOME / 'webview')}
    process = subprocess.Popen([APP / 'DMM.exe'], cwd=APP, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    live.started(process.pid)
    try:
        page, shown, until = None, '', time.time() + 60
        while time.time() < until and process.poll() is None:
            time.sleep(0.4)
            try:
                page = page or Page(PORT)
                if 'Mount Mods' in page.js('document.body.innerText'):
                    break
            except Exception:  # noqa: BLE001 (not up yet, in whichever way)
                page = None
        if not page:
            return 'FAILED: its window did not come up'
        time.sleep(1.5)
        if json.loads((APP / 'config.json').read_text(encoding='utf-8'))['gamePath'] != str(GAME):
            return 'FAILED: it is not on the copy of the game'
        for button in ('Get started', 'Got it', 'Mount Mods'):
            page.js(f"[...document.querySelectorAll('button')].find(b => b.innerText.trim() === '{button}')?.click()")
            time.sleep(0.3)
        for _ in range(LONGEST * 2):
            time.sleep(0.5)
            shown = page.js('document.body.innerText')
            if 'Proceed with Mount' in shown:  # (a check failed: what somebody who goes on all the same gets)
                page.js("[...document.querySelectorAll('button')].find(b => b.innerText.trim() === 'Proceed with Mount')?.click()")
            said = re.search(r'Mounted \d+ mod[^\n]*|Mount failed[^\n]*|[Nn]othing to mount[^\n]*', shown)
            if said and LOG.exists() and time.time() - LOG.stat().st_mtime > 1.5:
                return said[0]
            gone = re.search(r'\d+ active mods? missing from disk: [^—\n]*', shown)
            if gone and not LOG.exists() and len(settings['definitiveLoadOrder']) == 1:
                return f'FAILED: it has none to turn on ({gone[0].strip()})'
        page.capture().save(out / 'stuck.png')
        (out / 'stuck.txt').write_text(shown, encoding='utf-8')
        return 'FAILED: it did not finish (stuck.png)'
    finally:
        its = psutil.Process(process.pid).children(recursive=True) if process.poll() is None else []
        process.kill()
        process.wait(10)
        for browser in its:  # (one left behind holds the webview's folder, and the next DMM shows nothing)
            with contextlib.suppress(psutil.Error):
                browser.kill()
        time.sleep(0.4)
        made = GAME / 'bin64' / 'dmm'
        if made.is_dir():
            shutil.copytree(made, out / 'dmm')
            shutil.rmtree(made)
        if LOG.exists():
            shutil.copy2(LOG, out)


def main() -> int:
    if sys.argv[1:2] == ['--setup']:
        setup(Path(sys.argv[2]), Path(sys.argv[3]))
        return 0
    if not os.environ.get(HIDDEN):
        if live.running('DMM.exe'):
            sys.exit('DMM is open: close it first, it shares settings with the test copy')
        live.on_hidden_desktop(560, keep, put_back)
    lists = json.loads(Path(sys.argv[1]).read_text(encoding='utf-8'))
    good = True
    for name in sys.argv[2:] or lists:
        start = time.time()
        said = mount(name, lists[name])
        files = sum(1 for f in (OUT / name / 'dmm' / 'files').rglob('*') if f.is_file())
        print(f'{name}: {said} ({files} files, {time.time() - start:.0f} s)', flush=True)
        good &= not said.startswith('FAILED')
    return 0 if good else 1


if __name__ == '__main__':
    sys.exit(main())
