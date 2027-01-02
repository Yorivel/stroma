/*
 * What a collection's newer revision changes (#64): its mods against the revision a profile was installed from, by
 * mod page (a mod's page is the mod; its file is the version).
 */
import { nameLines, plural } from './format.ts';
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

/** What the user changed in a collection's list that its next revision would undo (#147). */
export interface Undone {
  /** Mods turned off, whose new version comes in turned on. */
  off: string[];
  /** Mods taken out, which come back. */
  gone: string[];
  /** Mods with a version of the user's choice, which the revision's replaces. */
  versions: string[];
  /** Mods that stand against the collection's order, into which their new version is put. */
  moved: string[];
}

/** What {@link undoneBy} needs of the list as it is. */
export interface ListNow {
  /** The installed mods of a mod's page: the file each came from, and its name in the list. */
  modsOf(modId: number): { fileId: number | null; name: string }[];
  /** Where a mod stands in the list, by name; null: it isn't in it, or is off. */
  placeOf(name: string): number | null;
  /** The mod of a file of the collection, in its next revision. */
  member(fileId: number): CollectionMember | undefined;
}

/** What of the user's changes to a list from revision `old` the mods `wanted` of its next one would undo. `before`: the
 *  files that it has one load before the other. */
export function undoneBy(
  wanted: CollectionMember[],
  { changed }: CollectionChanges,
  before: [number, number][],
  list: ListNow,
): Undone {
  const undone: Undone = { off: [], gone: [], versions: [], moved: [] };
  for (const m of wanted) {
    const was = changed.get(m.fileId);
    if (!was) continue;
    const there = list.modsOf(m.modId);
    const on = there.filter((mod) => list.placeOf(mod.name) !== null);
    if (!there.length) undone.gone.push(m.name);
    else if (!on.length) undone.off.push(m.name);
    else if (!on.some((mod) => mod.fileId === was.fileId || mod.fileId === m.fileId)) undone.versions.push(m.name);
  }
  /** Where the mod of a file stands now: of one that changes, its old file. */
  const placeOf = (fileId: number, m: CollectionMember | undefined) => {
    const file = changed.get(fileId)?.fileId ?? fileId;
    const mod = m && list.modsOf(m.modId).find((x) => x.fileId === file);
    return mod ? list.placeOf(mod.name) : null;
  };
  const members = new Map(wanted.map((m) => [m.fileId, m]));
  for (const [first, then] of before) {
    // (only the mods that come are put in order)
    const comes = [first, then].find((id) => changed.has(id) && members.has(id));
    if (comes === undefined) continue;
    const [a, b] = [placeOf(first, list.member(first)), placeOf(then, list.member(then))];
    const { name } = members.get(comes)!;
    if (a !== null && b !== null && a > b && !undone.moved.includes(name)) undone.moved.push(name);
  }
  return undone;
}

/** {@link Undone} in words, a part for each kind; empty: nothing would be undone. */
export function undoneText({ off, gone, versions, moved }: Undone): string {
  const part = (names: string[], one: string, many: string) =>
    names.length
      ? [`${names.length === 1 ? one : `${plural(names.length, 'mod')} ${many}`}:\n${nameLines(names, 'mod')}`]
      : [];
  return [
    ...part(off, 'You turned it off, it comes on again', 'you turned off come on again'),
    ...part(gone, 'You took it out, it comes back', 'you took out come back'),
    ...part(
      versions,
      "You have another version, the collection's takes its place",
      "have another version, the collection's take their place",
    ),
    ...part(
      moved,
      "It stands against the collection's order and is put back into it",
      "stand against the collection's order and are put back into it",
    ),
  ].join('\n\n');
}
