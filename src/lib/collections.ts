/*
 * What a collection's newer revision changes (#64): its mods against the revision a profile was installed from, by
 * mod page (a mod's page is the mod; its file is the version).
 */
import type { CollectionMember, InstalledCollection } from '#lib/types.ts';

export interface CollectionChanges {
  /** The new revision's mods whose page the old one hadn't, by file id. */
  added: Set<number>;
  /** The new revision's mods whose page the old one had with another file: the old one, by the new file id. */
  changed: Map<number, CollectionMember>;
  /** The old revision's mods whose page the new one hasn't. */
  removed: CollectionMember[];
}

/** Whether a newer revision is out than the one a profile has (while one is being installed, that goes first; a copy is only
 *  based on its collection). */
export const newerRevision = (c: InstalledCollection) =>
  !c.copyOf && !c.installing && c.latest !== null && c.revision !== null && c.latest > c.revision;

export function collectionChanges(old: CollectionMember[], latest: CollectionMember[]): CollectionChanges {
  const before = new Map(old.map((m) => [m.modId, m]));
  const after = new Set(latest.map((m) => m.modId));
  const changes: CollectionChanges = { added: new Set(), changed: new Map(), removed: [] };
  for (const m of latest) {
    const was = before.get(m.modId);
    if (!was) changes.added.add(m.fileId);
    else if (was.fileId !== m.fileId) changes.changed.set(m.fileId, was);
  }
  changes.removed = old.filter((m) => !after.has(m.modId));
  return changes;
}
