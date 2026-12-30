import { describe, expect, it } from 'vitest';
import { fileLabel, pageChange, pageGroups, pageRuns, priorities, samePage, withPages } from './pagegroups';
import { buildRows, landingAt, landingEdge, movedTogether, NO_ENTRY, nudgeTarget } from './tree';
import type { Entry } from './types';

const mod = (name: string, nexusId: number | null = null): Entry => ({ ...NO_ENTRY, name, nexusId });
const sep = (name: string): Entry => ({ ...NO_ENTRY, name, isSeparator: true });
// 0 Loose, 1 [Looks], 2-4 Suit's files, 5 Hat, 6 [More], 7 Suit's fourth, 8 Boots
const list = [
  mod('Loose', 1),
  sep('Looks'),
  mod('Suit', 9),
  mod('Suit - Black', 9),
  mod('Suit - Tweaks', 9),
  mod('Hat', 2),
  sep('More'),
  mod('Suit - Red', 9),
  mod('Boots'),
];
const names = () => undefined;
const groups = pageGroups(list, names);
const rowsOf = (isFolded = false, matches: ((e: Entry) => boolean) | null = null) =>
  withPages(buildRows(list, {}, matches), groups, () => isFolded);

describe("a page's files as a group", () => {
  it('is what lies next to each other under one separator', () => {
    expect(pageRuns(list)).toEqual([{ id: 9, first: 2, end: 5 }]);
    expect(pageRuns([mod('A', 9), sep('X'), mod('B', 9)])).toEqual([]);
    expect(pageRuns([mod('A'), mod('B')])).toEqual([]);
    const apart = pageGroups([mod('A', 9), mod('B', 9), mod('C'), mod('D', 9), mod('E', 9)], () => 'Page');
    expect(apart.map((g) => [g.key, g.name])).toEqual([
      ['n:9', 'Page'],
      ['n:9/2', 'Page'],
    ]);
  });

  it("is called as its page, or as its files' names begin", () => {
    expect(groups[0].name).toBe('Suit');
    expect(pageGroups(list, () => 'The Suit')[0].name).toBe('The Suit');
    const other = pageGroups([mod('Night', 3), mod('Day', 3)], names)[0];
    expect([other.name, fileLabel('Day', other)]).toEqual(['Night', 'Day']);
    const renamed = pageGroups([mod('Gold', 3), mod('Suit', 3), mod('Suit - Red', 3)], names)[0];
    expect([renamed.name, fileLabel('Gold', renamed)]).toEqual(['Suit', 'Gold']);
    const label = (name: string) => fileLabel(name, pageGroups(list, () => 'The Suit')[0]);
    expect([label('Suit'), label('Suit - Black')]).toEqual(['Suit', 'Black']);
  });

  it('has a row over its files, which are a level deeper, and none of them folded', () => {
    const shown = (rows: ReturnType<typeof rowsOf>) => rows.map((r) => `${r.depth} ${r.key} ${r.label ?? ''}`.trim());
    expect(shown(rowsOf()).slice(1, 7)).toEqual([
      '0 s:Looks',
      '1 n:9',
      '2 m:Suit Suit',
      '2 m:Suit - Black Black',
      '2 m:Suit - Tweaks Tweaks',
      '1 m:Hat',
    ]);
    expect(shown(rowsOf(true)).slice(1, 4)).toEqual(['0 s:Looks', '1 n:9', '1 m:Hat']);
    expect(shown(rowsOf(false, (e) => e.name === 'Suit - Black'))).toEqual([
      '0 s:Looks',
      '1 n:9',
      '2 m:Suit - Black Black',
    ]);
    const backwards = buildRows(list, {}, null, {}, (a, b) => list.indexOf(b) - list.indexOf(a));
    expect(shown(withPages(backwards, groups, () => false)).slice(1, 5)).toEqual([
      '0 s:Looks',
      '1 m:Hat',
      '1 n:9',
      '2 m:Suit - Tweaks Tweaks',
    ]);
  });

  it('says which priorities it covers', () => {
    const at = (priority: number | null) => ({ ...mod('A'), priority });
    expect([priorities([at(6), at(8), at(null)]), priorities([at(6)]), priorities([at(null)])]).toEqual([
      '6 - 8',
      '6',
      '',
    ]);
  });
});

describe('moving in and out of a group', () => {
  const says = (moving: string[], to: number) => {
    const moved = list.filter((e) => moving.includes(e.name));
    return pageChange(list, movedTogether(list, moved, to)!, moved, names);
  };
  it('says what happens to it', () => {
    expect(says(['Suit - Black'], 8)).toBe(null); // (from one group beside another file of the page)
    expect(says(['Suit - Black'], 9)).toBe('leaves Suit');
    expect(says(['Suit - Red'], 5)).toBe('joins Suit');
    expect(says(['Suit - Red'], 9)).toBe(null);
    expect(says(['Hat'], 3)).toBe('splits Suit');
    expect(says(['Hat'], 2)).toBe(null);
    expect(says(['Suit - Tweaks'], 2)).toBe(null);
    expect(says(['Suit', 'Suit - Black', 'Suit - Tweaks'], 0)).toBe(null);
  });

  const over = (key: string, fraction: number, joins: number | null, isFolded = false) => {
    const rows = rowsOf(isFolded);
    const i = rows.findIndex((r) => r.key === key);
    const { to, into } = landingAt(list, rows, i, fraction, { folded: {}, groups: false, joins });
    return [to, into, rows.filter((_, n) => landingEdge(rows, n, to)).map((r) => r.key)];
  };
  it('lands around its row, and in it only with a file of the page', () => {
    expect(over('n:9', 0.1, null)).toEqual([2, null, ['n:9']]);
    expect(over('n:9', 0.4, null)).toEqual([2, null, ['n:9']]);
    expect(over('n:9', 0.9, null, true)).toEqual([5, null, ['m:Hat']]);
    expect(over('n:9', 0.6, 9)).toEqual([5, 'n:9', ['m:Hat']]);
    expect(over('m:Suit', 0.1, null)).toEqual([2, null, ['n:9']]);
    expect(over('m:Hat', 0.1, null, true)).toEqual([5, null, ['m:Hat']]);
    expect(samePage([list[2], list[7]])).toBe(9);
    expect(samePage([list[2], list[8]])).toBe(null);
  });

  it('is stepped over whole by the keys, and left by its first and last file', () => {
    const to = (at: number[], by: -1 | 1) => nudgeTarget(list, at, by, new Set());
    expect(to([5], -1)).toBe(2);
    expect(to([3], -1)).toBe(2);
    expect(to([3], 1)).toBe(5);
    expect(to([4], 1)).toBe(6);
    expect(to([2, 3, 4], 1)).toBe(6);
    expect(nudgeTarget([mod('A'), mod('B', 9), mod('C', 9)], [0], 1, new Set())).toBe(3);
  });
});
