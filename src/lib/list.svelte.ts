/**
 * What every list, tree and grid of Stroma does with keys and clicks, as VS Code's one list widget does for all of its
 * own (listWidget.ts, listCommands.ts): which row is active, which are selected, moving, finding by typing. The part
 * draws the rows and says what opening one does; it gives keys to {@link ListState.keydown} and clicks to
 * {@link ListState.click}. The list itself has the focus, never a row (lib/focus.ts `keepsFocus`), and names its active
 * row with `aria-activedescendant`.
 */
import { untrack } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';
import { copyText } from './dom';
import { navigate } from './keys';
import { foldsOf, keepFolds, keepListPlace, listPlace } from './place';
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
  /** Where a key moves from row `at` in a grid whose lines aren't all as long (null: it isn't one of them); Shift extends the
   *  selection then with all of them. */
  step?: (key: string, at: number) => number | null;
  /** How many rows PageUp and PageDown move by. */
  page?: () => number;
  /** Scrolls row `index` into view. */
  reveal?: (index: number) => void;
  /** The user went to another row, by a click or the keys (not: it became active by itself, or with a right-click). */
  onmoved?: (key: string) => void;
  /** Enter on a row. */
  onopen?: (key: string) => void;
  /** Rows that don't show now but are still there (in a folded group, left out by a filter): they stay selected. */
  hidden?: () => Iterable<string>;
  /** The row that is active in place of `gone`, which doesn't show any more (its group's, when that folds). */
  heir?: (gone: string) => string | null;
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
  /** The rows as they were: when the active one goes, the next of them takes over. */
  #before: string[] = [];

  /** Made while its component is (its effects are the component's). */
  constructor(options: ListOptions) {
    this.#options = options;
    $effect(() => {
      const name = options.place?.();
      if (name === undefined) return;
      untrack(() => this.#restore(name));
    });
    // (at once, not as it goes: the same list may open in another group of tabs meanwhile)
    $effect(() => {
      const name = options.place?.();
      const place = { focused: this.focused, selected: [...this.selection], anchor: this.anchor };
      if (name !== undefined) keepListPlace(name, place);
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
  }

  /** The rows are now `keys`: those gone are no longer selected, and the active one's place goes to the next that is
   *  left (explorerService.ts:633). No rows at all: they are being read, so nothing is forgotten. */
  follow(keys: string[]) {
    if (!keys.length) return;
    const shown = new Set(keys);
    const there = new Set([...keys, ...(this.#options.hidden?.() ?? [])]);
    for (const key of this.selection) if (!there.has(key)) this.selection.delete(key);
    if (this.anchor !== null && !there.has(this.anchor)) this.anchor = null;
    if (this.focused !== null && !shown.has(this.focused)) {
      this.focused = this.#heir(this.focused, shown);
      if (this.#options.selectsOnMove && this.focused !== null) this.select([this.focused]);
    }
    this.#before = keys;
  }

  #heir(gone: string, shown: Set<string>): string | null {
    const named = this.#options.heir?.(gone);
    if (named != null && shown.has(named)) return named;
    const at = this.#before.indexOf(gone);
    if (at < 0) return null;
    const left = (key: string) => shown.has(key);
    return this.#before.slice(at).find(left) ?? this.#before.slice(0, at).findLast(left) ?? null;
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
    this.#before = keys;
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
  }

  /** The rows an action on `key` is for: the selection when it is in it, else it alone; in the list's order. */
  picked(key: string): string[] {
    return this.selection.has(key) ? this.#options.keys().filter((k) => this.selection.has(k)) : [key];
  }

  /** What the rows an action on `key` is for are called (Copy). */
  names(key: string): string[] {
    const [keys, labels] = [this.#options.keys(), this.#options.labels?.() ?? []];
    return this.picked(key).flatMap((k) => labels[keys.indexOf(k)] ?? []);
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
    this.#options.onmoved?.(key);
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
    const before = this.focused;
    const used = this.#key(e);
    if (used) e.preventDefault();
    if (this.focused !== null && this.focused !== before) this.#options.onmoved?.(this.focused);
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
    // (listCommands has no copy of its own: Search's and Problems' take the rows' text, searchActionsCopy.ts)
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'c' && labels && this.focused !== null) {
      void copyText(this.names(this.focused).join('\r\n'));
      return true;
    }
    if (e.ctrlKey && e.shiftKey && !e.altKey && e.key === 'Enter' && multiple && at >= 0) {
      this.toggle(keys[at]);
      return true;
    }
    if (!plain) return false;

    const stepped = at < 0 ? null : (this.#options.step?.(e.key, at) ?? null);
    if (stepped !== null) {
      if (e.shiftKey && multiple) this.anchor ??= keys[at];
      this.focus(keys[stepped], e.shiftKey && multiple ? 'extend' : undefined);
      return true;
    }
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

/** Which groups of a tree are folded, kept under a name while the tree doesn't show (lib/place.ts). */
export class Folds {
  now = $state.raw<Record<string, boolean>>({});

  constructor(place: () => string) {
    this.now = foldsOf(place());
    $effect(() => {
      const name = place();
      untrack(() => (this.now = foldsOf(name)));
      return () => keepFolds(name, this.now);
    });
  }
}
