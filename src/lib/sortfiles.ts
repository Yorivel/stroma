/**
 * Sorting an archive's files by hand (#55, components/SortFiles.svelte): which folder is the game's, what is left out,
 * what is put elsewhere. Pure functions, tested without a window (sortfiles.test.ts). The core lays the mod out of the
 * {@link Layout} that comes of it (library/layout.rs) and says what the game gets from it.
 */
import { byName, bytes } from './format';
import { baseName, folderOf, type TreeRow } from './tree';
import type { FileView, Layout } from './types';

/** A file or folder of the archive. */
export interface Item {
  /** Its path in the archive, which stays its name here (a folder made here: {@link MADE} and its number). */
  id: string;
  name: string;
  dir: boolean;
  size: number;
  /** The folder it is in now. */
  parent: string;
}
export interface Sorting {
  items: ReadonlyMap<string, Item>;
  /** The folder whose contents go into the game's. */
  root: string;
  /** The files left out. */
  off: ReadonlySet<string>;
}

/** The archive itself, the top of the tree. */
export const TOP = '';
/** What the folders made here are named by (no path in an archive has it). */
const MADE = 'new:';
const isMade = (id: string): boolean => id.startsWith(MADE);

const join = (folder: string, name: string) => [folder, name].filter(Boolean).join('\\');
const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
const within = (path: string, folder: string) =>
  folder === TOP || same(path, folder) || path.toLowerCase().startsWith(`${folder.toLowerCase()}\\`);

/** What is in each folder: folders first, by name. */
function contents(items: Iterable<Item>): Map<string, Item[]> {
  const inside = new Map<string, Item[]>();
  for (const item of items) {
    if (item.id === TOP) continue;
    const list = inside.get(item.parent);
    if (list) list.push(item);
    else inside.set(item.parent, [item]);
  }
  const order = (a: Item, b: Item) => Number(b.dir) - Number(a.dir) || byName(a.name, b.name);
  for (const list of inside.values()) list.sort(order);
  return inside;
}

/** The files in a folder and the folders in it (a file: itself). */
function filesIn(inside: Map<string, Item[]>, item: Item): Item[] {
  return item.dir ? (inside.get(item.id) ?? []).flatMap((i) => filesIn(inside, i)) : [item];
}

/** The archive's `files` as `layout` sorts them; `name` is the archive's. */
export function sortingOf(name: string, files: FileView[], layout: Layout): Sorting {
  const items = new Map<string, Item>([[TOP, { id: TOP, name, dir: true, size: 0, parent: TOP }]]);
  const ids = new Map([[TOP, TOP]]);
  for (const f of files) {
    items.set(f.path, { id: f.path, name: baseName(f.path), dir: f.dir, size: f.size, parent: folderOf(f.path) });
    ids.set(f.path.toLowerCase(), f.path);
  }
  const root = ids.get(layout.root.toLowerCase()) ?? TOP;
  let sorting: Sorting = { items, root, off: new Set() };
  for (const { from, to } of layout.moved) {
    const item = items.get(ids.get(from.toLowerCase()) ?? TOP);
    if (!item || item.id === TOP) continue;
    let parent = root;
    for (const folder of folderOf(to).split('\\').filter(Boolean)) {
      const there = [...sorting.items.values()].find((i) => i.dir && i.parent === parent && same(i.name, folder));
      if (there) parent = there.id;
      else {
        const made = makeFolder(sorting, parent, folder);
        sorting = made.sorting;
        parent = made.id;
      }
    }
    const moved = new Map(sorting.items);
    moved.set(item.id, { ...item, name: baseName(to), parent });
    sorting = { ...sorting, items: moved };
  }
  // (a moved file in a folder left out stays in: its own place counts)
  const moved = layout.moved.map((m) => m.from);
  const deepest = (path: string, folders: string[]) =>
    Math.max(-1, ...folders.filter((f) => within(path, f)).map((f) => f.length));
  const off = files.filter((f) => !f.dir && deepest(f.path, layout.without) > deepest(f.path, moved));
  return { ...sorting, off: new Set(off.map((f) => f.path)) };
}

/** Where an item goes in the game's folder; null: it isn't in the mod's. */
function placeOf(s: Sorting, id: string): string | null {
  let path = '';
  for (let at = id; at !== s.root; at = s.items.get(at)!.parent) {
    if (at === TOP) return null;
    path = join(s.items.get(at)!.name, path);
  }
  return path;
}

