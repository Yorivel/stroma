/**
 * What every list, tree and grid of Stroma does with keys and clicks, as VS Code's one list widget does for all of its
 * own (listWidget.ts, listCommands.ts): which row is active, which are selected, moving, finding by typing. The part
 * draws the rows and says what opening one does; it gives keys to {@link ListState.keydown} and clicks to
 * {@link ListState.click}. The list itself has the focus, never a row (lib/focus.ts `keepsFocus`), and names its active
 * row with `aria-activedescendant`.
 */
import { untrack } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';
import { navigate } from './keys';
import { keepListPlace, listPlace } from './place';
import { TypeAhead } from './tree';

/** What a list is made of. Functions are read when they are needed: what they answer may change. */
export interface ListOptions {
  /** The rows' keys, in order. */
  keys: () => string[];
  /** What typing finds a row by, in the same order. */
  labels?: () => string[];
  /** Several rows can be selected. */
  multiple?: () => boolean;
  /** Moving selects as well (a list whose selected row shows beside it: VS Code's Profiles editor). */
  selectsOnMove?: boolean;
  /** How many rows stand side by side (a grid); default 1. */
  columns?: () => number;
  /** How many rows PageUp and PageDown move by. */
  page?: () => number;
  /** Scrolls row `index` into view. */
  reveal?: (index: number) => void;
  /** Enter on a row. */
  onopen?: (key: string) => void;
  /** The name its place is kept under (lib/place.ts). */
  place?: () => string | undefined;
}

export class ListState {
  /** The active row's key. */
  focused = $state<string | null>(null);
  /** The selected rows' keys. */
  readonly selection = new SvelteSet<string>();
  /** Where a Shift selection starts. */
  anchor: string | null = null;
  #options: ListOptions;
  #typed = new TypeAhead();
  /** Where the active row was: its neighbour takes over when it goes. */
  #at = -1;

  /** Made while its component is (its effects are the component's). */
  constructor(options: ListOptions) {
    this.#options = options;
    $effect(() => {
      const name = options.place?.();
      if (name === undefined) return;
      untrack(() => this.#restore(name));
      return () => keepListPlace(name, { focused: this.focused, selected: [...this.selection], anchor: this.anchor });
    });
    $effect(() => {
      const keys = options.keys();
      untrack(() => this.follow(keys));
    });
  }

  #restore(name: string) {
    const { focused = null, selected = [], anchor = null } = listPlace(name) ?? {};
    this.focused = focused;
    this.anchor = anchor;
    this.select(selected);
    this.#at = focused === null ? -1 : this.#options.keys().indexOf(focused);
  }

