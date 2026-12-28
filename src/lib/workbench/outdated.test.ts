import { expect, test } from 'vitest';
import type { Outdated, Tool, ToolsList } from '#lib/types.ts';
import { makerOf, outdatedText } from './outdated';

const outdated = (some: Partial<Outdated>): Outdated => ({
  ...{ mod: 'Output', tool: 'BodySlide', changed: [], new: [], gone: [] },
  ...some,
});

test('the hover names what is different, and counts what is too much', () => {
  expect(outdatedText(outdated({ changed: ['Body'], new: ['Outfit'], gone: ['Old'] }))).toBe(
    [
      'It may be outdated: BodySlide made it before other mods it works with changed.',
      '  Body (changed)',
      '  Outfit (new)',
      '  Old (off or gone)',
    ].join('\n'),
  );
  const many = (count: number) => outdatedText(outdated({ new: Array.from({ length: count }, (_, i) => `M${i}`) }));
  expect(many(9).split('\n')).toHaveLength(10);
  expect(many(12).split('\n').at(-1)).toBe('  and 4 more');
});

test('the tool that makes a mod is the one that writes into it, or whose finished mod it is', () => {
  const tool = (name: string, output?: string): Tool => ({
    name,
    exe: '',
    arguments: '',
    startIn: '',
    seesMods: true,
    output,
  });
  const list: ToolsList = {
    ...{ gameExe: null, missing: [], made: [] },
    tools: [tool('LOOT'), tool('TexGen'), tool('BodySlide', 'Bodies')],
    madeInto: { LOOT: 'LOOT Output', TexGen: 'TexGen Output', BodySlide: 'Bodies' },
  };
  expect(makerOf(list, 'bodies')).toBe(2);
  expect(makerOf(list, 'TexGen Output')).toBe(1);
  expect(makerOf(list, 'Another')).toBe(-1);
});
