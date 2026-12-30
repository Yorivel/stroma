import { describe, expect, it } from 'vitest';
import {
  BY_PRIORITY,
  compareMods,
  DEFAULT_COLUMNS,
  gridOf,
  inLoadOrder,
  fittingColumns,
  moveColumn,
  reorderColumns,
  passes,
  resizeColumns,
  shownColumns,
  sortBy,
  standing,
  standings,
  toggleColumn,
  toggleFilter,
  warns,
  type ColumnId,
  type Flags,
} from './modcolumns';
import {
  askText,
  openAsks,
  requirementActions,
  unmet,
  type Ask,
  type Entry,
  type ModConflicts,
  type Requirement,
} from './types';

const mod = (name: string, more: Partial<Entry> = {}): Entry => ({
  name,
  isSeparator: false,
  enabled: true,
  priority: 1,
  version: null,
  missing: false,
  parts: null,
  ...more,
});
const none: Flags = { broken: false, check: false, tracked: false, endorsed: false };

it('a mod that does not fit the game has the warning flag, and a filter of its own', () => {
  const unfit: Flags = { ...none, unfit: ['a.dll is made for 1.6.1170'] };
  expect([warns(none), warns(unfit)]).toEqual([false, true]);
  expect(passes(mod('A'), unfit, ['unfit'])).toBe(true);
  expect(passes(mod('A'), none, ['unfit'])).toBe(false);
});

describe('columns', () => {
  it('start with the ones shown by default and forget unknown ones', () => {
    expect(shownColumns(DEFAULT_COLUMNS.columns)).toEqual(['flags', 'notes', 'version', 'priority']);
    expect(shownColumns(['size', 'gone', 'size', 'flags'])).toEqual(['size', 'flags']);
  });

  it('show again where they stand by default', () => {
    expect(toggleColumn(['flags', 'priority'], 'version')).toEqual(['flags', 'version', 'priority']);
    expect(toggleColumn(['flags', 'priority'], 'size')).toEqual(['flags', 'priority', 'size']);
    expect(toggleColumn(['flags', 'priority'], 'flags')).toEqual(['priority']);
  });

  it('move before another or to the end', () => {
    expect(moveColumn(['flags', 'version', 'priority'], 'priority', 0)).toEqual(['priority', 'flags', 'version']);
    expect(moveColumn(['flags', 'version', 'priority'], 'flags', 3)).toEqual(['version', 'priority', 'flags']);
    expect(moveColumn(['flags', 'version', 'priority'], 'version', 2)).toEqual(['flags', 'version', 'priority']);
  });

  it('trade width with their neighbour only, down to the narrowest', () => {
    const widths = { name: 300, version: 100, priority: 100 };
    expect(resizeColumns(['version', 'priority'], widths, 'name', 20, 500)).toEqual({
      name: 320,
      version: 80,
      priority: 100,
    });
    expect(resizeColumns(['version', 'priority'], widths, 'name', 400, 500).version).toBe(50);
    expect(resizeColumns(['version', 'priority'], widths, 'version', -400, 500).version).toBe(50);
    expect(gridOf(['version'], widths)).toBe('62px minmax(140px, 300fr) minmax(0, 100fr)');
  });

  it('never crop the flags', () => {
    const widths = { name: 300, flags: 200 };
    expect(resizeColumns(['flags'], widths, 'name', 400, 500)).toEqual({ name: 370, flags: 130 });
    expect(gridOf(['flags'], widths)).toBe('62px minmax(140px, 300fr) minmax(130px, 200fr)');
    // (rows that stand in: the name gives up that room, so they stay in a narrow list)
    expect(gridOf(['flags'], widths, 12)).toBe('62px minmax(128px, 300fr) minmax(130px, 200fr)');
  });
});

