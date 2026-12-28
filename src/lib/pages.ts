/*
 * A long list in pages (components/Pager.svelte): which items a page has, and which page numbers its bar shows. Pages
 * count from 1; `size` is the items on each, 0 for no limit (all on one page).
 */

/** How many mods a page can have; 0: no limit. */
export const PAGE_SIZES = [20, 40, 80, 160, 0];
export const PAGE_SIZE = 80;
/** How many Nexus Mods answers with at once (core: nexus::browse::PAGE); the sizes above fit it. */
export const NEXUS_PAGE = 80;

export interface Paged {
  /** The page shown: the one asked for, or the last there is. */
  page: number;
  pages: number;
  /** Its items: from `from` up to, not including, `to`. */
  from: number;
  to: number;
}

/** Page `page` of `count` items. */
export function paged(count: number, size: number, page: number): Paged {
  const pages = size ? Math.max(1, Math.ceil(count / size)) : 1;
  const shown = Math.min(Math.max(1, page), pages);
  const from = size ? (shown - 1) * size : 0;
  return { page: shown, pages, from, to: size ? Math.min(count, from + size) : count };
}

/** The page item `index` is on. */
export const pageOf = (index: number, size: number) => (size ? Math.floor(index / size) + 1 : 1);

/** The numbers the bar shows, with null for those left out: the first, the last and those around `page`. Always as many, so
 *  that the buttons stay under the pointer while someone goes on. */
export function pageNumbers(page: number, pages: number): (number | null)[] {
  const run = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => from + i);
  if (pages <= 7) return run(1, pages);
  if (page <= 4) return [...run(1, 5), null, pages];
  if (page >= pages - 3) return [1, null, ...run(pages - 4, pages)];
  return [1, null, page - 1, page, page + 1, null, pages];
}

/** Why `typed` is no page of `pages`; null: it is one. */
export function notAPage(typed: string, pages: number): string | null {
  const page = /^\d+$/.test(typed.trim()) ? Number(typed) : 0;
  return page >= 1 && page <= pages ? null : `Type a number from 1 to ${pages}.`;
}
