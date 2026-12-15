import { describe, expect, it } from 'vitest';
import {
  buildRows,
  conflictRows,
  dropTarget,
  groupOf,
  locationRows,
  movesAnything,
  revealTop,
  shownRange,
  TypeAhead,
} from './tree';
import type { Entry, LocatedFolder, ModConflicts, Place } from './types';

const mod = (name: string): Entry => ({
  name,
  isSeparator: false,
  enabled: true,
  priority: 1,
  version: null,
  missing: false,
  parts: null,
});
const sep = (name: string): Entry => ({ ...mod(name), isSeparator: true, priority: null });

// Loose, [Core] A B, [Extras] C
const entries = [mod('Loose'), sep('Core'), mod('A'), mod('B'), sep('Extras'), mod('C')];
const shown = (rows: ReturnType<typeof buildRows>) => rows.map((r) => `${r.entry.name}:${r.depth}:${r.groupSize}`);

describe('buildRows', () => {
  it('nests mods under their separator and counts them', () => {
    expect(shown(buildRows(entries, {}, null))).toEqual([
      'Loose:0:0',
      'Core:0:2',
      'A:1:0',
      'B:1:0',
      'Extras:0:1',
      'C:1:0',
    ]);
  });

  it('leaves out folded groups but keeps their size', () => {
    expect(shown(buildRows(entries, { Core: true }, null))).toEqual(['Loose:0:0', 'Core:0:2', 'Extras:0:1', 'C:1:0']);
  });

  it('filters mods and drops the groups left empty', () => {
    expect(shown(buildRows(entries, {}, (n) => n === 'B' || n === 'Loose'))).toEqual([
      'Loose:0:0',
      'Core:0:1',
      'B:1:0',
    ]);
  });

  it("shows an open mod's parts under it, at its position", () => {
    const pack: Entry = {
      ...mod('Pack'),
      parts: {
        kind: 'modules',
        list: [{ folder: 'Main', required: true }, { folder: 'Kliff' }],
        choice: { modules: ['Main'] },
      },
    };
    const list = [sep('Core'), pack, mod('B')];
    expect(shown(buildRows(list, {}, null))).toEqual(['Core:0:2', 'Pack:1:0', 'B:1:0']);
    const open = buildRows(list, {}, null, { Pack: true });
    expect(open.map((r) => `${r.key}:${r.depth}:${r.index}`)).toEqual([
      's:Core:0:0',
      'm:Pack:1:1',
      'p:Pack/Main:2:1',
      'p:Pack/Kliff:2:1',
      'm:B:1:2',
    ]);
  });

  it('keeps positions in the load order', () => {
    expect(buildRows(entries, { Core: true }, null).map((r) => r.index)).toEqual([0, 1, 4, 5]);
  });
});

describe('dropping', () => {
  it('lands before or after a mod by its halves', () => {
    const over = { index: 3, separator: false, name: 'B' };
    expect(dropTarget(over, 0.1)).toEqual({ to: 3, into: null });
    expect(dropTarget(over, 0.6)).toEqual({ to: 4, into: null });
  });

  it("goes into a separator's group from its middle", () => {
    const over = { index: 1, separator: true, name: 'Core' };
    expect(dropTarget(over, 0.1)).toEqual({ to: 1, into: null });
    expect(dropTarget(over, 0.4)).toEqual({ to: 2, into: 'Core' });
    expect(dropTarget(over, 0.9)).toEqual({ to: 2, into: null });
  });

  it("doesn't count a drop next to itself as a move", () => {
    expect(movesAnything(2, 2)).toBe(false);
    expect(movesAnything(2, 3)).toBe(false);
    expect(movesAnything(2, 0)).toBe(true);
    expect(movesAnything(2, -1)).toBe(false);
  });

  it('finds the group a mod is in', () => {
    expect(groupOf(entries, 'B')).toBe('Core');
    expect(groupOf(entries, 'Loose')).toBeNull();
  });
});

