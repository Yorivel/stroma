import { expect, it } from 'vitest';
import type { Contest, ModConflicts } from '#lib/types.ts';
import { contradicted, togetherInWords } from './scriptstogether';

const script = (...mods: string[]) => ({ file: 'game\\player.ws', mods });
const of = (name: string, side: 'wins' | 'loses'): ModConflicts => ({
  name,
  wins: [],
  loses: [],
  overridden: false,
  [side]: [{ path: 'a', mods: ['x'] } satisfies Contest],
});

it('names two mods and counts the others', () => {
  expect(togetherInWords(script('A', 'B'))).toMatch(/^'A' and 'B' change the same script\. /);
  expect(togetherInWords(script('A', 'B', 'C', 'D'))).toMatch(/^'A', 'B' and 2 more change /);
});

it('leads to the mod that loses something, and nowhere when they agree', () => {
  expect(contradicted(script('A', 'B'), [of('A', 'wins'), of('B', 'loses')])).toBe('B');
  expect(contradicted(script('A', 'B'), [of('B', 'wins')])).toBe('B');
  expect(contradicted(script('A', 'B'), [of('C', 'loses')])).toBeUndefined();
});
