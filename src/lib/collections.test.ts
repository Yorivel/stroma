import { describe, expect, it } from 'vitest';
import { collectionChanges, undoneBy, undoneText } from './collections';
import type { CollectionMember } from './types';

const mod = (modId: number, fileId: number): CollectionMember => ({
  modId,
  name: `Mod ${modId}`,
  author: '',
  summary: '',
  picture: null,
  fileId,
  fileName: '',
  version: '',
  size: 0,
  optional: false,
  updatePolicy: 'exact',
});

describe('collectionChanges', () => {
  it('tells added, changed and removed mods apart by their page', () => {
    const changes = collectionChanges([mod(1, 10), mod(2, 20), mod(3, 30)], [mod(1, 10), mod(2, 21), mod(4, 40)]);
    expect([...changes.added]).toEqual([40]);
    expect([...changes.changed.entries()]).toEqual([[21, mod(2, 20)]]);
    expect(changes.removed).toEqual([mod(3, 30)]);
  });

  it('finds nothing between the same revision', () => {
    const list = [mod(1, 10), mod(2, 20)];
    const changes = collectionChanges(list, list);
    expect([changes.added.size, changes.changed.size, changes.removed.length]).toEqual([0, 0, 0]);
  });
});

describe('undoneBy', () => {
  const old = [mod(1, 10), mod(2, 20), mod(3, 30), mod(4, 40), mod(5, 50)];
  const latest = [mod(1, 11), mod(2, 21), mod(3, 31), mod(4, 41), mod(5, 50)];
  /** The installed mods by page (file, name), and the list: those that are on, in order. */
  const undone = (
    installed: Record<number, [number, string]>,
    on: string[],
    before: [number, number][] = [],
    wanted = latest.slice(0, 4),
  ) =>
    undoneBy(wanted, collectionChanges(old, latest), before, {
      modsOf: (id) => (installed[id] ? [{ fileId: installed[id][0], name: installed[id][1] }] : []),
      placeOf: (name) => (on.includes(name) ? on.indexOf(name) : null),
      member: (id) => latest.find((m) => m.fileId === id),
    });
  const all: Record<number, [number, string]> = {
    1: [10, 'A'],
    2: [20, 'B'],
    3: [30, 'C'],
    4: [40, 'D'],
    5: [50, 'E'],
  };

  it('finds nothing in a list as it was made', () => {
    const before: [number, number][] = [
      [11, 21],
      [41, 50],
    ];
    const none = undone(all, ['A', 'B', 'C', 'D', 'E'], before);
    expect(none).toEqual({ off: [], gone: [], versions: [], moved: [] });
    expect(undoneText(none)).toBe('');
  });

  it('names what is off, gone, another version or moved, of the mods that come alone', () => {
    const installed: typeof all = { 1: all[1], 3: [99, 'C'], 4: all[4], 5: all[5] };
    const found = undone(
      installed,
      ['E', 'C', 'D'],
      [
        [41, 50],
        [50, 31],
      ],
    );
    expect(found).toEqual({ off: ['Mod 1'], gone: ['Mod 2'], versions: ['Mod 3'], moved: ['Mod 4'] });
    expect(undoneText(found).split('\n\n')).toHaveLength(4);
    expect(undone(all, ['B', 'C', 'D', 'E'], [], [latest[1]]).off).toEqual([]);
    expect(undone(all, ['B', 'A', 'C', 'D', 'E'], [[11, 21]]).moved).toEqual(['Mod 1']);
  });
});