describe('sorting', () => {
  const sorted = (mods: Entry[], sort = BY_PRIORITY, flags: (e: Entry) => Flags = () => none, sizes = {}) =>
    [...mods].sort(compareMods(sort, flags, sizes)).map((m) => m.name);

  it('turns around on a second click', () => {
    const once = sortBy(BY_PRIORITY, 'name');
    expect(once).toEqual({ by: 'name', descending: false });
    expect(sortBy(once, 'name')).toEqual({ by: 'name', descending: true });
    expect(inLoadOrder(sortBy(once, 'priority'))).toBe(true);
    expect(inLoadOrder({ by: 'priority', descending: true })).toBe(false);
  });

  it('puts versions in number order and mods without one last either way', () => {
    const mods = [mod('a', { version: '1.10' }), mod('b'), mod('c', { version: '1.9' })];
    expect(sorted(mods, { by: 'version', descending: false })).toEqual(['c', 'a', 'b']);
    expect(sorted(mods, { by: 'version', descending: true })).toEqual(['a', 'c', 'b']);
  });

  it('puts updates before checks, and enabled mods first', () => {
    const flags: Record<string, Flags> = {
      a: none,
      b: { ...none, check: true, tracked: true },
      c: { ...none, update: '2.0' },
    };
    expect(sorted([mod('a'), mod('b'), mod('c')], { by: 'flags', descending: false }, (e) => flags[e.name])).toEqual([
      'c',
      'b',
      'a',
    ]);
    expect(sorted([mod('a', { enabled: false }), mod('b')], { by: 'on', descending: false })).toEqual(['b', 'a']);
  });

  it('puts mods with notes first', () => {
    const mods = [mod('a'), mod('b', { notes: 'x' }), mod('c')];
    expect(sorted(mods, { by: 'notes', descending: false })).toEqual(['b', 'a', 'c']);
    expect(mods.filter((m) => passes(m, none, ['has-notes'])).map((m) => m.name)).toEqual(['b']);
  });

  it('sorts by size, a mod not measured yet last', () => {
    expect(
      sorted([mod('a'), mod('b'), mod('c')], { by: 'size', descending: true }, undefined, { a: 5, c: 90 }),
    ).toEqual(['c', 'a', 'b']);
  });
});

describe('filters', () => {
  it('replace their opposite, and Tracked, Not Installed stands alone', () => {
    expect(toggleFilter(['update', 'enabled'], 'disabled')).toEqual(['update', 'disabled']);
    expect(toggleFilter(['update', 'enabled'], 'not-installed')).toEqual(['not-installed']);
    expect(toggleFilter(['not-installed'], 'tracked')).toEqual(['tracked']);
    expect(toggleFilter(['tracked'], 'tracked')).toEqual([]);
  });

  it('all have to match', () => {
    const on = mod('a', { nexusId: 5 });
    expect(passes(on, { ...none, update: '2' }, ['update', 'enabled'])).toBe(true);
    expect(passes({ ...on, enabled: false }, { ...none, update: '2' }, ['update', 'enabled'])).toBe(false);
    expect(passes(on, none, ['not-tracked', 'not-endorsed'])).toBe(true);
    // (a mod that isn't from Nexus Mods can't be tracked: neither filter takes it)
    expect(passes(mod('b'), none, ['not-tracked'])).toBe(false);
    expect(passes(mod('b'), none, ['not-nexus'])).toBe(true);
  });
});

describe('conflicts', () => {
  const file = (...mods: string[]) => ({ path: 'x', mods });
  const conflicts: ModConflicts[] = [
    { name: 'low', wins: [], loses: [file('mid'), file('high')], overridden: false },
    { name: 'mid', wins: [file('low')], loses: [file('high')], overridden: false },
    { name: 'high', wins: [file('low', 'mid')], loses: [], overridden: false },
  ];

  it('tell how a mod stands', () => {
    expect([standing({ wins: 2, loses: 0 }), standing({ wins: 0, loses: 1 }), standing({ wins: 1, loses: 1 })]).toEqual(
      ['wins', 'loses', 'both'],
    );
  });

  it('mark who wins over the selected mod and who loses to it', () => {
    expect(standings(conflicts, new Set(['mid']))).toEqual({ low: 'loses', high: 'wins' });
    expect(standings(conflicts, new Set(['other']))).toEqual({});
  });

  it('mark a mod both ways between two selected ones, and never a selected one', () => {
    expect(standings(conflicts, new Set(['low', 'high']))).toEqual({ mid: 'both' });
  });
});

