import { describe, expect, it } from 'vitest';
import { NOT_FOUND_YET, ShownList, type ShownListHost } from './shownlist.svelte.ts';
import { there } from '#lib/loaded.ts';
import { BY_PRIORITY } from '#lib/modcolumns.ts';
import { OUTPUT } from '#lib/tree.ts';
import type { Entry, GameView, ModConflicts, ModListState } from '#lib/types.ts';

const mod = (name: string, more: Partial<Entry> = {}) =>
  ({ name, isSeparator: false, enabled: true, missing: false, ...more }) as unknown as Entry;
const view = (profile: string, entries: Entry[], locked = false) =>
  ({
    game: { id: 'lib/Alba', profile },
    entries,
    rules: [],
    profiles: [{ name: profile, locked }],
  }) as unknown as GameView;

/** Two lists of one game beside each other. */
function two() {
  const host = {
    views: {
      a: view('A', [mod('Top', { isSeparator: true }), mod('Alpha', { nexusId: 1 }), mod('Beta', { missing: true })]),
      b: view('B', [mod('Alpha', { nexusId: 1 })], true),
    },
    found: { a: { ...NOT_FOUND_YET, outdated: [{ mod: 'Beta' }] } },
    state: { columns: ['version'], folded: {}, 'hide-off': [], 'show-ignored-conflicts': false },
    sorts: {},
    downloads: { game: 'lib/Alba', updates: [], trackedIds: new Set([1]), endorsed: null },
    newerReShade: () => undefined,
  } as unknown as ShownListHost & { state: ModListState; found: Record<string, unknown> };
  return { host, a: new ShownList(host, () => 'a'), b: new ShownList(host, () => 'b') };
}

describe('the list of a group', () => {
  it('marks its own mods', () => {
    const { a, b } = two();
    expect(a.flags.Beta).toMatchObject({ check: true, outdated: { mod: 'Beta' } });
    expect(a.flags.Alpha).toMatchObject({ check: false, tracked: true });
    expect(Object.keys(b.flags)).toEqual(['Alpha', OUTPUT]);
    expect([a.locked, b.locked]).toEqual([false, true]);
  });

  it('folds, sorts and hides without the other one', () => {
    const { host, a, b } = two();
    expect(a.folds).toEqual(['Top']);
    a.foldAll(true);
    a.hideOff(true);
    a.sortBy({ by: 'name', descending: true });
    const again = new ShownList(host, () => 'a');
    expect([again.allFolded, again.hidesOff, again.sort.by]).toEqual([true, true, 'name']);
    expect([b.folded, b.hidesOff, b.sort]).toEqual([{}, false, BY_PRIORITY]);
    a.foldAll(false);
    a.hideOff(false);
    expect([host.state.folded, host.state['hide-off']]).toEqual([{}, []]);
  });

  it('goes back to the load order when its column is hidden', () => {
    const { host, a } = two();
    a.sortBy({ by: 'size', descending: false });
    expect(new ShownList(host, () => 'a').sort).toEqual(BY_PRIORITY);
  });

  it('has no conflicts while they are read, and none of the ignored ones', () => {
    const { host, a, b } = two();
    expect([b.conflictsRead.state, b.conflicts]).toEqual(['reading', []]);
    const found: ModConflicts[] = [{ name: 'Alpha', wins: [], loses: [], overridden: false }];
    host.found.a = { ...NOT_FOUND_YET, read: there(found) };
    expect(new ShownList(host, () => 'a').allConflicts).toEqual(found);
    expect(a.someIgnored).toBe(false);
  });

  it('is empty without a profile', () => {
    const { host } = two();
    const none = new ShownList(host, () => '');
    expect([none.view, none.folds, none.locked]).toEqual([null, [], false]);
  });
});
