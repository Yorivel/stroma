import { expect, it } from 'vitest';
import { crashText } from './crash.ts';

const of = (ofMod: string) => ({ file: `${ofMod}.dll`, ofMod });

it('names the mod a game crashed in, and blames none that only was at work', () => {
  const say = (inside: string | null, near: string[]) =>
    crashText('Alba', { path: 'c.log', inside: inside === null ? null : of(inside), near: near.map(of) });
  expect(say('A', ['B'])).toMatchObject({
    message: "Alba crashed in A.dll, a file of the mod 'A'.",
    mods: ['A'],
  });
  expect(say(null, ['B', 'C', 'B', 'D', 'E'])).toMatchObject({
    message: "Alba crashed. Its crash log names 'B', 'C', 'D' and 1 more.",
    hint: "They were at work at that moment, which doesn't make them the cause.",
    mods: ['B', 'C', 'D', 'E'],
  });
  expect(say(null, ['B']).hint).toBe("It was at work at that moment, which doesn't make it the cause.");
  expect(say(null, [])).toEqual({
    message: 'Alba crashed. Its crash log names none of your mods.',
    hint: '',
    mods: [],
  });
});
