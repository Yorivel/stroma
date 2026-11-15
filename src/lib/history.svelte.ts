/**
 * Histories, as VS Code keeps them:
 * - {@link TabHistory}: back and forward through the editor tabs shown (the title bar's arrows): every tab shown is
 *   recorded; going back or forward skips tabs that have been closed since.
 * - {@link InputHistory}: what was typed into an input, walked with Up / Down (base/common/history.ts
 *   HistoryNavigator, base/browser/ui/inputbox/inputBox.ts HistoryInputBox); {@link findHistory} is the find box's.
 */
import { untrack } from 'svelte';

export class TabHistory {
  #visited = $state<string[]>([]);
  #at = $state(0);

  /** Records that tab `id` is shown (nothing when it is the one recorded last, as after going back to it). */
  visit(id: string): void {
    untrack(() => {
      if (!id || this.#visited[this.#at] === id) return;
      this.#visited = [...this.#visited.slice(0, this.#at + 1), id];
      this.#at = this.#visited.length - 1;
    });
  }

  /** The tab one step back (-1) or forward (1) that is still open, made the current step; null when there is none. */
  step(direction: -1 | 1, isOpen: (id: string) => boolean): string | null {
    for (let i = this.#at + direction; i >= 0 && i < this.#visited.length; i += direction) {
      if (isOpen(this.#visited[i])) {
        this.#at = i;
        return this.#visited[i];
      }
    }
    return null;
  }

  /** Whether going back (-1) or forward (1) would find an open tab. */
  can(direction: -1 | 1, isOpen: (id: string) => boolean): boolean {
    const steps = direction < 0 ? this.#visited.slice(0, this.#at) : this.#visited.slice(this.#at + 1);
    return steps.some(isOpen);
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
