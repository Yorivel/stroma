import { describe, expect, it } from 'vitest';
import { byName, byPath, bytes, currentFiles, nameLines, nameProblem, plural, shortDate, shortTime } from './format';
import type { ModFile } from './types';

describe('bytes', () => {
  it('picks the largest unit that fits', () => {
    expect(bytes(500)).toBe('1 KB');
    expect(bytes(840 * 1024)).toBe('840 KB');
    expect(bytes(12.4 * 1024 ** 2)).toBe('12.4 MB');
    expect(bytes(412 * 1024 ** 3)).toBe('412.0 GB');
    expect(bytes(1.8 * 1024 ** 4)).toBe('1.8 TB');
  });
});

describe('plural', () => {
  it('adds s unless there is one', () => {
    expect([0, 1, 2].map((n) => plural(n, 'game'))).toEqual(['0 games', '1 game', '2 games']);
  });
});

describe('nameLines', () => {
  it('names ten, then how many more', () => {
    const names = Array.from({ length: 12 }, (_, i) => `m${i}`);
    expect(nameLines(names.slice(0, 10), 'mod').split('\n')).toHaveLength(10);
    expect(nameLines(names.slice(0, 11), 'mod').split('\n').at(-1)).toBe('...1 additional mod not shown');
    expect(nameLines(names, 'mod').split('\n').at(-1)).toBe('...2 additional mods not shown');
  });
});

describe('currentFiles', () => {
  it('keeps what the page still offers, main files first, newest first', () => {
    const file = (fileId: number, category: string, date: number) => ({ fileId, category, date }) as ModFile;
    const files = [
      file(1, 'OLD_VERSION', 5),
      file(2, 'OPTIONAL', 4),
      file(3, 'MAIN', 1),
      file(4, 'ARCHIVED', 9),
      file(5, 'MAIN', 2),
    ];
    expect(currentFiles(files).map((f) => f.fileId)).toEqual([5, 3, 2]);
  });
});

describe('nameProblem', () => {
  it('says what is wrong with a name', () => {
    expect(nameProblem('profile', ' ', [])?.[0]).toBe('A profile name must be provided.');
    expect(nameProblem('mod', 'a:b', [])?.[1]).toBe('a:b');
    expect(nameProblem('mod', 'a.', [])?.[0]).toBe('The name ');
    expect(nameProblem('separator', 'a: b', [], false)).toBeNull();
    expect(nameProblem('profile', ' test ', ['Test'])?.[0]).toBe('A profile ');
    expect(nameProblem('profile', 'Other', ['Test'])).toBeNull();
  });
});

describe('order', () => {
  it('counts numbers in names as numbers, letter case aside', () => {
    expect(['Mod 13', 'mod 3', 'Mod 1', 'Áb', 'Ac'].sort(byName)).toEqual(['Áb', 'Ac', 'Mod 1', 'mod 3', 'Mod 13']);
  });

  it('keeps each folder with what is in it, folders before files', () => {
    const file = (path: string) => ({ path, dir: false });
    const dir = (path: string) => ({ path, dir: true });
    const sorted = [
      file('a.txt'),
      file('b10\\x'),
      dir('b10'),
      dir('b2'),
      file('b2\\z'),
      dir('b2\\in'),
      file('b2\\in\\q'),
    ];
    expect(sorted.sort(byPath).map((f) => f.path)).toEqual([
      'b2',
      'b2\\in',
      'b2\\in\\q',
      'b2\\z',
      'b10',
      'b10\\x',
      'a.txt',
    ]);
  });
});

describe('when something was written', () => {
  const now = new Date(2026, 11, 24, 0, 30);
  const at = (day: number, hour: number) => new Date(2026, 11, day, hour, 5).getTime() / 1000;

  it('says the time today and yesterday, in calendar days, and the day before that', () => {
    expect(shortTime(at(24, 0), now)).not.toMatch(/Yesterday|2026/);
    expect(shortTime(at(23, 1), now)).toMatch(/^Yesterday .*05/);
    expect(shortTime(at(22, 23), now)).toBe(shortDate(at(22, 23)));
    expect(shortTime(at(25, 1), now)).toBe(shortDate(at(25, 1))); // (a clock that was wrong)
  });
});