describe('requirements', () => {
  const need = (name: string, state: Requirement['state'], more: Partial<Requirement> = {}): Requirement => ({
    name,
    nexusId: 1,
    url: null,
    notes: null,
    dlc: false,
    optional: false,
    state,
    installed: state === 'off' ? `${name} mod` : null,
    ...more,
  });
  const requirements = [
    need('On', 'met'),
    need('Off', 'off'),
    need('Gone', 'missing'),
    need('Quiet', 'ignored'),
    need('Shipped', 'included'),
  ];

  it('warn only about those switched off, while the mod is on', () => {
    expect(unmet(mod('A', { requirements })).map((r) => r.name)).toEqual(['Off']);
    expect(unmet(mod('A', { requirements, enabled: false }))).toEqual([]);
    const asks: Ask[] = [
      { kind: 'needs', name: 'O', with: 'Off', left: false, ignored: false },
      { kind: 'below', name: 'B', with: null, left: false, ignored: true },
    ];
    expect(openAsks(mod('A', { asks })).map(askText)).toEqual(['']);
    expect(askText({ ...asks[1], with: 'Bags' })).toBe("Its author wants it below 'Bags' in the load order");
    expect(unmet(mod('A'))).toEqual([]);
  });

  it('leave out those their author calls optional', () => {
    const optional = need('Recommended', 'off', { optional: true });
    expect(unmet(mod('A', { requirements: [optional] }))).toEqual([]);
    expect(requirementActions(optional)).toEqual(['switch-on']);
  });

  it('offer what fixes them first, and ignoring', () => {
    expect(requirements.map(requirementActions)).toEqual([[], ['switch-on', 'ignore'], ['get'], ['warn'], []]);
    expect(requirementActions(need('DLC', 'unchecked', { nexusId: null, dlc: true }))).toEqual([]);
    expect(requirementActions(need('Site', 'unchecked', { nexusId: null, url: 'https://a.b' }))).toEqual(['open']);
  });

  it('leave the Fully Overridden filter to mods that lose every file', () => {
    const lost = { ...none, conflicts: { wins: 0, loses: 3, overridden: true } };
    expect(passes(mod('A'), lost, ['overridden'])).toBe(true);
    expect(passes(mod('A'), { ...none, conflicts: { wins: 0, loses: 3 } }, ['overridden'])).toBe(false);
  });

  it('pass the Requirements Switched Off filter', () => {
    expect(passes(mod('A'), { ...none, needs: [need('Off', 'off')] }, ['needs'])).toBe(true);
    expect(passes(mod('A'), none, ['needs'])).toBe(false);
  });
});

describe('Columns in a narrow list', () => {
  const all: ColumnId[] = ['flags', 'notes', 'version', 'priority'];

  it('give way to the names, Notes first', () => {
    expect(fittingColumns(all, 0)).toEqual(all);
    expect(fittingColumns(all, 1000)).toEqual(all);
    expect(fittingColumns(all, 900)).toEqual(['flags', 'version', 'priority']);
    expect(fittingColumns(all, 600)).toEqual(['flags', 'version']);
  });

  it("are still the user's when the others are moved", () => {
    expect(reorderColumns(all, ['version', 'flags'])).toEqual(['version', 'notes', 'flags', 'priority']);
    expect(reorderColumns(all, all.toReversed())).toEqual(all.toReversed());
  });
});
