import { describe, expect, it } from 'vitest';
import {
  anyIgnored,
  blockAt,
  blockStarts,
  buildRows,
  centredTop,
  changedBetween,
  conflictRows,
  fileRows,
  groupEnd,
  groupOf,
  IN_GAME,
  IN_GAME_KEY,
  indexAt,
  landingAt,
  landingEdge,
  layOut,
  layOutTiles,
  lineStep,
  locationRows,
  losesByOrder,
  movedEnd,
  movedTogether,
  NO_ENTRY,
  nudgeTarget,
  ownConflictRows,
  pageStep,
  placeAt,
  revealIn,
  revealTop,
  rowAt,
  shownIn,
  shownRange,
  thereEntries,
  thereRows,
  tileAt,
  turnedBy,
  type Row,
  TypeAhead,
  withArriving,
  withoutIgnored,
} from './tree';
import type { Entry, GameMod, LocatedFolder, ModConflicts, Place } from './types';

const mod = (name: string): Entry => ({
  name,
  isSeparator: false,
  enabled: true,
  priority: 1,
  version: null,
  missing: false,
  parts: null,
});
const gameMod = (name: string, enabled = true): GameMod => ({
  ...{ name, enabled, author: null, about: null, page: null, installed: null, from: null, update: false },
  paths: [`mods\\${name}.pak`],
});
const sep = (name: string): Entry => ({ ...mod(name), isSeparator: true, priority: null });

// Loose, [Core] A B, [Extras] C
const entries = [mod('Loose'), sep('Core'), mod('A'), mod('B'), sep('Extras'), mod('C')];
const shown = (rows: ReturnType<typeof buildRows>) => rows.map((r) => `${r.entry.name}:${r.depth}:${r.group.length}`);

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
    expect(shown(buildRows(entries, {}, (e) => e.name === 'B' || e.name === 'Loose'))).toEqual([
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

  it('sorts mods inside their groups only', () => {
    const list = [mod('Z'), mod('Loose'), sep('Core'), mod('B'), mod('A'), sep('Any'), mod('C')];
    const rows = buildRows(list, {}, null, {}, (a, b) => a.name.localeCompare(b.name));
    expect(rows.map((r) => r.entry.name)).toEqual(['Loose', 'Z', 'Core', 'A', 'B', 'Any', 'C']);
    expect(rows.map((r) => r.index)).toEqual([1, 0, 2, 4, 3, 5, 6]);
  });

  it('keeps positions in the load order', () => {
    expect(buildRows(entries, { Core: true }, null).map((r) => r.index)).toEqual([0, 1, 4, 5]);
  });
});

describe("the mods in the game's folder", () => {
  const there = thereEntries([gameMod('Broom'), gameMod('Alohomora', false)]);
  it('are a group of their own, outside the load order, which folds, sorts and filters as the others', () => {
    const rows = thereRows(there, false, null, null);
    expect(rows.map((r) => [r.key, r.index, r.depth])).toEqual([
      [IN_GAME_KEY, -1, 0],
      ['m:Broom', -1, 1],
      ['m:Alohomora', -1, 1],
    ]);
    const [heading, ...others] = thereRows(there, true, null, null);
    expect([heading.group.length, others.length]).toEqual([2, 0]);
    const sorted = thereRows(there, false, null, (a, b) => a.name.localeCompare(b.name));
    expect(sorted.map((r) => r.entry.name).slice(1)).toEqual(['Alohomora', 'Broom']);
    expect(thereRows(there, false, (e) => e.enabled, null)).toHaveLength(2);
    expect(thereRows(there, false, () => false, null)).toEqual([]);
    expect(thereRows([], false, null, null)).toEqual([]);
  });
});

