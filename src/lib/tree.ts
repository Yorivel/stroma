/**
 * The trees (components/ModList.svelte, Tree.svelte): which rows show, which of them are in the page (both are
 * virtual, as VS Code's listView), and where a dragged mod lands. Pure functions, tested without a window
 * (tree.test.ts).
 */
import type { Contest, Entry, LocatedFolder, ModConflicts, Part, Place } from './types';

/** A row's height (list.css:34-39). */
export const ROW_HEIGHT = 22;
/** Rows kept in the page above and below the view, so a quick scroll shows no gap. */
export const OVERSCAN = 10;
/** Each tree level's indent, after the first level's own 8 px (abstractTree.ts:349, 444: workbench.tree.indent 8). */
export const INDENT = 8;
/** Letters typed within this long make one prefix to jump to (TypeNavigationController: listWidget.ts:517). */
export const TYPE_AHEAD_MS = 800;

/** The rows in the page for a list of `count` rows scrolled to `scrollTop` in a view `viewHeight` high: those in view
 *  and {@link OVERSCAN} either side, `first` .. `last` (`last` not included). */
export function shownRange(scrollTop: number, viewHeight: number, count: number): { first: number; last: number } {
  const first = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN);
  const last = Math.min(count, Math.ceil((scrollTop + viewHeight) / ROW_HEIGHT) + OVERSCAN);
  return { first, last: Math.max(first, last) };
}

/** Where to scroll so row `index` is in view, as little as needed (listView.ts reveal). */
export function revealTop(index: number, scrollTop: number, viewHeight: number): number {
  const top = index * ROW_HEIGHT;
  if (top < scrollTop) return top;
  if (top + ROW_HEIGHT > scrollTop + viewHeight) return top + ROW_HEIGHT - viewHeight;
  return scrollTop;
}

/** Type to jump (TypeNavigationController): letters typed within {@link TYPE_AHEAD_MS} make a prefix. */
export class TypeAhead {
  private typed = '';
  private typedAt = 0;

  /** The row to jump to after `letter`, from the focused row `from` (-1: none): the next whose label starts with what
   *  was typed (one letter: after the focused row, so pressing it again moves on); -1 when none does. */
  find(letter: string, from: number, labels: string[], now = performance.now()): number {
    this.typed = now - this.typedAt < TYPE_AHEAD_MS ? this.typed + letter.toLowerCase() : letter.toLowerCase();
    this.typedAt = now;
    const n = labels.length;
    for (let k = 0; k < n; k++) {
      const i = (Math.max(from, 0) + (this.typed.length === 1 ? 1 : 0) + k) % n;
      if (labels[i].toLowerCase().startsWith(this.typed)) return i;
    }
    return -1;
  }
}

/** A row of a read-only tree (components/Tree.svelte). */
export interface TreeRow {
  key: string;
  /** How deep it is: 0 at the top. */
  depth: number;
  label: string;
  /** Its codicon. */
  icon?: string;
  /** Dimmer text after the label. */
  description?: string;
  /** A count at its end. */
  badge?: number;
  /** Dimmer text at its end. */
  aside?: string;
  /** What it names isn't there. */
  missing?: boolean;
  /** Its tooltip, when not its label. */
  title?: string;
  foldable: boolean;
}

/** A row of the Conflicts tree: a mod (with a count), its Winning or Losing group (with a count), or one of the group's
 *  files (its folder after the name, its other mods at the end: "over A, B" or "to C"). */
export interface ConflictRow extends TreeRow {
  /** The mod it belongs to. */
  mod: string;
  /** A file's whole path. */
  path?: string;
}

/** The Conflicts tree's rows: each mod (all its shared files), its Winning and Losing groups (those it has), their
 *  files; under a key in `folded`, nothing. */
export function conflictRows(mods: ModConflicts[], folded: Record<string, boolean>): ConflictRow[] {
  const out: ConflictRow[] = [];
  for (const m of mods) {
    const key = `m:${m.name}`;
    out.push({ key, depth: 0, label: m.name, badge: m.wins.length + m.loses.length, mod: m.name, foldable: true });
    if (folded[key]) continue;
    const groups: [string, Contest[], string][] = [
      ['Winning', m.wins, 'over'],
      ['Losing', m.loses, 'to'],
    ];
    for (const [label, files, word] of groups) {
      if (!files.length) continue;
      const group = `${key}/${label}`;
      out.push({ key: group, depth: 1, label, badge: files.length, mod: m.name, foldable: true });
      if (folded[group]) continue;
      for (const f of files) {
        const cut = f.path.lastIndexOf('\\');
        out.push({
          key: `${group}/${f.path}`,
          depth: 2,
          label: f.path.slice(cut + 1),
          description: cut > 0 ? f.path.slice(0, cut) : undefined,
          aside: `${word} ${f.mods.join(', ')}`,
          mod: m.name,
          path: f.path,
          title: f.path,
          foldable: false,
        });
      }
    }
  }
  return out;
}

/** A row of the Explorer view: a folder. */
export interface LocationRow extends TreeRow {
  location: LocatedFolder;
}

/** Each kind of folder's icon. */
const PLACE_ICONS: Record<Place['kind'], string> = {
  library: 'library',
  game: 'game',
  gameFolder: 'device-desktop',
  mods: 'folder',
  profiles: 'folder',
  profile: 'layers',
  downloads: 'cloud-download',
  output: 'output',
  generated: 'gear',
  settings: 'settings-gear',
  logs: 'output',
  program: 'folder',
};

/** A folder's row key: what it is and whose. */
export const placeKey = (p: Place): string =>
  [p.kind, 'library' in p ? p.library : 'game' in p ? p.game : '', 'name' in p ? p.name : ''].join('|');

/**
 * The Explorer view's rows; under a folded one, nothing. `folded` has what the user folded or unfolded; a row it
 * doesn't know starts folded when it is a game other than `openGame`, or a game's Profiles. Answers with every row that
 * folds and whether it is folded now, too. A folder elsewhere than in its parent shows where.
 */
export function locationRows(
  locations: LocatedFolder[],
  folded: Record<string, boolean>,
  openGame: string,
  title: (location: LocatedFolder) => string,
): { rows: LocationRow[]; folded: Record<string, boolean>; foldable: string[] } {
  const rows: LocationRow[] = [];
  const state: Record<string, boolean> = { ...folded };
  const foldable: string[] = [];
  const add = (location: LocatedFolder, depth: number, parent: LocatedFolder | null, hidden: boolean) => {
    const { place, path } = location;
    const key = placeKey(place);
    const folds = location.children.length > 0;
    if (folds) {
      foldable.push(key);
      state[key] ??= place.kind === 'profiles' || (place.kind === 'game' && place.game !== openGame);
    }
    const inside = !parent?.path || !path || path.toLowerCase().startsWith(`${parent.path.toLowerCase()}\\`);
    if (!hidden)
      rows.push({
        key,
        depth,
        label: location.name,
        icon: PLACE_ICONS[place.kind],
        description: inside ? undefined : path,
        badge: location.count ?? undefined,
        missing: location.missing,
        title: title(location),
        foldable: folds,
        location,
      });
    for (const child of location.children) add(child, depth + 1, location, hidden || state[key]);
  };
  for (const location of locations) add(location, 0, null, false);
  return { rows, folded: state, foldable };
}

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
