"""A Stroma release (issues #27, #119), in dist/<version>/: what is published, and Stroma.exe to test with.

    python tools/release/release.py --github         # a release: takes what GitHub built from the tag, checks and signs it
    python tools/release/release.py                  # builds here instead, for tests
    python tools/release/release.py --skip-build     # the same with the exe already built
    python tools/release/release.py --build-only     # builds without signing (what .github/workflows/release.yml runs)
    python tools/release/release.py --base-url http://127.0.0.1:8765   # where the update will be served (tests)

Published are three files:
    StromaSetup.exe               the installer, the only one people need
    stroma-update-<version>.bin   Stroma.exe under a name nobody takes for the download: the updater's
    latest.json                   what Stroma reads, update.rs Manifest:
        {"version": "0.2.0", "url": ".../stroma-update-0.2.0.bin", "signature": "...", "notes": "...", "pub-date": ...}
release-notes.md is the text of the release's page. StromaSetup.exe and latest.json keep their names for good: links and installed copies of Stroma go to them.

What it checks first: the version is the same in package.json, src-tauri/Cargo.toml and src-tauri/tauri.conf.json,
and CHANGELOG.md has a section for it (its text becomes the release's notes; Stroma shows the same section, built in,
after the update).

--github: GitHub builds from the version's tag and attests what it built. Before anything is signed here, the attestation
has to say that these very files come from this repo's release.yml, run for that tag and that commit, on GitHub's own
machine; and the tag has to be on `main` and be what is checked out. A signature on something unchecked would make the key
worthless. Needs GitHub's CLI, signed in.

The update key: Tauri's signer key, made once with `npx tauri signer generate --ci -w <key>`; its private half stays
on this PC (default %USERPROFILE%\\.stroma\\stroma-update.key, or STROMA_UPDATE_KEY), never in the repo, a secret or a
workflow, and must be backed up: without it no later update can be signed. Its public half is src-tauri/update-key.pub,
built into Stroma (update.rs), which refuses an update whose signature doesn't match.

StromaSetup.exe is VS Code's User Setup copied (StromaSetup.iss), built with Inno Setup 6's ISCC.exe (installed per user
by `winget install JRSoftware.InnoSetup --scope user`, or for all users). Its wizard images are made here from Stroma's
icon, at VS Code's sizes and place (wizard_images).

Publishing (`gh release create`) is a separate step: docs/RULES.md, Releasing.
"""
import argparse
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_KEY = Path(os.environ.get('USERPROFILE', '~')).expanduser() / '.stroma' / 'stroma-update.key'
REPO = 'Yorivel/stroma'
WORKFLOW = f'{REPO}/.github/workflows/release.yml'
DEFAULT_BASE = f'https://github.com/{REPO}/releases/download/v{{version}}'
# (above the notes on the release's page only, not in Stroma)
FIRST_LINE = 'New here? Download **StromaSetup.exe**. The other files are for automatic updates.'
BUILT = ('Stroma.exe', 'StromaSetup.exe')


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


def said(*command: str) -> str:
    """What a command answers; it ends the release when it fails."""
    done = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, encoding='utf-8')
    if done.returncode:
        sys.exit(f'{" ".join(command[:3])} failed: {(done.stderr or done.stdout).strip()}')
    return done.stdout.strip()


def tagged_commit(version: str) -> str:
    """The commit of the version's tag, the same here and on GitHub, on `main`, and what is checked out."""
    tag = f'v{version}'
    commit = said('git', 'rev-parse', f'{tag}^{{commit}}')
    there = dict(reversed(line.split('\t')) for line in said('git', 'ls-remote', 'origin', f'refs/tags/{tag}*').splitlines())
    # (an annotated tag is an object of its own: ^{} is the commit)
    if there.get(f'refs/tags/{tag}^{{}}', there.get(f'refs/tags/{tag}')) != commit:
        sys.exit(f'{tag} on GitHub is another commit than here, or not there.')
    said('git', 'fetch', '-q', 'origin', 'main')
    if subprocess.run(['git', 'merge-base', '--is-ancestor', commit, 'origin/main'], cwd=ROOT).returncode:
        sys.exit(f'{tag} is not on main.')
    if said('git', 'rev-parse', 'HEAD') != commit or said('git', 'status', '--porcelain', '--untracked-files=no'):
        sys.exit(f'Check out {tag} without changes: the notes and the version come from here.')
    return commit


