"""Builds a Stroma release (issue #27): Stroma.exe, its signature, latest.json and StromaSetup.exe, in dist/<version>/.

    python tools/release/release.py                  # build, sign, write latest.json
    python tools/release/release.py --skip-build     # sign and describe the exe already built
    python tools/release/release.py --base-url http://127.0.0.1:8765   # where the exe will be served (tests)

What it checks first: the version is the same in package.json, src-tauri/Cargo.toml and src-tauri/tauri.conf.json,
and CHANGELOG.md has a section for it (its text becomes the release's notes; Stroma shows the same section, built in,
after the update).

The update key: Tauri's signer key, made once with `npx tauri signer generate --ci -w <key>`; its private half stays
on this PC (default %USERPROFILE%\\.stroma\\stroma-update.key, or STROMA_UPDATE_KEY) and must be backed up: without it no
later update can be signed. Its public half is src-tauri/update-key.pub, built into Stroma (update.rs), which refuses an
update whose signature doesn't match.

latest.json (what Stroma reads, update.rs Manifest):
    {"version": "0.2.0", "url": ".../Stroma.exe", "signature": "<the .sig file's text>", "notes": "...", "pub-date": ...}

StromaSetup.exe: the installer, VS Code's User Setup copied (StromaSetup.iss), built with Inno Setup 6's ISCC.exe
(installed per user by `winget install JRSoftware.InnoSetup --scope user`, or for all users). Its wizard images are made
here from Stroma's icon, at VS Code's sizes and place (wizard_images).

Publishing (uploading dist/<version>/ as a GitHub release) is a separate step.
"""
import argparse
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_KEY = Path(os.environ.get('USERPROFILE', '~')).expanduser() / '.stroma' / 'stroma-update.key'
DEFAULT_BASE = 'https://github.com/Yorivel/stroma/releases/download/v{version}'


def versions() -> dict[str, str]:
    """The version as each of the three files has it."""
    package = json.loads((ROOT / 'package.json').read_text(encoding='utf-8'))['version']
    conf = json.loads((ROOT / 'src-tauri' / 'tauri.conf.json').read_text(encoding='utf-8'))['version']
    cargo = re.search(r'^version\s*=\s*"([^"]+)"', (ROOT / 'src-tauri' / 'Cargo.toml').read_text(encoding='utf-8'),
                      re.M).group(1)
    return {'package.json': package, 'tauri.conf.json': conf, 'Cargo.toml': cargo}


def changelog_section(version: str) -> str | None:
    """CHANGELOG.md's section for `version`, without its heading (as src/lib/markdown.ts changelogSection)."""
    lines = (ROOT / 'CHANGELOG.md').read_text(encoding='utf-8').splitlines()
    start = next((i for i, line in enumerate(lines) if line.startswith(f'## [{version}]')), None)
    if start is None:
        return None
    end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith('## ')), len(lines))
    return '\n'.join(lines[start + 1:end]).strip()


def wizard_images(out: Path) -> None:
    """Inno's wizard images at every scale VS Code ships (resources/win32/inno-{big,small}-<scale>.bmp): a white
    picture of that size with Stroma's icon where VS Code's logo is, fitted inside the same box."""
    from PIL import Image
    icon = Image.open(ROOT / 'src-tauri' / 'icons' / 'icon.png').convert('RGBA')
    icon = icon.crop(icon.getbbox())
    # (size, VS Code's logo box: left, top, right, bottom), measured from VS Code's own images
    boxes = {
        'big-100': ((164, 314), (22, 107, 141, 206)), 'big-125': ((192, 386), (26, 134, 165, 251)),
        'big-150': ((246, 459), (33, 154, 212, 303)), 'big-175': ((273, 556), (37, 194, 236, 361)),
        'big-200': ((328, 604), (43, 200, 284, 401)), 'big-225': ((355, 700), (48, 241, 305, 456)),
        'big-250': ((410, 797), (55, 273, 354, 522)),
        'small-100': ((55, 55), (7, 10, 48, 45)), 'small-125': ((64, 68), (7, 13, 56, 54)),
        'small-150': ((83, 80), (12, 16, 71, 65)), 'small-175': ((92, 97), (10, 18, 81, 77)),
        'small-200': ((110, 106), (14, 18, 95, 87)), 'small-225': ((119, 123), (10, 20, 107, 101)),
        'small-250': ((138, 140), (14, 24, 123, 115)),
    }
    out.mkdir(parents=True, exist_ok=True)
    for name, (size, (left, top, right, bottom)) in boxes.items():
        side = min(right - left + 1, bottom - top + 1)
        logo = icon.resize((side, side), Image.LANCZOS)
        picture = Image.new('RGB', size, (255, 255, 255))
        x = (left + right + 1 - side) // 2
        y = (top + bottom + 1 - side) // 2
        picture.paste(logo, (x, y), logo)
        picture.save(out / f'inno-{name}.bmp')