describe('dropping', () => {
  // Loose [Core] A B [Extras] C
  const all = buildRows(entries, {}, null);
  const land = (
    over: string | null,
    fraction: number,
    {
      rows = all,
      folded = {},
      groups = false,
    }: { rows?: Row[]; folded?: Record<string, boolean>; groups?: boolean } = {},
  ) => {
    const i = rows.findIndex((r) => r.entry.name === over);
    const { to, into, says } = landingAt(entries, rows, i, fraction, { folded, groups });
    return [to, into, says];
  };

  it('lands before or after a mod by its halves, and past the last row at the end', () => {
    expect(land('B', 0.1)).toEqual([3, null, 'below A']);
    expect(land('B', 0.6)).toEqual([4, null, 'below B']);
    expect(land('Loose', 0.1)).toEqual([0, null, 'above Loose']);
    expect(land(null, 0)).toEqual([6, null, 'below C']);
  });

  it("goes above all others from over the mods in the game's folder", () => {
    const there = thereRows(thereEntries([gameMod('Broom')]), false, null, null);
    const rows = [...there, ...all];
    for (const over of [IN_GAME.name, 'Broom']) expect(land(over, 0.9, { rows })).toEqual([0, null, 'above Loose']);
    expect(landingEdge(rows, 2, 0)).toBe('before');
    expect(landingAt([], there, 1, 0.9, { folded: {}, groups: false }).to).toBe(0);
  });

  it("goes into a separator's group from its middle", () => {
    expect(land('Core', 0.1)).toEqual([1, null, 'below Loose']);
    expect(land('Core', 0.4)).toEqual([2, 's:Core', 'into Core']);
    expect(land('Core', 0.9)).toEqual([2, null, 'below Core']);
  });

  it('means one place by one line, whatever a filter or a folded group hides there', () => {
    const filtered = buildRows(entries, {}, (e) => ['A', 'C'].includes(e.name)); // [Core] A [Extras] C
    expect(land('A', 0.9, { rows: filtered })).toEqual([3, null, 'below A']);
    expect(land('Extras', 0.1, { rows: filtered })).toEqual([3, null, 'below A']);
    expect(land('Core', 0.1, { rows: filtered })).toEqual([1, null, 'above Core']);
    const folded = { Core: true };
    const rows = buildRows(entries, folded, null); // Loose [Core] [Extras] C
    expect(land('Core', 0.9, { rows, folded })).toEqual([4, null, 'below Core']);
    expect(land('Extras', 0.1, { rows, folded })).toEqual([4, null, 'below Core']);
  });

  it("lands a separator with its mods only at a group's edge", () => {
    const groups = true;
    expect(land('Extras', 0.2, { groups })).toEqual([4, null, 'below Core']);
    expect(land('Extras', 0.7, { groups })).toEqual([6, null, 'below Extras']);
    expect(land('A', 0.1, { groups })).toEqual([4, null, 'below Core']);
    expect(land('Loose', 0.9, { groups })).toEqual([1, null, 'above the first separator']);
    expect(land(null, 0, { groups })).toEqual([6, null, 'below Extras']);
    expect(movedEnd(entries, 1)).toBe(4);
    expect(movedEnd(entries, 2)).toBe(3);
  });

  it('moves several together in their order, and knows when nothing would move', () => {
    const [loose, core, a, b, extras, c] = entries;
    const moved = (moving: Entry[], to: number) =>
      movedTogether(entries, moving, to)
        ?.map((e) => e.name)
        .join(' ') ?? null;
    expect(moved([c, a], 1)).toBe('Loose A C Core B Extras');
    expect(moved([core, a], 6)).toBe('Loose Extras C Core A B');
    expect(moved([extras], 1)).toBe('Loose Extras C Core A B');
    for (const to of [2, 3, 4]) expect(moved([a, b], to)).toBeNull();
    for (const to of [1, 2, 3, 4]) expect(moved([core], to)).toBeNull();
    expect(moved([loose, a], 1)).toBe('Loose A Core B Extras C');
  });

  it('go past mods that are hidden, to the next one that shows', () => {
    // Sep, A, h (hidden), B, i (hidden)
    const separator = (name: string): Entry => ({ ...mod(name), isSeparator: true });
    const list = [separator('Sep'), mod('A'), mod('h'), mod('B'), mod('i')];
    const hides = (e: Entry) => e.name === e.name.toLowerCase();
    const to = (at: number, by: -1 | 1) => nudgeTarget(list, [at], by, new Set(), hides);
    expect([to(3, -1), to(1, 1), to(3, 1), to(1, -1)]).toEqual([1, 4, null, 0]);
    const rows = buildRows(list, {}, null, {}, null, hides);
    expect(rows.map((r) => [r.entry.name, r.index])).toEqual([
      ['Sep', 0],
      ['A', 1],
      ['B', 3],
    ]);
    expect(rows[0].hidden).toBe(2);
    // (a separator with only hidden ones stays: mods can be dropped there)
    expect(buildRows([separator('Off'), mod('h')], {}, null, {}, null, hides)).toHaveLength(1);
  });
  it('moves by key one row on as the list shows it: a separator over whole groups, a mod over folded ones', () => {
    const to = (at: number[], by: -1 | 1, ...folded: string[]) => nudgeTarget(entries, at, by, new Set(folded));
    expect([to([2], 1), to([3], 1), to([5], 1)]).toEqual([4, 5, null]); // (A below B, B into Extras, C is last)
    expect([to([3], -1), to([2], -1), to([0], -1)]).toEqual([2, 1, null]);
    expect([to([1], 1), to([4], 1), to([4], -1), to([1], -1)]).toEqual([6, null, 1, null]);
    expect([to([0], 1, 'Core'), to([0], 1, 'Core', 'Extras')]).toEqual([5, null]); // Loose: into Extras, or nowhere
    expect(to([5], -1, 'Core')).toBe(1); // C: above Core's group, not into it
    expect(to([2, 3], 1)).toBe(5);
  });

  it('finds where a group ends', () => {
    expect(groupEnd(entries, null)).toBe(1);
    expect(groupEnd(entries, 'Core')).toBe(4);
    expect(groupEnd(entries, 'Extras')).toBe(6);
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
  it('shows none of a list scrolled past, without growing its spacer', () => {
    // (one of several lists in a scroller: the Downloads view's sections; the first row is never past the last)
    expect(shownRange(1000, 220, 5)).toEqual({ first: 5, last: 5 });
    expect(shownRange(-500, 220, 5)).toEqual({ first: 0, last: 0 });
  });
  it('scrolls as little as needed to show a row', () => {
    expect(revealTop(5, 0, 220)).toBe(0);
    expect(revealTop(10, 0, 220)).toBe(22);
    expect(revealTop(2, 110, 220)).toBe(44);
    // (24 px rows, the first under a sticky one)
    expect(revealTop(5, 110, 220, 24, 24)).toBe(96);
    // (shown from elsewhere: in the middle, unless it is in view)
    expect(centredTop(5, 0, 220)).toBe(0);
    expect(centredTop(20, 0, 220)).toBe(341);
    expect(centredTop(1, 220, 220)).toBe(0);
  });
});

describe('rows in blocks', () => {
  // (three groups of 3, 1 and 20 rows, each with 4 px around its rows, 8 px apart)
  const layout = layOut([0, 3, 4], Array(24).fill(24), { pad: 4, gap: 8 });

  it('stands each row in its block, with room between the blocks', () => {
    expect(layout.tops.slice(0, 5)).toEqual([4, 28, 52, 92, 132]);
    expect(layout.blocks).toEqual([
      { first: 0, last: 3, top: 0, bottom: 80 },
      { first: 3, last: 4, top: 88, bottom: 120 },
      { first: 4, last: 24, top: 128, bottom: 616 },
    ]);
    expect(layout.height).toBe(616);
    expect(layOut([], [], { pad: 4, gap: 8 }).height).toBe(0);
  });
  it('stands rows as a plain list does without room around them', () => {
    const plain = layOut([0], Array(300).fill(22), { pad: 0, gap: 0 });
    expect(shownIn(plain, 2200, 219)).toEqual(shownRange(2200, 219, 300));
    expect(revealIn(plain, 10, 0, 220)).toBe(revealTop(10, 0, 220));
  });
  it('gives each row its own height', () => {
    const mixed = layOut([0, 3], [24, 30, 30, 24, 30], { pad: 4, gap: 8 });
    expect([mixed.tops, mixed.height]).toEqual([[4, 28, 58, 104, 128], 162]);
    expect(revealIn(mixed, 1, 0, 40)).toBe(18);
  });
  it('finds the row and the block at a height, between two the one above', () => {
    expect([0, 4, 27, 28, 85, 91, 92, 9999].map((y) => rowAt(layout, y))).toEqual([-1, 0, 0, 1, 2, 2, 3, 23]);
    expect([0, 84, 88, 700].map((y) => blockAt(layout, y)?.first)).toEqual([0, 0, 3, 4]);
    expect(blockAt(layout, -1)).toBeUndefined();
  });
  it('keeps the rows in view in the page, none of an empty list', () => {
    expect(shownIn(layout, 0, 100)).toEqual({ first: 0, last: 14 });
    expect(shownIn(layout, 516, 100)).toEqual({ first: 10, last: 24 });
    expect(shownIn(layOut([], [], { pad: 4, gap: 8 }), 0, 100)).toEqual({ first: 0, last: 0 });
  });
  it("shows a block's first and last row with its edge, another under the sticky one", () => {
    expect(revealIn(layout, 0, 50, 100)).toBe(0);
    expect(revealIn(layout, 23, 0, 100)).toBe(516);
    expect(revealIn(layout, 5, 200, 100, 28)).toBe(128);
  });
  it('begins one with a separator, with what is in no group, and with Game Output', () => {
    const row = (name: string, depth: number, isSeparator = false) => ({
      ...{ entry: { ...NO_ENTRY, name, isSeparator }, key: name, index: 0, depth, group: [] },
    });
    const rows = [row('there', 0, true), row('a', 1), row('b', 0), row('part', 1), row('c', 0), row('S', 0, true)];
    expect(blockStarts([...rows, row('d', 1), row('o:', 0)], 'o:')).toEqual([0, 2, 5, 7]);
    expect(blockStarts([row('a', 0), row('o:', 0)], 'o:')).toEqual([0, 1]);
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
    { name: 'A', wins: [], loses: [{ path: 'data\\x.xml', mods: ['C'] }], overridden: false },
    { name: 'C', wins: [{ path: 'x.ini', mods: ['A', 'B'] }], loses: [], overridden: false },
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
  it('names the files inside archives, and counts those without a name', () => {
    const path = 'archive\\a.archive';
    const loses = [
      { path, inside: { name: 'base\\cat.mesh', files: 1 }, mods: ['B'] },
      { path, inside: { name: null, files: 102 }, mods: ['C'] },
      { path: 'x.ini', mods: ['D'] },
    ];
    const rows = conflictRows([{ name: 'A', wins: [], loses, overridden: false }], {});
    expect(rows.map((r) => [r.label, r.badge ?? r.description, r.others])).toEqual([
      ['A', 104, undefined],
      ['Losing', 104, undefined],
      ['cat.mesh', 'base', ['B']],
      ['102 files', 'inside a.archive', ['C']],
      ['x.ini', undefined, ['D']],
    ]);
  });
  it('hides ignored conflicts, and marks them when they show', () => {
    const contest = (path: string, mods: string[], ignored?: string[]) => ({ path, mods, ignored });
    const all: ModConflicts[] = [
      { name: 'A', wins: [], loses: [contest('readme.txt', ['C'], ['C'])], overridden: true },
      { name: 'B', wins: [], loses: [contest('readme.txt', ['C']), contest('x.ini', ['C'])], overridden: false },
      {
        name: 'C',
        wins: [contest('readme.txt', ['A', 'B'], ['A']), contest('x.ini', ['B'])],
        loses: [],
        overridden: false,
      },
    ];
    expect(anyIgnored(all)).toBe(true);
    const shown = withoutIgnored(all);
    expect(shown.map((m) => m.name)).toEqual(['B', 'C']);
    expect(shown[1].wins.map((c) => c.mods)).toEqual([['B'], ['B']]);
    const files = conflictRows(all, {}).filter((r) => r.depth === 2);
    expect(files.map((r) => [r.mod, r.conflict?.file, r.conflict?.ignored, r.dim])).toEqual([
      ['A', 'readme.txt', true, true],
      ['B', 'readme.txt', false, false],
      ['B', 'x.ini', false, false],
      ['C', 'readme.txt', false, false],
      ['C', 'x.ini', false, false],
    ]);
    expect(withoutIgnored(shown)).toBe(shown);
  });
  it('names a mod that loses by the order of the list, and none where something else decides (#125)', () => {
    const loser = (loses: ModConflicts['loses'], name = 'A') =>
      losesByOrder([{ name, wins: [], loses, overridden: false }], 'Game Output');
    const lost = { path: 'x.ini', mods: ['B'] };
    expect(loser([lost])).toBe('A');
    expect(loser([{ ...lost, decided: { by: 'list' } }])).toBe('A');
    expect(loser([])).toBeUndefined();
    expect(loser([{ ...lost, merged: true }])).toBeUndefined();
    expect(loser([{ ...lost, decided: { by: 'rule', rule: { winner: 'B', loser: 'A' } } }])).toBeUndefined();
    expect(loser([{ ...lost, decided: { by: 'loose' } }])).toBeUndefined();
    expect(loser([{ ...lost, mods: ['Game Output'] }])).toBeUndefined(); // (what the game wrote is in no list)
    expect(loser([lost], 'Game Output')).toBeUndefined();
  });
  it('tells a packed file by its path inside, and offers no ignoring of those without one', () => {
    const inside = (name: string | null) => ({ path: 'a.archive', inside: { name, files: 1 }, mods: ['B'] });
    const loses = [inside('base\\cat.mesh'), inside(null)];
    const rows = conflictRows([{ name: 'A', wins: [], loses, overridden: false }], {}).slice(2);
    expect(rows.map((r) => r.conflict?.file)).toEqual(['base\\cat.mesh', undefined]);
  });
  it('says which plugin has to load later for an archive to win', () => {
    const file = { path: 'Data\\a.bsa', inside: { name: 'Data\\cat.nif', files: 1 }, mods: ['B'] };
    const plugins = { by: 'plugins' as const, own: 'a.esp', winner: 'b.esp' };
    const loses = [
      { ...file, decided: plugins },
      { ...file, decided: { ...plugins, cannot: 'b.esp needs a.esp' } },
      { ...file, decided: { by: 'loose' as const } },
    ];
    const rows = conflictRows([{ name: 'A', wins: [], loses, overridden: false }], {});
    expect(rows.slice(2).map((r) => r.loadAfter?.winner)).toEqual(['b.esp', 'b.esp', undefined]);
    expect(rows.slice(2).map((r) => r.title?.split('\n')[2])).toEqual([
      'b.esp loads after a.esp',
      "b.esp loads after a.esp, which can't be changed: b.esp needs a.esp",
      "B has it outside an archive, and the game takes that before any archive's",
    ]);
  });
  it('names the rule a file is lost by, where moving the mod would not help', () => {
    const rule = { winner: 'B', loser: 'A', folder: 'Data' };
    const loses = [{ path: 'Data\\a.dds', mods: ['B'], decided: { by: 'rule' as const, rule } }];
    const lost = conflictRows([{ name: 'A', wins: [], loses, overridden: false }], {})[2];
    expect([lost.losesTo, lost.loadAfter]).toEqual([undefined, undefined]);
    expect(lost.title).toContain("By your rule: 'B' wins over 'A' (Data)");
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

describe('fileRows', () => {
  const file = (path: string, hidden = false, dir = false) => ({ path, dir, hidden, size: 2048 });
  const files = [
    file('a.txt'),
    file('data', false, true),
    file('data\\b.xml'),
    file('data\\b.xml.stromahidden', true),
    file('off.mohidden', true, true),
    file('off.mohidden\\c.txt'),
  ];
  const rows = (folded = {}, hides = true) => fileRows(files, folded, hides);

  it('puts folders first, names hidden files without their ending and dims them', () => {
    expect(rows().map((r) => `${r.depth} ${r.label}${r.dim ? ' dim' : ''}`)).toEqual([
      '0 data',
      '1 b.xml',
      '1 b.xml dim',
      '0 off dim',
      '1 c.txt dim',
      '0 a.txt',
    ]);
    expect(new Set(rows().map((r) => r.key)).size).toBe(6);
  });
  it('gives an eye to what can be hidden or shown by itself', () => {
    expect(rows().map((r) => r.action?.icon)).toEqual(['eye', 'eye', 'eye-closed', 'eye-closed', undefined, 'eye']);
    expect(rows({}, false).some((r) => r.action)).toBe(false);
  });
  it('leaves out what a folded folder holds', () => {
    expect(rows({ data: true, off: true }).map((r) => r.label)).toEqual(['data', 'off', 'a.txt']);
  });
  it('names the mods a file of Game Output wins over', () => {
    const over = new Map([['data\\b.xml', ['A', 'B']]]);
    expect(fileRows(files, {}, false, over)[1].description).toBe('over A, B');
  });
});

describe('ownConflictRows', () => {
  it('has the groups at the top', () => {
    const own = { name: 'A', wins: [{ path: 'x\\y', mods: ['B'] }], loses: [], overridden: false };
    expect(ownConflictRows(own, {}).map((r) => `${r.depth} ${r.label}`)).toEqual(['0 Winning', '1 y']);
  });
});

describe('landingEdge', () => {
  const edges = (indexes: number[], to: number) =>
    indexes.map((_, i) =>
      landingEdge(
        indexes.map((index) => ({ index })),
        i,
        to,
      ),
    );
  it('draws one line, the end of the list above Game Output', () => {
    expect(edges([0, 1, 2, -1], 1)).toEqual([null, 'before', null, null]);
    expect(edges([0, 1, 2, -1], 3)).toEqual([null, null, 'after', null]);
    expect(edges([0, 3, -1], 2)).toEqual(['after', null, null]);
    expect(edges([0, 1], 2)).toEqual([null, 'after']);
    expect(edges([0, 1], -1)).toEqual([null, null]);
  });
  it("leaves a mod's parts out", () => {
    const rows = [{ index: 0 }, { index: 1 }, { index: 1, part: {} }];
    expect(rows.map((_, i) => landingEdge(rows, i, 1))).toEqual([null, 'before', null]);
    expect(rows.map((_, i) => landingEdge(rows, i, 2))).toEqual([null, null, 'after']);
  });
});

describe('a place for something new', () => {
  const list = [mod('A'), sep('X'), mod('B'), mod('C'), sep('Y'), mod('D')];
  it('is found again by its neighbours, or at the end of its group', () => {
    const place = placeAt(list, 3);
    expect(place).toEqual({ above: { name: 'C', separator: false }, group: 'X' });
    expect(indexAt(list, place)).toBe(3);
    const later = list.filter((e) => e.name !== 'C');
    expect(indexAt(later, place)).toBe(3); // (above Y)
    expect(indexAt([mod('D')], place)).toBe(1);
    expect(placeAt(list, 6)).toEqual({ above: null, group: 'Y' });
    expect(indexAt(list, placeAt(list, 6))).toBe(6);
  });
  it('has a row for what is on its way, unless its group is folded', () => {
    const rows = (folded: Record<string, boolean>) => {
      const arriving = [{ key: '1', name: 'New', place: placeAt(list, 3), detail: '' }];
      return withArriving(buildRows(list, folded, null, {}), list, folded, arriving).map((r) => `${r.depth} ${r.key}`);
    };
    expect(rows({})).toEqual(['0 m:A', '0 s:X', '1 m:B', '1 a:1', '1 m:C', '0 s:Y', '1 m:D']);
    expect(rows({ X: true })).toEqual(['0 m:A', '0 s:X', '0 s:Y', '1 m:D']);
  });
});

describe('changedBetween', () => {
  const names = (before: Entry[], after: Entry[]) => changedBetween(before, after).map((e) => e.name);
  const [a, b, c, d] = ['A', 'B', 'C', 'D'].map(mod);
  it('names what an undo changed', () => {
    expect(names([a, b, c, d], [d, a, b, c])).toEqual(['D']);
    expect(names([a, b, c, d], [a, c, d, b])).toEqual(['B']);
    expect(names([a, b, c, d], [c, d, a, b])).toEqual(['C', 'D']);
    // (picked apart, dragged together above others, and back)
    const [x, y, z] = ['X', 'Y', 'Z'].map(mod);
    expect(names([b, d, x, y, z, a, c], [x, y, z, a, b, c, d])).toEqual(['B', 'D']);
    expect(names([x, y, z, a, b, c, d], [b, d, x, y, z, a, c])).toEqual(['B', 'D']);
    expect(names([a, b], [a, b])).toEqual([]);
    expect(names([a, b], [a, { ...b, enabled: false }])).toEqual(['B']);
    expect(names([a, b], [a, sep('X'), b])).toEqual(['X']);
    expect(names([a, sep('X'), b], [a, b])).toEqual([]);
  });
});

describe('a conflict over a name', () => {
  it('names the file without its folder, and says where the others have it', () => {
    const contest = (path: string, other: string, at: string) => ({ path, mods: [other], elsewhere: [[other, at]] });
    const [one, two] = ['Data\\Override\\a.dds', 'Data\\z_pack\\a.dds'];
    const mods = [
      { name: 'Model', wins: [], loses: [contest(one, 'Pack', two)], overridden: true },
      { name: 'Pack', wins: [contest(two, 'Model', one)], loses: [], overridden: false },
    ] as unknown as ModConflicts[];
    const [lost, won] = conflictRows(mods, {}).filter((r) => r.depth === 2);
    expect([lost.conflict?.file, won.conflict?.file]).toEqual(['a.dds', 'a.dds']);
    expect([lost.shownAt, won.shownAt]).toEqual([two, undefined]);
    expect(lost.title).toContain(`Pack: ${two}`);
    expect(lost.losesTo).toBe('Pack');
  });
});

describe('a file that is merged', () => {
  it('says how much of the losing mod is used all the same', () => {
    const values = [{ at: 'line 4', gets: 'a', instead: 'b' }];
    const contest = (other: string, used?: number) => ({ path: 'a.ws', mods: [other], merged: true, values, used });
    const title = (wins: ReturnType<typeof contest>[], loses: ReturnType<typeof contest>[]) =>
      conflictRows([{ name: 'Its', wins, loses, overridden: false }], {})[2].title;
    expect(title([], [contest('Other', 3)])).toContain('\n3 other changes of this mod to it are used');
    expect(title([contest('Other', 1)], [])).toContain("\n1 other change of 'Other' to it is used");
    expect(title([], [contest('Other', 0)])).not.toContain('used');
  });
});

describe('what decides a lost packed file', () => {
  const lost = (by: 'list' | 'there') => {
    const contest = { path: 'a.pak', inside: { name: 'x\\hat', files: 1 }, mods: ['Hats'], decided: { by } };
    return conflictRows([{ name: 'Its', wins: [], loses: [contest], overridden: false }], {})[2];
  };
  it('is the list, which a move changes, or the game where the mod lies in its folder', () => {
    expect([lost('list').losesTo, lost('there').losesTo]).toEqual(['Hats', undefined]);
    expect(lost('list').title).toContain('Hats is further down the mod list');
    expect(lost('there').title).toContain("in the game's own folder");
  });
});

describe('turnedBy', () => {
  it('names the mods that win over others once the list is in another order', () => {
    const [a, b, c] = ['A', 'B', 'C'].map((name) => mod(name));
    const lost = (path: string, to: string, more: object = {}) => ({ path, mods: [to], ...more });
    const conflicts = [
      {
        name: 'A',
        wins: [],
        loses: [lost('x', 'C'), lost('y', 'C'), lost('z', 'B'), lost('r', 'C', { decided: { by: 'there' } })],
        overridden: false,
      },
      { name: 'C', wins: [lost('x', 'A')], loses: [], overridden: false },
    ] as ModConflicts[];
    expect(turnedBy([a, b, c], [b, c, a], conflicts)).toEqual([
      { winner: 'A', loser: 'C', files: 2 },
      { winner: 'A', loser: 'B', files: 1 },
    ]);
    expect(turnedBy([a, b, c], [b, a, c], conflicts)).toEqual([{ winner: 'A', loser: 'B', files: 1 }]);
    expect(turnedBy([a, b, c], [a, c, b], conflicts)).toEqual([]);
  });
});

describe('tiles', () => {
  // (a separator with 5 tiles, one folded, one with a tile; 3 side by side, 168 px wide and 95 + 48 tall)
  const layout = layOutTiles([0, 6, 7], [false, true, true, true, true, true, false, false, true], {
    left: 10,
    width: 520,
    pad: 4,
    gap: 8,
  });

  it('fills lines under each separator', () => {
    expect(layout.columns).toBe(3);
    expect(layout.tops).toEqual([4, 32, 32, 32, 183, 183, 346, 386, 414]);
    expect(layout.lefts).toEqual([10, 10, 186, 362, 10, 186, 10, 10, 10]);
    expect([layout.widths[0], layout.widths[1], layout.heights[1]]).toEqual([520, 168, 143]);
    expect(layout.blocks.map((b) => [b.top, b.bottom])).toEqual([
      [0, 334],
      [342, 374],
      [382, 565],
    ]);
    expect(layOutTiles([0], [true], { left: 0, width: 90, pad: 0, gap: 0 }).widths).toEqual([90]);
  });
  it('goes up and down by lines, keeping its place in them', () => {
    const down = (at: number, x: number) => lineStep(layout, at, 1, x);
    expect([down(3, 370), down(5, 370), down(6, 370), down(7, 370), down(8, 370)]).toEqual([5, 6, 7, 8, 8]);
    expect([lineStep(layout, 6, -1, 190), lineStep(layout, 5, -1, 190), lineStep(layout, 0, -1, 0)]).toEqual([5, 2, 0]);
  });
  it('goes a page on, at least one line', () => {
    expect([
      pageStep(layout, 1, 1, 10, 330),
      pageStep(layout, 1, 1, 10, 50),
      pageStep(layout, 8, -1, 10, 9999),
    ]).toEqual([4, 4, 0]);
  });
  it('finds the tile at a place, also beside one', () => {
    expect([tileAt(layout, 200, 50), tileAt(layout, 182, 50), tileAt(layout, 500, 200), tileAt(layout, 5, 10)]).toEqual(
      [2, 1, 5, 0],
    );
  });
});