/** How the core is told to lay it out: only what differs from taking the root folder as it is. */
export function layoutOf(s: Sorting): Layout {
  const layout: Layout = { root: s.root, without: [], moved: [] };
  const now = contents(s.items.values());
  const archive = new Map<string, Item[]>();
  for (const item of s.items.values()) {
    if (item.id === TOP || isMade(item.id)) continue;
    const list = archive.get(folderOf(item.id));
    if (list) list.push(item);
    else archive.set(folderOf(item.id), [item]);
  }
  /** Says where `item` is when that isn't `expected`, where it would be with its folder; then what is in it. */
  const say = (item: Item, expected: string | null) => {
    let place = placeOf(s, item.id);
    if (item.id === s.root) expected = place;
    else {
      const files = filesIn(now, item);
      if (files.length && files.every((f) => s.off.has(f.id))) place = null;
      // (an empty folder is nothing to the mod)
      if (files.length && place !== expected) {
        if (place === null) layout.without.push(item.id);
        else layout.moved.push({ from: item.id, to: place });
      } else if (!files.length) place = expected;
    }
    for (const child of archive.get(item.id) ?? []) say(child, place === null ? null : join(place, baseName(child.id)));
  };
  say(s.items.get(TOP)!, null);
  return layout;
}

/** Leaves files and folders out, or takes them in again (with some of their files out: all in). */
export function toggle(s: Sorting, ids: string[]): Sorting {
  const inside = contents(s.items.values());
  const files = ids.flatMap((id) => filesIn(inside, s.items.get(id)!));
  const off = new Set(s.off);
  const out = files.every((f) => !off.has(f.id));
  for (const f of files) {
    if (out) off.add(f.id);
    else off.delete(f.id);
  }
  return { ...s, off };
}

/** Makes `id` the folder whose contents go into the game's. */
export const setRoot = (s: Sorting, id: string): Sorting => ({ ...s, root: id });

/** Whether `id` can be put into the folder `to`: not into itself, where it is already, or beside one of its name. */
function canMove(s: Sorting, id: string, to: string): boolean {
  const [item, folder] = [s.items.get(id), s.items.get(to)];
  if (!item || !folder?.dir || id === TOP || item.parent === to) return false;
  for (let at = to; at !== TOP; at = s.items.get(at)!.parent) if (at === id) return false;
  return ![...s.items.values()].some((i) => i.id !== TOP && i.parent === to && same(i.name, item.name));
}

/** Puts `ids` into the folder `to`, a folder with what is in it; null: one of them can't go there. Those there already
 *  stay. */
export function move(s: Sorting, ids: string[], to: string): Sorting | null {
  const along = (id: string) => {
    for (let at = id; at !== TOP;) if (ids.includes((at = s.items.get(at)!.parent))) return true;
    return false;
  };
  const moving = ids.filter((id) => !along(id) && s.items.get(id)!.parent !== to);
  let next = s;
  for (const id of moving) {
    if (!canMove(next, id, to)) return null;
    next = { ...next, items: new Map(next.items).set(id, { ...next.items.get(id)!, parent: to }) };
  }
  return moving.length ? next : null;
}

/** Makes a folder in `parent`. */
export function makeFolder(s: Sorting, parent: string, name: string): { sorting: Sorting; id: string } {
  const numbers = [...s.items.keys()].filter(isMade).map((id) => Number(id.slice(MADE.length)));
  const id = `${MADE}${Math.max(0, ...numbers) + 1}`;
  return { sorting: { ...s, items: new Map(s.items).set(id, { id, name, dir: true, size: 0, parent }) }, id };
}

/** The names in a folder. */
export const namesIn = (s: Sorting, folder: string): string[] =>
  [...s.items.values()].filter((i) => i.id !== TOP && i.parent === folder).map((i) => i.name);

/** A row of the tree. */
export interface SortRow extends TreeRow {
  item: Item;
}

const isArchive = (name: string) => /\.(zip|7z|rar)$/i.test(name);

/** The tree's rows; under a folded one, nothing. What isn't in the mod is dimmed. */
export function sortRows(s: Sorting, folded: Record<string, boolean>): SortRow[] {
  const inside = contents(s.items.values());
  const out: SortRow[] = [];
  const add = (item: Item, depth: number, inMod: boolean) => {
    const isRoot = item.id === s.root;
    const files = inMod ? filesIn(inside, item) : [];
    const on = files.filter((f) => !s.off.has(f.id)).length;
    out.push({
      key: item.id,
      depth,
      label: item.name,
      icon: item.dir ? undefined : 'file',
      aside: item.dir ? undefined : bytes(item.size),
      dim: !isRoot && !(inMod && (on > 0 || !files.length)),
      check: !inMod ? 'none' : !files.length ? 'none' : on === 0 ? 'off' : on === files.length ? 'on' : 'mixed',
      tag: isRoot ? 'game folder' : undefined,
      action: isRoot
        ? undefined
        : item.dir
          ? isMade(item.id)
            ? undefined
            : { text: true, label: 'Use as Game Folder' }
          : isArchive(item.name)
            ? { text: true, label: 'Unpack', always: true }
            : undefined,
      foldable: item.dir,
      item,
    });
    if (item.dir && !folded[item.id]) for (const i of inside.get(item.id) ?? []) add(i, depth + 1, inMod || isRoot);
  };
  add(s.items.get(TOP)!, 0, false);
  return out;
}