def iscc() -> Path | None:
    """Inno Setup 6's compiler, installed per user or for all users."""
    for base in (os.environ.get('LOCALAPPDATA', ''), os.environ.get('ProgramFiles(x86)', ''),
                 os.environ.get('ProgramFiles', '')):
        found = Path(base) / ('Programs' if base == os.environ.get('LOCALAPPDATA') else '') / 'Inno Setup 6' / 'ISCC.exe'
        if base and found.is_file():
            return found
    return None


def run(command: str) -> None:
    print('>', command)
    subprocess.run(command, cwd=ROOT, check=True, shell=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--skip-build', action='store_true', help='use the exe already in target/release')
    parser.add_argument('--base-url', default=DEFAULT_BASE, help='where Stroma.exe will be served ({version} filled in)')
    parser.add_argument('--key', type=Path, default=Path(os.environ.get('STROMA_UPDATE_KEY', DEFAULT_KEY)))
    args = parser.parse_args()

    found = versions()
    if len(set(found.values())) != 1:
        print('The version differs between files:', found)
        return 1
    version = next(iter(found.values()))
    notes = changelog_section(version)
    if notes is None:
        print(f'CHANGELOG.md has no "## [{version}]" section: move the Unreleased lines under it first.')
        return 1
    if subprocess.run([sys.executable, str(ROOT / 'tools' / 'release' / 'notices.py'), '--check']).returncode:
        return 1
    if not args.key.is_file():
        print(f'No update key at {args.key} (see this script\'s notes).')
        return 1
    compiler = iscc()
    if compiler is None:
        print('No Inno Setup 6 (ISCC.exe): winget install JRSoftware.InnoSetup --scope user')
        return 1

    if not args.skip_build:
        run('npx tauri build --no-bundle')
    built = ROOT / 'src-tauri' / 'target' / 'release' / 'Stroma.exe'
    out = ROOT / 'dist' / version
    out.mkdir(parents=True, exist_ok=True)
    exe = out / 'Stroma.exe'
    shutil.copy2(built, exe)

    sig = exe.with_name('Stroma.exe.sig')
    sig.unlink(missing_ok=True)
    run(f'npx tauri signer sign -f "{args.key}" -p "" "{exe}"')  # the key has no password (generate --ci)
    manifest = {
        'version': version,
        'url': args.base_url.format(version=version).rstrip('/') + '/Stroma.exe',
        'signature': sig.read_text(encoding='utf-8').strip(),
        'notes': notes,
        'pub-date': datetime.datetime.now(datetime.timezone.utc).isoformat(timespec='seconds'),
    }
    (out / 'latest.json').write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf-8', newline='\n')

    images = ROOT / 'src-tauri' / 'target' / 'setup-images'
    wizard_images(images)
    script = ROOT / 'tools' / 'release' / 'StromaSetup.iss'
    run(f'"{compiler}" /Q /DVersion={version} /DSourceExe="{exe}" /DOutputDir="{out}" /DImagesDir="{images}" '
        f'/DIconFile="{ROOT / "src-tauri" / "icons" / "icon.ico"}" "{script}"')
    print(f'Stroma {version}: {out} (Stroma.exe, Stroma.exe.sig, latest.json, StromaSetup.exe)')
    return 0


if __name__ == '__main__':
    sys.exit(main())
