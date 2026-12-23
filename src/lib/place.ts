/**
 * Where each view and tab was left, for when it shows again: how far it was scrolled, and its list's active and selected
 * rows. VS Code keeps the same for every editor (editorWithViewState.ts) and leaves its hidden views alive; Stroma's are
 * taken out of the page, so their place is kept here, for as long as Stroma runs. The name is the tab's id or the
 * view's, with the game in it where the view shows one's.
 */
import { attachment } from './attach';

/** A list's rows (list.svelte.ts), by key. */
export interface ListPlace {
  focused: string | null;
  selected: string[];
  anchor: string | null;
}

const lists = new Map<string, ListPlace>();
const scrolled = new Map<string, number>();

export const listPlace = (name: string): ListPlace | undefined => lists.get(name);
export const keepListPlace = (name: string, place: ListPlace) => void lists.set(name, place);

/** A place goes by another name (a profile renamed, a game moved to another library), as its tab does. */
export function renamePlaces(to: (name: string) => string) {
  for (const places of [lists, scrolled] as Map<string, unknown>[])
    for (const [name, place] of [...places]) {
      if (to(name) === name) continue;
      places.delete(name);
      places.set(to(name), place);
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

  function restore() {
    if (wanted === null) return;
    node.scrollTop = wanted;
    if (node.scrollTop >= wanted - 1) wanted = null;
  }
  const start = () => {
    wanted = scrolled.get(current) ?? 0;
    restore();
  };
  const scroll = () => wanted === null && scrolled.set(current, node.scrollTop);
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