describe('virtual rows', () => {
  it('keeps the rows in view and ten either side in the page', () => {
    expect(shownRange(0, 220, 300)).toEqual({ first: 0, last: 20 });
    expect(shownRange(2200, 220, 300)).toEqual({ first: 90, last: 120 });
    expect(shownRange(6380, 220, 300)).toEqual({ first: 280, last: 300 });
    expect(shownRange(0, 220, 0)).toEqual({ first: 0, last: 0 });
  });
  it('scrolls as little as needed to show a row', () => {
    expect(revealTop(5, 0, 220)).toBe(0);
    expect(revealTop(10, 0, 220)).toBe(22);
    expect(revealTop(2, 110, 220)).toBe(44);
  });
});

describe('type to jump', () => {
  const labels = ['Alpha', 'Beta', 'Bravo', 'Charlie'];
  it('moves on with one letter and narrows with more', () => {
    const t = new TypeAhead();
    expect(t.find('b', 0, labels, 0)).toBe(1);
    expect(t.find('b', 1, labels, 2000)).toBe(2);
    expect(t.find('r', 1, labels, 2100)).toBe(2);
    expect(t.find('x', 0, labels, 5000)).toBe(-1);
  });
});

describe('conflict rows', () => {
  const mods: ModConflicts[] = [
    { name: 'A', wins: [], loses: [{ path: 'data\\x.xml', mods: ['C'] }] },
    { name: 'C', wins: [{ path: 'x.ini', mods: ['A', 'B'] }], loses: [] },
  ];
  it('lists each mod, its groups and their files', () => {
    const rows = conflictRows(mods, {});
    expect(rows.map((r) => [r.depth, r.label, r.badge ?? r.description ?? '', r.aside ?? ''])).toEqual([
      [0, 'A', 1, ''],
      [1, 'Losing', 1, ''],
      [2, 'x.xml', 'data', 'to C'],
      [0, 'C', 1, ''],
      [1, 'Winning', 1, ''],
      [2, 'x.ini', '', 'over A, B'],
    ]);
  });
  it('leaves out what is folded', () => {
    expect(conflictRows(mods, { 'm:A': true, 'm:C/Winning': true }).map((r) => r.label)).toEqual(['A', 'C', 'Winning']);
  });
});

describe('locationRows', () => {
  const folder = (place: Place, name: string, path: string, children: LocatedFolder[] = []): LocatedFolder => ({
    place,
    name,
    path,
    missing: false,
    count: null,
    children,
  });
  const game = (id: string, downloads: string) =>
    folder({ kind: 'game', game: id }, id, `D:\\Lib\\${id}`, [
      folder({ kind: 'downloads', game: id }, 'Downloads', downloads),
      folder({ kind: 'profiles', game: id }, 'Profiles', `D:\\Lib\\${id}\\Profiles`, [
        folder({ kind: 'profile', game: id, name: 'Default' }, 'Default', `D:\\Lib\\${id}\\Profiles\\Default`),
      ]),
    ]);
  const tree = [
    folder({ kind: 'library', library: 'l' }, 'D:\\Lib', 'D:\\Lib', [
      game('A', 'E:\\Downloads'),
      game('B', 'D:\\Lib\\B\\Downloads'),
    ]),
  ];
  const labels = (folded: Record<string, boolean>, open = 'A') =>
    locationRows(tree, folded, open, (l) => l.name).rows.map((r) => r.label);

  it('starts with the open game unfolded, the others and the profiles folded', () => {
    expect(labels({})).toEqual(['D:\\Lib', 'A', 'Downloads', 'Profiles', 'B']);
    expect(labels({}, 'B')).toEqual(['D:\\Lib', 'A', 'B', 'Downloads', 'Profiles']);
  });

  it('keeps what the user folded or unfolded', () => {
    expect(labels({ 'game|A|': true })).toEqual(['D:\\Lib', 'A', 'B']);
    expect(labels({ 'profiles|A|': false })).toContain('Default');
    expect(labels({ 'library|l|': true, 'profiles|A|': false })).toEqual(['D:\\Lib']);
  });

  it('says where a folder kept elsewhere is', () => {
    const rows = locationRows(tree, { 'game|B|': false }, 'A', (l) => l.name).rows;
    expect(rows.filter((r) => r.label === 'Downloads').map((r) => r.description)).toEqual(['E:\\Downloads', undefined]);
  });
});
