/**
 * Histories, as VS Code keeps them:
 * - {@link TabHistory}: back and forward through the editor tabs shown and the mods shown beside them (the title bar's
 *   arrows): going back or forward skips tabs that have been closed since, and mods that are gone.
 * - {@link InputHistory}: what was typed into an input, walked with Up / Down (base/common/history.ts
 *   HistoryNavigator, base/browser/ui/inputbox/inputBox.ts HistoryInputBox); {@link findHistory} is the find box's.
 */
import { untrack } from 'svelte';

/** A place of the workbench: the tab shown, and the mod in the Mod view beside it ('': none; null: not known yet, its
 *  game is still being read). */
export interface Place {
  tab: string;
  mod: string | null;
  /** The group of tabs it was in. */
  group?: number;
}

export class TabHistory {
  /** `passing`: a mod that only showed because the selection went by it. */
  #visited = $state.raw<(Place & { passing: boolean })[]>([]);
  #at = $state(0);

  /** Records the place shown (nothing when it is the one recorded last, as after going back to it). Of the mods the
   *  selection passes (`passing`) only the last is kept; closing the Mod view (no mod any more, the tab the same) takes the
   *  mods out: going back is among the tabs again. `covered`: the Mod view is open but doesn't show (another view is in
   *  front of it, or its mod is gone), which is no closing. */
  visit({ tab, mod, group }: Place, passing = false, covered = false): void {
    untrack(() => {
      if (!tab) return;
      const now = this.#visited[this.#at];
      // (another tab, the mod still the one shown before: it wasn't picked there, so the one picked there takes its place)
      const place = { tab, mod, group, passing: passing || (now?.tab !== tab && now?.mod === mod) };
      if (now?.tab === tab && now.group === group) {
        if (mod === null || mod === now.mod || (covered && now.mod !== null)) return;
        if (now.mod === null || (passing && now.passing))
          return void (this.#visited = this.#visited.with(this.#at, place));
        if (!mod) return this.#change((p) => ({ ...p, mod: '' }));
      }
      this.#visited = [...this.#visited.slice(0, this.#at + 1), place];
      this.#at = this.#visited.length - 1;
    });
  }

  /** A mod goes by another name. */
  rename(mod: string, now: string): void {
    untrack(() => this.#change((p) => (p.mod === mod ? { ...p, mod: now } : p)));
  }

  /** A mod is gone: its places are their tabs without a mod. */
  forget(mod: string): void {
    untrack(() => this.#change((p) => (p.mod === mod ? { ...p, mod: '' } : p)));
  }

  /** Changes every place; those that are the same as the one before them then are one. */
  #change(to: (place: Place & { passing: boolean }) => Place & { passing: boolean }) {
    const places = this.#visited.map(to);
    const same = (i: number) =>
      i > 0 && (['tab', 'mod', 'group'] as const).every((of) => places[i][of] === places[i - 1][of]);
    this.#at -= places.filter((_, i) => i <= this.#at && same(i)).length;
    this.#visited = places.filter((_, i) => !same(i));
  }

  /** The place one step back (-1) or forward (1) that is still there, made the current step; null when there is none. */
  step(direction: -1 | 1, isThere: (place: Place) => boolean): Place | null {
    for (let i = this.#at + direction; i >= 0 && i < this.#visited.length; i += direction) {
      if (isThere(this.#visited[i])) {
        this.#at = i;
        return this.#visited[i];
      }
    }
    return null;
  }

  /** The place gone to is in this group now: its own has closed, or doesn't have the tab any more. */
  isIn(group: number): void {
    untrack(() => (this.#visited = this.#visited.map((p, i) => (i === this.#at ? { ...p, group } : p))));
  }

  /** Whether going back (-1) or forward (1) would find a place. */
  can(direction: -1 | 1, isThere: (place: Place) => boolean): boolean {
    const steps = direction < 0 ? this.#visited.slice(0, this.#at) : this.#visited.slice(this.#at + 1);
    return steps.some(isThere);
  }
}

/**
 * An input's history, as VS Code's (base/common/history.ts HistoryNavigator, base/browser/ui/inputbox/inputBox.ts
 * HistoryInputBox): the last 100 distinct values, oldest first, with a cursor that Up and Down walk. Adding a value
 * moves it to the end and puts the cursor past the end, where Down clears the input.
 */
export class InputHistory {
  private items: string[] = [];
  /** The cursor: an index into `items`, -1 before the first, `items.length` past the last. */
  private at = 0;
  /** Called when a value is added (to remember the history: State.toml). */
  onchange?: () => void;

  constructor(private readonly limit = 100) {}

  /** The values, oldest first. */
  values(): string[] {
    return [...this.items];
  }

  /** Puts back values remembered earlier (oldest first), with the cursor past the newest. */
  restore(values: string[]): void {
    this.items = [...new Set(values.filter(Boolean))].slice(-this.limit);
    this.at = this.items.length;
  }

  /** How many values it holds. */
  get size(): number {
    return this.items.length;
  }

  /** Remembers a value (not an empty one) as the newest. */
  add(value: string): void {
    if (!value) return;
    this.items = [...this.items.filter((item) => item !== value), value].slice(-this.limit);
    this.at = this.items.length;
    this.onchange?.();
  }

  /** Up: the value to show instead of `value` (which is remembered first, as typed text is not lost). */
  showPrevious(value: string): string {
    if (!this.items.includes(value)) this.add(value);
    let previous = this.back();
    if (previous !== null && previous === value) previous = this.back();
    return previous ?? value;
  }

  /** Down: the value to show instead of `value`; past the newest, an empty input. */
  showNext(value: string): string {
    if (!this.items.includes(value)) this.add(value);
    let next = this.forward();
    if (next !== null && next === value) next = this.forward();
    return next ?? '';
  }

  private current(): string | null {
    return this.at >= 0 && this.at < this.items.length ? this.items[this.at] : null;
  }

  /** HistoryNavigator.previous(), or first() when that has nothing (getPreviousValue). */
  private back(): string | null {
    const position = this.current() === null ? -1 : this.at;
    if (position !== 0) {
      this.at = Math.max(this.at - 1, -1);
      const value = this.current();
      if (value !== null) return value;
    }
    this.at = 0;
    return this.current();
  }

  private forward(): string | null {
    this.at = Math.min(this.at + 1, this.items.length);
    return this.current();
  }
}

/** What was searched, shared by every find box (findWidgetSearchHistory.ts: one for the window). */
export const findHistory = new InputHistory();
