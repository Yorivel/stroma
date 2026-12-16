import { describe, expect, it } from 'vitest';
import { LINKS, matcher, pieces, ranges } from './find';

const options = { matchCase: false, wholeWord: false, regex: false };

describe('find', () => {
  it('compiles queries, with the options', () => {
    expect(matcher('', options).kind).toBe('empty');
    expect(matcher('a.b', options)).toMatchObject({ kind: 'ok' });
    expect(matcher('(', { ...options, regex: true }).kind).toBe('invalid');
  });

  it('finds every match, case and words as asked', () => {
    const find = (query: string, text: string, o = options) => {
      const m = matcher(query, o);
      return m.kind === 'ok' ? ranges(text, m.regex) : [];
    };
    expect(find('man', 'Outfit Manager man')).toEqual([
      { start: 7, end: 10 },
      { start: 15, end: 18 },
    ]);
    expect(find('man', 'Outfit Manager man', { ...options, matchCase: true })).toEqual([{ start: 15, end: 18 }]);
    expect(find('man', 'Outfit Manager man', { ...options, wholeWord: true })).toEqual([{ start: 15, end: 18 }]);
    expect(find('a.c', 'abc a.c', options)).toEqual([{ start: 4, end: 7 }]);
  });

  it('splits a text into plain and matched pieces', () => {
    expect(
      pieces('Weapon Walk', [
        { start: 0, end: 1 },
        { start: 7, end: 8 },
      ]),
    ).toEqual([
      { text: 'W', match: true },
      { text: 'eapon ', match: false },
      { text: 'W', match: true },
      { text: 'alk', match: false },
    ]);
  });
});

it('finds web addresses without the punctuation after them', () => {
  const text = 'See https://a.b/c?d=1. (or http://e.f/g) not ftp://x';
  expect(ranges(text, LINKS).map((r) => text.slice(r.start, r.end))).toEqual(['https://a.b/c?d=1', 'http://e.f/g']);
});
