import { describe, expect, it } from 'vitest';
import { findInGuide, GUIDE, readGuide, searchGuide } from './guide';

const FILES = {
  'SUMMARY.md':
    '# Table of contents\n\n- [Home](README.md)\n- [Setup](start/setup.md)\n- [Mods](mods/README.md)\n  - [Conflicts](mods/conflicts.md)\n',
  'README.md': '---\ndescription: All of it\n---\n\n# Stroma\n\nHello.\n',
  'start/setup.md':
    "---\ndescription: The first mod\n---\n\n# Setup\n\n## 1. Install it\n\nRun **StromaSetup.exe**.\n\n## What Doesn't Matter\n\nNothing about conflicts.\n",
  'mods/README.md': '# Mods\n\n{% content-ref url="conflicts.md" %}\n[Conflicts](conflicts.md)\n{% endcontent-ref %}\n',
  'mods/conflicts.md':
    '---\ndescription: Who wins\n---\n\n# Conflicts\n\nTwo mods.\n\n## Change Who Wins\n\nMove it below.\n',
};
const parts = readGuide(FILES);
const found = (typed: string) => searchGuide(parts, typed).map((p) => p.section ?? p.page);

describe('the guide', () => {
  it('has its pages and sections at the addresses GitBook gives them', () => {
    expect(parts.map((p) => p.url.slice(GUIDE.length))).toEqual([
      '',
      'setup',
      'setup#id-1.-install-it',
      'setup#what-doesnt-matter',
      'mods',
      'mods/conflicts',
      'mods/conflicts#change-who-wins',
    ]);
  });

  it('finds what is called so before what only mentions it, each page once', () => {
    expect(found('conflicts')).toEqual(['Conflicts', "What Doesn't Matter"]);
    expect(found('change wins')).toEqual(['Change Who Wins']);
    expect(found('stromasetup')).toEqual(['1. Install it']);
  });

  it('gives beside other rows only what is called so, else the one that says most of it', () => {
    const few = (typed: string) => searchGuide(parts, typed, true).map((p) => p.section ?? p.page);
    expect(few('conflicts')).toEqual(['Conflicts']);
    expect(few('stromasetup')).toEqual(['1. Install it']);
  });

  it('wants every word, at a start of one', () => {
    expect(found('conflicts nowhere')).toEqual([]);
    expect(found('onflicts')).toEqual([]);
    expect(found('(')).toEqual([]);
  });

  it('lists its pages while nothing is typed', () => {
    expect(found('')).toEqual(['Home', 'Setup', 'Mods', 'Conflicts']);
  });
});

describe("Stroma's own guide", () => {
  it('is all in, every page of its contents read', () => {
    const contents = import.meta.glob<string>('/guide/SUMMARY.md', { eager: true, query: '?raw', import: 'default' });
    const listed = Object.values(contents)[0].match(/\]\(.+\.md\)/g);
    expect(findInGuide('')).toHaveLength(listed?.length ?? -1);
  });

  it.each([
    ['conflict', 'mods/conflicts'],
    ['vortex', 'coming-from'],
    ['put back', 'play/clean-folder'],
    ['own saves', 'play/profiles'],
    ['separators', 'mods/mod-list'],
    ['skse', 'games/skyrim'],
    ['shortcuts', 'setup/window'],
    ['backup', 'setup/storage'],
    ['premium', 'nexus/downloads'],
    ['ban', 'play/outside'],
    ['uninstall', 'setup/update-uninstall'],
  ])('answers "%s" with %s among the first three', (typed, page) => {
    const first = findInGuide(typed).slice(0, 3);
    expect(first.map((r) => r.id.slice(GUIDE.length).split('#')[0])).toContain(page);
  });
});
