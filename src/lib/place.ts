/**
 * Where each view and tab was left, for when it shows again: how far it was scrolled, and its list's active and selected
 * rows. VS Code keeps the same for every editor (editorWithViewState.ts) and leaves its hidden views alive; Stroma's are
 * taken out of the page, so their place is kept here, for as long as Stroma runs. A place's name is the view and what it
 * shows, with `|` between them ("saves|<the profile's tab>", "downloads|<game>|Installed").
 * What several groups of tabs can show at once (#165) ends with {@link inGroup}: each has its own place, and one that hasn't
 * been there yet starts where it was left last.
 */
import { attachment } from './attach';

/** A list's rows (list.svelte.ts), by key. */
export interface ListPlace {
  focused: string | null;
  selected: string[];
  anchor: string | null;
}

const lists = new Map<string, ListPlace>();
const folds = new Map<string, Record<string, boolean>>();
const scrolled = new Map<string, number>();
const finds = new Map<string, unknown>();

/** The end of a place's name for a group of tabs. */
export const inGroup = (group: number) => `|group:${group}`;
/** The place whatever the group. */
const anyGroup = (name: string) => name.replace(/\|group:\d+$/, '');
const placeIn = <T>(places: Map<string, T>, name: string) => places.get(name) ?? places.get(anyGroup(name));
const keepIn = <T>(places: Map<string, T>, name: string, place: T) =>
  void places.set(name, place).set(anyGroup(name), place);
/** A tab of this group opens in another one too: it starts there where it is here. */
export function leavePlaces(group: number) {
  for (const places of [lists, scrolled, finds] as Map<string, unknown>[])
    for (const [name, place] of [...places]) if (name.endsWith(inGroup(group))) places.set(anyGroup(name), place);
}

export const listPlace = (name: string): ListPlace | undefined => placeIn(lists, name);
export const keepListPlace = (name: string, place: ListPlace) => keepIn(lists, name, place);

export const foldsOf = (name: string): Record<string, boolean> => folds.get(name) ?? {};
export const keepFolds = (name: string, folded: Record<string, boolean>) => void folds.set(name, folded);

/** What a list's find box looks for, as its list has it. */
export const findOf = <T>(name: string) => placeIn(finds, name) as T | undefined;
export const keepFind = (name: string, find: unknown) => keepIn(finds, name, find);

/** What a place shows goes by another name (a profile renamed, a game moved to another library); `to`: a tab's or a
 *  game's new id, or its own. */
export function renamePlaces(to: (id: string) => string) {
  for (const places of [lists, folds, scrolled, finds] as Map<string, unknown>[])
    for (const [name, place] of [...places]) {
      const now = name.split('|').map(to).join('|');
      if (now === name) continue;
      places.delete(name);
      places.set(now, place);
    }
}

/**
 * `{@attach keepsScroll(name)}` on what scrolls: it comes back as far down as it was left. While its content is still on
 * its way (shorter than that place) it waits for it, until the user scrolls.
 */
export const keepsScroll = attachment((node: HTMLElement, name: string) => {
  let current = name;
  /** Where to go once the content is long enough; null: there, or the user went elsewhere. */
  let wanted: number | null = null;
  /** Where it put it itself: a scroll to anywhere else (a row shown) means the place isn't wanted any more. */
  let put = -1;

  function restore() {
    if (wanted === null) return;
    node.scrollTop = wanted;
    put = node.scrollTop;
    if (node.scrollTop >= wanted - 1) wanted = null;
  }
  const start = () => {
    wanted = placeIn(scrolled, current) ?? 0;
    restore();
  };
  const scroll = () => {
    if (wanted !== null && node.scrollTop === put) return;
    wanted = null;
    keepIn(scrolled, current, node.scrollTop);
  };
  const taken = () => (wanted = null);

  // (the content grows as it is read: its elements come and change size)
  const sizes = new ResizeObserver(restore);
  const watch = () => {
    sizes.disconnect();
    for (const child of node.children) sizes.observe(child);
    restore();
  };
  const children = new MutationObserver(watch);
  children.observe(node, { childList: true });
  watch();
  start();
  node.addEventListener('scroll', scroll, { passive: true });
  for (const by of ['wheel', 'pointerdown', 'keydown']) node.addEventListener(by, taken, { passive: true });
  return {
    update(next: string) {
      if (next === current) return;
      current = next;
      start();
    },
    destroy() {
      sizes.disconnect();
      children.disconnect();
      node.removeEventListener('scroll', scroll);
      for (const by of ['wheel', 'pointerdown', 'keydown']) node.removeEventListener(by, taken);
    },
  };
});