  /** The rows are now `keys`: those gone are no longer selected, and the active one's place goes to the row that took it
   *  (explorerService.ts:633: after a deletion the next). No rows at all: they are being read, so nothing is forgotten. */
  follow(keys: string[]) {
    if (!keys.length) return;
    const there = new Set(keys);
    for (const key of this.selection) if (!there.has(key)) this.selection.delete(key);
    if (this.anchor !== null && !there.has(this.anchor)) this.anchor = null;
    if (this.focused === null) return;
    if (!there.has(this.focused)) {
      this.focused = this.#at < 0 ? null : keys[Math.min(this.#at, keys.length - 1)];
      if (this.#options.selectsOnMove && this.focused !== null) this.select([this.focused]);
    }
    this.#at = this.focused === null ? -1 : keys.indexOf(this.focused);
  }

  /** Makes `keys` the only rows selected. */
  select(keys: Iterable<string>) {
    const next = [...keys];
    this.selection.clear();
    for (const key of next) this.selection.add(key);
  }

  /** Makes `key` the active row, scrolled into view. Selected: not touched by default; `alone`: only it; `extend`: from
   *  the anchor to it. */
  focus(key: string, selected?: 'alone' | 'extend') {
    const keys = this.#options.keys();
    const at = keys.indexOf(key);
    this.focused = key;
    this.#at = at;
    const from = selected === 'extend' && this.anchor !== null ? keys.indexOf(this.anchor) : -1;
    if (from >= 0) this.select(keys.slice(Math.min(from, at), Math.max(from, at) + 1));
    else if (selected || this.#options.selectsOnMove) {
      this.select([key]);
      this.anchor = key;
    }
    if (at >= 0) this.#options.reveal?.(at);
  }

  /** Takes `key` into the selection, or out of it. */
  toggle(key: string) {
    if (!this.selection.delete(key)) this.selection.add(key);
    this.anchor = key;
  }

  /** Nothing selected, no row active. */
  clear() {
    this.selection.clear();
    this.focused = null;
    this.#at = -1;
  }

  /** The rows an action on `key` is for: the selection when it is in it, else it alone; in the list's order. */
  picked(key: string): string[] {
    return this.selection.has(key) ? this.#options.keys().filter((k) => this.selection.has(k)) : [key];
  }

  /** A click on row `key` (listWidget.ts MouseController); whether it was a plain one, which does what the part's rows
   *  do on a click. */
  click(e: MouseEvent, key: string): boolean {
    const multiple = this.#options.multiple?.();
    if (multiple && e.ctrlKey) {
      this.focus(key);
      this.toggle(key);
      return false;
    }
    if (multiple && e.shiftKey) {
      this.focus(key, 'extend');
      return false;
    }
    this.focus(key, 'alone');
    return true;
  }

  /** The row a right-click or the menu key is on: selected alone unless it is among those selected
   *  (explorerView.ts onContextMenu). */
  aim(key: string) {
    if (this.selection.has(key)) this.focus(key);
    else this.focus(key, 'alone');
  }

  /** A key in the list (listCommands.ts); whether it was used (its default is prevented then). */
  keydown(e: KeyboardEvent): boolean {
    const used = this.#key(e);
    if (used) e.preventDefault();
    return used;
  }

  #key(e: KeyboardEvent): boolean {
    const { keys: keysNow, labels, columns, page, onopen } = this.#options;
    const keys = keysNow();
    const multiple = !!this.#options.multiple?.();
    const at = this.focused === null ? -1 : keys.indexOf(this.focused);
    const plain = !e.ctrlKey && !e.altKey && !e.metaKey;

    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'a') {
      if (multiple) this.select(keys);
      return true; // (never the browser's: it takes the whole window's text)
    }
    if (e.ctrlKey && e.shiftKey && !e.altKey && e.key === 'Enter' && multiple && at >= 0) {
      this.toggle(keys[at]);
      return true;
    }
    if (!plain) return false;

    const to = this.#target(e.key, at, keys.length, columns?.() ?? 1, page?.() ?? 10);
    if (to !== null) {
      if (e.shiftKey && multiple && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) this.#expand(keys, at, to);
      else if (e.shiftKey) return false;
      else if (keys[to] !== undefined) this.focus(keys[to]);
      return true;
    }
    if (e.key === 'Enter' && !e.shiftKey && at >= 0) {
      this.focus(keys[at], 'alone');
      onopen?.(keys[at]);
      return true;
    }
    if (e.key === 'Escape') return this.#escape(e);
    if (e.key.length === 1 && e.key !== ' ' && labels) {
      const found = this.#typed.find(e.key, at, labels());
      if (found >= 0) this.focus(keys[found]);
      return found >= 0;
    }
    return false;
  }

  /** Where `key` moves from row `at`, or null when it doesn't move. */
  #target(key: string, at: number, count: number, columns: number, page: number): number | null {
    if (!count) return null;
    const within = (to: number) => Math.max(0, Math.min(count - 1, to));
    if (key === 'PageDown') return within(at + page * columns);
    if (key === 'PageUp') return within(at - page * columns);
    if (columns > 1 && at >= 0 && (key === 'ArrowUp' || key === 'ArrowDown')) {
      const to = at + (key === 'ArrowDown' ? columns : -columns);
      return to < 0 ? at : within(to);
    }
    return navigate(key, at, count, {
      orientation: columns > 1 ? 'both' : 'vertical',
      wrap: false,
      start: 'first',
    });
  }

  /** Shift+Up / Down (list.expandSelectionUp / Down: listCommands.ts:221-257): the row moved to joins the selection; one
   *  that is in it already means going back, which takes the row left out. */
  #expand(keys: string[], at: number, to: number) {
    if (at < 0) return this.focus(keys[to], 'alone');
    if (at === to) return;
    this.focus(keys[to]);
    if (this.selection.has(keys[to])) this.selection.delete(keys[at]);
    else this.selection.add(keys[to]);
  }

  /** Escape (list.clear: listCommands.ts:793-818): the selection goes, and the active row too unless several were
   *  selected. In a window it is the window's, which closes. */
  #escape(e: KeyboardEvent): boolean {
    if (!this.selection.size && this.focused === null) return false;
    if ((e.target as Element | null)?.closest('[aria-modal="true"]')) return false;
    const several = this.selection.size > 1;
    this.selection.clear();
    if (!several) this.clear();
    return true;
  }
}
