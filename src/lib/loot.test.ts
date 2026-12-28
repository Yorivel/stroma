import { describe, expect, it } from 'vitest';
import { inShort, linkOf, lootBlocks, toDo, type LootAdvice } from './loot';
import { plainText, type Block } from './markdown';

const none: LootAdvice = { general: [], plugins: [], since: null, failed: null };
const advice: LootAdvice = {
  ...none,
  general: [{ kind: 'say', text: 'Read the **guide**.' }],
  plugins: [
    ['note.esp', [{ kind: 'say', text: 'Has options.' }]],
    [
      'dirty.esp',
      [
        { kind: 'warn', text: 'Clean it with [SSEEdit](https://example.com).' },
        { kind: 'say', text: 'A note.' },
      ],
    ],
  ],
};
/** The page as lines. */
const lines = (blocks: Block[]) =>
  blocks.flatMap((b) =>
    b.kind === 'list'
      ? b.items.map((i) => `- ${plainText(i.text)}`)
      : b.kind === 'heading' || b.kind === 'paragraph'
        ? [plainText(b.text)]
        : [b.kind],
  );

describe("LOOT's messages", () => {
  it('counts the plugins that need a look, else the messages', () => {
    expect(inShort(advice)).toBe('LOOT: 1 plugin needs a look');
    expect(inShort({ ...advice, plugins: advice.plugins.slice(0, 1) })).toBe('LOOT: 2 messages');
    expect(inShort(none)).toBe(null);
  });

  it('gives what asks for something to be done as plain text', () => {
    expect(toDo(advice.plugins[1][1])).toEqual(['Clean it with SSEEdit.']);
    expect(toDo()).toEqual([]);
  });

  it('shows the plugins that need a look first, with their mods', () => {
    const blocks = lootBlocks(advice, 'Default', (name) => (name === 'dirty.esp' ? 'A Mod' : null));
    expect(lines(blocks).slice(1)).toEqual([
      'Needs a Look',
      'dirty.esp of A Mod',
      '- Warning: Clean it with SSEEdit.',
      '- A note.',
      'For All Plugins',
      '- Read the guide.',
      'Good to Know',
      'note.esp',
      '- Has options.',
    ]);
    const heading = blocks.find((b) => b.kind === 'heading' && b.level === 3) as Extract<Block, { kind: 'heading' }>;
    const links = heading.text.flatMap((run) => (run.kind === 'page' ? [linkOf(run.href)] : []));
    expect(links).toEqual([
      { to: 'plugin', name: 'dirty.esp' },
      { to: 'mod', name: 'A Mod' },
    ]);
  });

  it('says when there is nothing, a newer list is asked for, or none could be fetched', () => {
    expect(lines(lootBlocks(none, 'P', () => null)).at(-1)).toBe('It has nothing to say of them.');
    expect(lines(lootBlocks(none, 'P', () => null, true))[0]).toContain('Checking for a newer one...');
    expect(lootBlocks({ ...none, failed: 'offline' }, 'P', () => null)[1].kind).toBe('hint');
  });
});
