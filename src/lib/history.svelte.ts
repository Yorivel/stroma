/**
 * Back and forward through the editor tabs shown, as VS Code's editor history (the title bar's arrows): every tab
 * shown is recorded; going back or forward skips tabs that have been closed since.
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
