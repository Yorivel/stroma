import { describe, expect, it } from 'vitest';
import { collectionChanges } from './collections';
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
