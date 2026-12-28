import { expect, it } from 'vitest';
import { inShort, linkOf, reportBlocks, type Imported, type ReportLink } from './importreport';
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
    mods: ['A [1]', 'B'],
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
