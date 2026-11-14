/**
 * An input's history, as VS Code's (base/common/history.ts HistoryNavigator, base/browser/ui/inputbox/inputBox.ts
 * HistoryInputBox): the last 100 distinct values, oldest first, with a cursor that Up and Down walk. Adding a value
 * moves it to the end and puts the cursor past the end, where Down clears the input.
 */
export class InputHistory {
  private items: string[] = [];
  /** The cursor: an index into `items`, -1 before the first, `items.length` past the last. */
  private at = 0;

  constructor(private readonly limit = 100) {}

  /** How many values it holds. */
  get size(): number {
    return this.items.length;
  }

  /** Remembers a value (not an empty one) as the newest. */
  add(value: string): void {
    if (!value) return;
    this.items = [...this.items.filter((item) => item !== value), value].slice(-this.limit);
    this.at = this.items.length;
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
