/**
 * The files of one Nexus Mods page in the mod list (#146): those that lie next to each other under the same separator show
 * as a group, with the page's name and each file under it by its own. A group is only how the list is drawn: the load
 * order stays one flat list, in which each file is a mod of its own. Pure functions (pagegroups.test.ts).
 */
import type { Row } from './tree';
import type { Entry } from './types';

/** Mods of one page next to each other in the load order, `first` .. `end` (`end` not included). */
export interface PageRun {
  /** The page's id. */
  id: number;
  first: number;
  end: number;
}
/** Such mods as the list shows them. */
export interface PageGroup extends PageRun {
  /** Its row's key: a page whose files lie apart can have several groups. */
  key: string;
  name: string;
  files: Entry[];
}
/** What a page is called, when that is known. */
export type PageNames = (id: number) => string | undefined;

/** A mod's page (none: separators, and mods whose page isn't known). */
const pageOf = (e: Entry | undefined): number | null => (e && !e.isSeparator && e.nexusId) || null;

/** The pages with two files or more next to each other. */
export function pageRuns(entries: Entry[]): PageRun[] {
  const runs: PageRun[] = [];
  for (let first = 0, end = 1; first < entries.length; first = end++) {
    const id = pageOf(entries[first]);
    if (id === null) continue;
    while (pageOf(entries[end]) === id) end++;
    if (end - first > 1) runs.push({ id, first, end });
  }
  return runs;
}

/** What a group's folded state is kept under, among the folded separators (none of the user's is called so). */
export const pageFold = (id: number): string => `:page:${id}`;

const DASH = ' - ';
/** What most of `names` begin with, up to a dash (none: no two of them do): Stroma names a page's files "Page - File", the
 *  first one maybe "Page", and the user can rename any. */
function commonName(names: string[]): string | undefined {
  const counts = new Map<string, number>();
  for (const name of names) {
    const parts = name.split(DASH);
    for (let n = 1; n <= parts.length; n++) {
      const start = parts.slice(0, n).join(DASH);
      counts.set(start, (counts.get(start) ?? 0) + 1);
    }
  }
  const [best] = [...counts].sort(([a, m], [b, n]) => n - m || b.length - a.length);
  return best[1] > 1 ? best[0] : undefined;
}

/** A group's name: its page's, else what its files' names have in common, else its first file's. */
const groupName = (id: number, files: Entry[], names: PageNames): string =>
  names(id) ?? commonName(files.map((e) => e.name)) ?? files[0].name;

/** The groups of a load order. */
export function pageGroups(entries: Entry[], names: PageNames): PageGroup[] {
  const seen = new Map<number, number>();
  return pageRuns(entries).map((run) => {
    const nth = (seen.get(run.id) ?? 0) + 1;
    seen.set(run.id, nth);
    const files = entries.slice(run.first, run.end);
    return { ...run, files, key: `n:${run.id}${nth > 1 ? `/${nth}` : ''}`, name: groupName(run.id, files, names) };
  });
}

/** What a mod is called under its group: its name without the page's. */
export function fileLabel(name: string, group: PageGroup): string {
  const starts = [group.name, commonName(group.files.map((e) => e.name))];
  for (const start of starts) {
    const cut = start && name.toLowerCase().startsWith((start + DASH).toLowerCase()) ? start.length + DASH.length : 0;
    if (cut && name.length > cut) return name.slice(cut);
  }
  return name;
}

/** The rows with a row for each group over its files, which stand one level deeper; under a folded one, none. `rows` are in
 *  the load order, or in it backwards: a group's stay together in both. */
export function withPages(rows: Row[], groups: PageGroup[], isFolded: (id: number) => boolean): Row[] {
  if (!groups.length) return rows;
  // (`files` can be without those that are hidden)
  const places = ({ first, end }: PageRun) => Array.from({ length: end - first }, (_, n) => first + n);
  const byPlace = new Map(groups.flatMap((group) => places(group).map((place) => [place, group] as const)));
  const out: Row[] = [];
  let last: PageGroup | undefined;
  for (const row of rows) {
    const page = byPlace.get(row.index);
    if (page && page !== last) {
      const folded = isFolded(page.id);
      const entry: Entry = { ...page.files[0], name: page.name, parts: null };
      out.push({ entry, key: page.key, index: page.first, depth: row.depth, group: [], page: { ...page, folded } });
    }
    last = page;
    if (!page) out.push(row);
    else if (!isFolded(page.id))
      out.push({ ...row, depth: row.depth + 1, label: row.part?.folder ?? fileLabel(row.entry.name, page) });
  }
  return out;
}

/** The page all of `entries` are files of. */
export function samePage(entries: Entry[]): number | null {
  const id = pageOf(entries[0]);
  return entries.every((e) => pageOf(e) === id) ? id : null;
}

/** What a move does to the groups, in words (null: nothing): `after` is the list `before` with `moved` elsewhere. */
export function pageChange(before: Entry[], after: Entry[], moved: Entry[], names: PageNames): string | null {
  if (moved.some((e) => e.isSeparator)) return null;
  const moves = new Set(moved.map((e) => e.name));
  const isMoved = (e: Entry) => !e.isSeparator && moves.has(e.name);
  const at = after.findIndex(isMoved);
  const id = samePage(moved);
  const [above, below] = [pageOf(after[at - 1]), pageOf(after[at + moved.length])];
  const called = (page: number) => {
    const files = after.filter((e) => pageOf(e) === page);
    return groupName(page, files, names);
  };
  if (above !== null && above === below && above !== id) return `splits ${called(above)}`;
  if (id === null) return null;
  /** Whether what moves is in a group with others. */
  const joined = (list: Entry[]) =>
    pageRuns(list).some((run) => {
      const files = list.slice(run.first, run.end);
      return files.some(isMoved) && !files.every(isMoved);
    });
  const [was, is] = [joined(before), joined(after)];
  if (was === is) return null;
  return `${is ? 'joins' : 'leaves'} ${called(id)}`;
}

/** The priorities a group covers, or the one it has. */
export function priorities(files: Entry[]): string {
  const all = files.flatMap((e) => (e.priority == null ? [] : [e.priority]));
  if (!all.length) return '';
  const [low, high] = [Math.min(...all), Math.max(...all)];
  return low === high ? `${low}` : `${low} - ${high}`;
}
