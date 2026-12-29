import { expect, it } from 'vitest';
import {
  checkInShort,
  inShort,
  linkOf,
  reportBlocks,
  type ArchiveCheck,
  type Imported,
  type ReportLink,
} from './importreport';
import type { Block, Inline } from './markdown';

const nothing: Imported = {
  when: 1_767_000_000,
  manager: 'Mod Organizer 2',
  setup: 'Main',
  stopped: false,
  deployed: false,
  main: null,
  already: 0,
  mods: [],
  'to-fix': [],
  failed: [],
  gone: [],
  profiles: [],
  'own-saves': [],
  'own-settings': [],
  unsorted: [],
  off: [],
  tools: [],
  'tools-left': [],
};

const links: ReportLink[] = [];
const words = (runs: Inline[]): string =>
  runs
    .map((run) => {
      if (run.kind === 'page') links.push(linkOf(run.href));
      return typeof run.text === 'string' ? run.text : words(run.text);
    })
    .join('');
const lines = (blocks: Block[]): string[] =>
  blocks.flatMap((b) => {
    if (b.kind === 'heading') return [`# ${words(b.text)}`];
    if (b.kind === 'paragraph') return [words(b.text)];
    if (b.kind === 'list') return b.items.map((i) => `- ${words(i.text)}`);
    if (b.kind === 'fold') return [`> ${words(b.summary)}`, ...lines(b.blocks)];
    return [];
  });
const page = (more: Partial<Imported>, gone: string[] = []) => {
  links.length = 0;
  const has = (name: string) => !gone.includes(name);
  return lines(reportBlocks({ ...nothing, ...more }, 'Skyrim', has, has)).slice(1);
};

it('names what needs a look first, then what is missing, then what came', () => {
  const said = page({
    mods: ['B', 'A [1]'],
    'to-fix': ['B'],
    failed: [['C', 'it is in use']],
    gone: ['D'],
    profiles: ['Main', 'Test'],
    'own-saves': ['Main'],
    'own-settings': ['Main'],
    'tools-left': ['Edit'],
    already: 1,
  });
  expect(said).toEqual([
    '# Needs a Look',
    '1 mod needs fixing: the game gets nothing from it as it is. Show in Mod List',
    '- B',
    "# Didn't Come Along",
    "1 thing couldn't be copied. Import Again... copies only what is missing.",
    '- C: it is in use.',
    "1 mod is in Mod Organizer 2's list, but its folder is gone.",
    '- D',
    "1 program didn't become a tool: it uses a folder of Mod Organizer 2's that Stroma doesn't have. Add it in the Tools view with a folder of your own.",
    '- Edit',
    '# Came Along',
    '2 profiles:',
    '- Main, with its own saves and settings',
    '- Test',
    '2 mods:',
    '- A [1]',
    '- B',
    '1 mod was in already.',
  ]);
  expect(links).toContainEqual({ to: 'mod', name: 'A [1]' });
  expect(links).toContainEqual({ to: 'mods', which: 'to-fix' });
});

it('leads only to what is still there, and folds a long list', () => {
  const mods = Array.from({ length: 11 }, (_, i) => `Mod ${i}`);
  expect(page({ mods, 'to-fix': ['Mod 3'] }, mods)).toContain('> Show all 11 mods');
  expect(links.filter((l) => l.to === 'mod' || l.to === 'mods')).toEqual([]);
});

it('says that it was stopped, and that nothing came in', () => {
  expect(page({ stopped: true })).toEqual([
    'You stopped it before it was done. Import Again... goes on from there.',
    'Nothing came in.',
  ]);
});

it('is short in the message', () => {
  const short = (more: Partial<Imported>) => inShort({ ...nothing, ...more });
  expect(short({})).toBe('');
  expect(short({ off: ['A'] })).toBe('1 thing needs a look.');
  expect(short({ off: ['A', 'B'], gone: ['C'] })).toBe("2 things need a look, 1 didn't come along.");
});

const compared: ArchiveCheck = {
  same: 3,
  options: ['Asks'],
  differs: [
    { name: 'Mine', changed: ['a.txt'], added: ['b.txt'], missing: ['c.txt'] },
    { name: 'Gone', changed: Array.from({ length: 12 }, (_, i) => `${i}.txt`), added: [], missing: [] },
  ],
  noArchive: 1,
  left: 2,
  failed: [['Broken', 'it is no archive']],
  stopped: false,
};

it("says what isn't as its archive has it, and offers to keep it", () => {
  links.length = 0;
  const has = (name: string) => name !== 'Gone';
  const blocks = reportBlocks(nothing, 'Skyrim', has, has, compared);
  const said = lines(blocks);
  const at = said.indexOf('# Compared with Their Archives');
  expect(said.slice(at + 1, -1)).toEqual([
    "2 mods aren't compared yet. It shows which files you changed, so that updates don't simply replace them. Compare Now",
    "2 mods aren't as their archives have them. Did you change them yourself? Then keep that as your edits, and Stroma asks before an update replaces them. ",
    '- Gone',
    '- Mine: Keep as My Edits',
    "For 1 mod Stroma can't tell what you chose in its installer. It works as it is; choose again to have updates remember it.",
    '- Asks: Choose Again...',
    "1 mod couldn't be compared. Try Again",
    '- Broken: it is no archive.',
    '3 mods are fine.',
    "1 mod can't be compared, as its archive isn't on this PC.",
  ]);
  expect(links).toContainEqual({ to: 'keep', names: ['Mine'] });
  expect(links).toContainEqual({ to: 'options', name: 'Asks' });
  const list = blocks.find((b) => b.kind === 'list');
  const files = list?.kind === 'list' ? list.items.map((i) => i.items.map((f) => words(f.text))) : [];
  expect(files[0].slice(-2)).toEqual(['7.txt (changed)', 'and 4 more']);
  expect(files[1]).toEqual(['a.txt (changed)', 'b.txt (not in the archive)', 'c.txt (missing)']);
  expect(checkInShort(compared)).toBe(
    "2 have other files, for 1 the installer's choices aren't known, 1 couldn't be compared.",
  );
});

it('says nothing of the archives when there is nothing to compare, and only that it runs while it does', () => {
  const clean: ArchiveCheck = { ...compared, same: 0, options: [], differs: [], noArchive: 0, left: 0, failed: [] };
  const all = () => true;
  expect(lines(reportBlocks(nothing, 'Skyrim', all, all, clean)).join()).not.toContain('Archives');
  expect(checkInShort(clean)).toBe('');
  const running = lines(reportBlocks(nothing, 'Skyrim', all, all, { ...clean, left: 2 }, true)).join();
  expect(running).toContain('comparing them now');
  expect(running).not.toContain('Compare Now');
});

it("offers to take Vortex's mods out while they are in the game's folder", () => {
  expect(page({ deployed: true }).join()).toContain("Take Vortex's Mods Out");
  expect(links).toContainEqual({ to: 'vortex' });
  expect(page({}).join()).not.toContain('Vortex');
});
