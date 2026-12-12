/**
 * The mod list as a tree (components/ModList.svelte): which rows show for a load order, and where a dragged row lands.
 * Pure functions of the entries, so they are tested without a window (tree.test.ts).
 */
import type { Entry, Part } from './types';

/** A row of the mod list: an entry, where it shows. */
export interface Row {
  entry: Entry;
  /** Tells rows apart (see {@link keyOf}). */
  key: string;
  /** Its position in the load order. */
  index: number;
  /** 0 for separators and mods above the first one, 1 for mods in a group. */
  depth: number;
  /** For a separator: how many of its mods show. */
  groupSize: number;
  /** For a mod's module or variant (a row under the mod; `entry` is the mod's): which part. */
  part?: Part;
}

/** A row's key: separators and mods may share a name (the core keeps each kind's names unique). */
export const keyOf = (e: Entry): string => (e.isSeparator ? 's:' : 'm:') + e.name;

/** A part row's key: its mod's name and its folder. */
export const partKey = (mod: string, folder: string): string => `p:${mod}/${folder}`;

/** The separator a mod sits under, if any. */
export function groupOf(entries: Entry[], name: string): string | null {
  let group: string | null = null;
  for (const e of entries) {
    if (e.isSeparator) group = e.name;
    else if (e.name === name) return group;
  }
  return null;
}

/**
 * The rows to show. Separators carry their group's (visible) size; mods in a folded group are left out; with
 * `matches` (a filter: "show only matches"), so are mods it doesn't take and groups it leaves empty. A mod with parts
 * that is `open` has its modules or variants under it.
 */
export function buildRows(
  entries: Entry[],
  folded: Record<string, boolean>,
  matches: ((name: string) => boolean) | null,
  open: Record<string, boolean> = {},
): Row[] {
  const out: Row[] = [];
  let group: Row | null = null;
  let groupFolded = false;
  entries.forEach((entry, index) => {
    if (entry.isSeparator) {
      group = { entry, key: keyOf(entry), index, depth: 0, groupSize: 0 };
      groupFolded = !!folded[entry.name];
      out.push(group);
      return;
    }
    const shown = !matches || matches(entry.name);
    if (!shown) return;
    if (group) group.groupSize++;
    if (group && groupFolded) return;
    const depth = group ? 1 : 0;
    out.push({ entry, key: keyOf(entry), index, depth, groupSize: 0 });
    if (entry.parts && open[entry.name])
      for (const part of entry.parts.list)
        out.push({ entry, key: partKey(entry.name, part.folder), index, depth: depth + 1, groupSize: 0, part });
  });
  return matches ? out.filter((r) => !(r.entry.isSeparator && r.groupSize === 0)) : out;
}

/** Where a drag would land: a position in the load order, and the separator it goes into (dropped on its middle). */
export interface DropTarget {
  to: number;
  into: string | null;
}

/**
 * Where a row dropped on `over` lands, by which quarter of it the pointer is in (`fraction`: 0 at its top, 1 at its
 * bottom; listView.ts getTargetSector): the top half puts it before the row, the bottom half after it, and the middle
 * half of a separator puts it at the top of the separator's group.
 */
export function dropTarget(over: { index: number; separator: boolean; name: string }, fraction: number): DropTarget {
  const quarter = Math.min(3, Math.max(0, Math.floor(fraction * 4)));
  if (over.separator && (quarter === 1 || quarter === 2)) return { to: over.index + 1, into: over.name };
  return { to: quarter < 2 ? over.index : over.index + 1, into: null };
}

/** Whether dropping the entry at `from` at position `to` moves it at all (just above or below itself doesn't). */
export const movesAnything = (from: number, to: number): boolean => to >= 0 && to !== from && to !== from + 1;