def attested(file: Path, ref: str, commit: str) -> None:
    """Ends the release unless GitHub built `file` from `commit`, with the release workflow run for `ref`."""
    said('gh', 'attestation', 'verify', str(file), '--repo', REPO, '--signer-workflow', WORKFLOW, '--source-ref', ref,
         '--source-digest', commit, '--deny-self-hosted-runners')
    print('GitHub built', file.name, 'from', commit[:9])


def fetch(version: str, out: Path) -> None:
    """Takes what GitHub built for the version's tag into `out`, once it is checked."""
    commit = tagged_commit(version)
    runs = json.loads(said('gh', 'run', 'list', '--repo', REPO, '--workflow', 'release.yml', '--branch', f'v{version}',
                           '--commit', commit, '--status', 'success', '--json', 'databaseId'))
    if not runs:
        sys.exit(f'No finished run of release.yml for v{version}: gh run list --workflow release.yml')
    with tempfile.TemporaryDirectory() as folder:
        said('gh', 'run', 'download', str(runs[0]['databaseId']), '--repo', REPO, '--name', 'stroma', '--dir', folder)
        built = Path(folder) / version  # (the workflow's dist/<version>/)
        for name in BUILT:
            attested(built / name, f'refs/tags/v{version}', commit)
        for name in BUILT:
            shutil.copy2(built / name, out / name)


def build(version: str, out: Path, skip_build: bool) -> None:
    """Builds Stroma.exe and its installer into `out`."""
    compiler = iscc()
    if compiler is None:
        sys.exit('No Inno Setup 6 (ISCC.exe): winget install JRSoftware.InnoSetup --scope user')
    if not skip_build:
        run('npx tauri build --no-bundle')
    exe = out / 'Stroma.exe'
    shutil.copy2(ROOT / 'src-tauri' / 'target' / 'release' / 'Stroma.exe', exe)
    images = ROOT / 'src-tauri' / 'target' / 'setup-images'
    wizard_images(images)
    script = ROOT / 'tools' / 'release' / 'StromaSetup.iss'
    run(f'"{compiler}" /Q /DVersion={version} /DSourceExe="{exe}" /DOutputDir="{out}" /DImagesDir="{images}" '
        f'/DIconFile="{ROOT / "src-tauri" / "icons" / "icon.ico"}" "{script}"')


def sign(version: str, notes: str, out: Path, key: Path, base_url: str) -> None:
    """Writes the updater's file and latest.json, signed with the update key, and the text of the release's page."""
    update = out / f'stroma-update-{version}.bin'
    shutil.copy2(out / 'Stroma.exe', update)
    run(f'npx tauri signer sign -f "{key}" -p "" "{update}"')  # the key has no password (generate --ci)
    sig = update.with_name(f'{update.name}.sig')
    manifest = {
        'version': version,
        'url': f'{base_url.format(version=version).rstrip("/")}/{update.name}',
        'signature': sig.read_text(encoding='utf-8').strip(),
        'notes': notes,
        'pub-date': datetime.datetime.now(datetime.timezone.utc).isoformat(timespec='seconds'),
    }
    sig.unlink()  # (it is in latest.json)
    (out / 'latest.json').write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf-8', newline='\n')
    (out / 'release-notes.md').write_text(f'{FIRST_LINE}\n\n{notes}\n', encoding='utf-8', newline='\n')


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    how = parser.add_mutually_exclusive_group()
    how.add_argument('--github', action='store_true', help="take GitHub's build of the version's tag, checked")
    how.add_argument('--skip-build', action='store_true', help='use the exe already in target/release')
    how.add_argument('--build-only', action='store_true', help='build, without signing')
    parser.add_argument('--base-url', default=DEFAULT_BASE, help='where the update will be served ({version} filled in)')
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
    if not args.build_only and not args.key.is_file():
        print(f'No update key at {args.key} (see this script\'s notes).')
        return 1

    out = ROOT / 'dist' / version
    shutil.rmtree(out, ignore_errors=True)  # (nothing of an earlier try gets published with it)
    out.mkdir(parents=True)
    if args.github:
        fetch(version, out)
    else:
        build(version, out, args.skip_build)
    if not args.build_only:
        sign(version, notes, out, args.key, args.base_url)
    print(f'Stroma {version}: {out} ({", ".join(sorted(f.name for f in out.iterdir()))})')
    return 0


if __name__ == '__main__':
    sys.exit(main())
