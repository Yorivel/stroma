"""Keeps the releases page readable (#120): only the newest release shows its notes, every older one has them in a dropdown,
the text itself unchanged. And the guide's page of all versions, made from CHANGELOG.md.

    python tools/release/releases.py --history        # writes guide/help/versions.md
    python tools/release/releases.py --fold           # after publishing: folds what isn't folded, but for the newest
    python tools/release/releases.py --fold v0.40.0   # that one only

Before the first change of a run all notes are saved to testing/backups/release-notes/ (not committed). Nothing is deleted: a
release keeps its files, tag, date and text. Needs GitHub's CLI, signed in.
"""
import argparse
import datetime
import json
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REPO = 'Yorivel/stroma'
PAGE = ROOT / 'guide' / 'help' / 'versions.md'
OPEN, CLOSE = '<details>\n<summary>What changed</summary>\n\n', '\n\n</details>\n'
GROUP = 10


def api(path: str, *more: str, body: dict | None = None):
    done = subprocess.run(['gh', 'api', f'repos/{REPO}/{path}', *more, *(['--input', '-'] if body else [])], cwd=ROOT,
                          input=json.dumps(body) if body else None, capture_output=True, text=True, encoding='utf-8')
    if done.returncode:
        sys.exit(f'{path}: {done.stderr.strip()}')
    return json.loads(done.stdout)


def releases() -> list[dict]:
    pages = api('releases?per_page=100', '--paginate', '--slurp')
    return [release for page in pages for release in page]


def facts(release: dict) -> tuple:
    """What folding must leave as it is."""
    files = sorted((a['name'], a['size'], a['digest']) for a in release['assets'])
    return release['tag_name'], release['name'], release['published_at'], release['draft'], release['prerelease'], files


def fold(only: str | None) -> None:
    newest = api('releases/latest')['tag_name']
    before = releases()
    saved = ROOT / 'testing' / 'backups' / 'release-notes' / f'{datetime.datetime.now():%Y-%m-%d %H%M%S}.json'
    saved.parent.mkdir(parents=True, exist_ok=True)
    saved.write_text(json.dumps(before, indent=1), encoding='utf-8')
    due = [r for r in before if r['tag_name'] != newest and only in (None, r['tag_name'])
           and r['body'] and not r['body'].startswith('<details>')]
    print(f'{len(before)} releases, their notes saved to {saved.relative_to(ROOT)}; to fold: {len(due)}')
    for release in due:
        # (without make_latest an edited release could become the one the updater reads)
        api(f'releases/{release["id"]}', '--method', 'PATCH',
            body={'body': OPEN + release['body'].strip() + CLOSE, 'make_latest': 'false'})
        time.sleep(1)  # (GitHub takes about 80 changes a minute)
    after = {r['tag_name']: r for r in releases()}
    wrong = [r['tag_name'] for r in before if facts(r) != facts(after[r['tag_name']])]
    texts = [r['tag_name'] for r in due
             if after[r['tag_name']]['body'].replace('\r\n', '\n') != (OPEN + r['body'].strip() + CLOSE).replace('\r\n', '\n')]
    latest = api('releases/latest')['tag_name']
    if len(after) != len(before) or wrong or texts or latest != newest:
        sys.exit(f'NOT GOOD: {len(after)} releases, changed: {wrong}, other text: {texts}, latest: {latest}')
    print(f'GOOD: {len(after)} releases with their files, {latest} is still the newest')


def summary(section: str) -> str:
    """A version in one line: what its first entry says, up to its first full stop."""
    entry = re.search(r'^- (.+(?:\n  .+)*)', section, re.M)
    text = ' '.join(entry[1].split()) if entry else ' '.join(section.split())
    text = re.sub(r'\[([^\]]+)\]\([^)]*\)', r'\1', text).replace('**', '').replace('`', '')
    text = re.sub(r' \((?:#\d+(?:, )?)+\)', '', text)
    text = re.split(r'(?<=[a-z)"])[.:] (?=[A-Z"])', text)[0].rstrip('.:')
    if len(text) > 160:
        text = text[:160].rsplit(' ', 1)[0].rstrip(',;:') + '...'
    return text.replace('<', '&lt;').replace('|', '/').replace('{', '&#123;')


def history() -> None:
    text = (ROOT / 'CHANGELOG.md').read_text(encoding='utf-8')
    parts = re.split(r'^## \[(\d+\.\d+\.\d+)\] - (\S+)\n', text, flags=re.M)[1:]
    versions = [(v, date, summary(section)) for v, date, section in zip(parts[::3], parts[1::3], parts[2::3])]
    groups: dict[tuple, list] = {}
    for one in versions:
        major, minor, _ = (int(n) for n in one[0].split('.'))
        groups.setdefault((major, minor // GROUP), []).append(one)
    out = ['---', 'description: Every version of Stroma, and what it brought', '---', '', '# All Versions', '',
           'The newest is on top. A version leads to its page on GitHub, with all its changes and its files. '
           'What the next version brings is in the [Changelog](changelog.md).', '']
    for found in groups.values():
        name = found[0][0] if len(found) == 1 else f'{found[-1][0]} to {found[0][0]}'
        out += ['<details>', '', f'<summary>{name}</summary>', '']
        out += [f'- [**{v}**](https://github.com/{REPO}/releases/tag/v{v}), {date}: {line}' for v, date, line in found]
        out += ['', '</details>', '']
    PAGE.write_text('\n'.join(out).rstrip() + '\n', encoding='utf-8', newline='\n')
    print(PAGE.relative_to(ROOT), len(versions), 'versions')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--history', action='store_true')
    parser.add_argument('--fold', nargs='?', const='all', metavar='TAG')
    args = parser.parse_args()
    if args.history:
        history()
    if args.fold:
        fold(None if args.fold == 'all' else args.fold)
    if not (args.history or args.fold):
        parser.print_help()
