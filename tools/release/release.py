"""Builds a Stroma release (issue #27): Stroma.exe, its signature and latest.json, in dist/<version>/.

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

Publishing (uploading dist/<version>/ as a GitHub release) is a separate step, once hosting is decided.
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
DEFAULT_BASE = 'https://github.com/Yorivel/stroma-releases/releases/download/v{version}'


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
    if not args.key.is_file():
        print(f'No update key at {args.key} (see this script\'s notes).')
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
    print(f'Stroma {version}: {out} (Stroma.exe, Stroma.exe.sig, latest.json)')
    return 0


if __name__ == '__main__':
    sys.exit(main())
