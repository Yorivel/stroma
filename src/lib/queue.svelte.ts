/*
 * What asks the user something over the window, one after the other: a question (questions.svelte.ts), a list to pick from
 * (picks.svelte.ts). Two that come at once wait for each other, and the keyboard goes back in between.
 */
import { tick } from 'svelte';

export class Queue<Asked, Reply> {
  /** The one that shows. */
  now = $state.raw<Asked | null>(null);
  #waiting: { asked: Asked; reply: (reply: Reply) => void }[] = [];

  /** Asks it once those before it are answered. */
  ask(asked: Asked): Promise<Reply> {
    return new Promise((reply) => {
      this.#waiting.push({ asked, reply });
      if (this.#waiting.length === 1) this.now = asked;
    });
  }

  /** The user's answer to `asked`; nothing when it has one already. */
  async answer(asked: Asked, reply: Reply): Promise<void> {
    if (this.now !== asked) return;
    this.now = null;
    this.#waiting.shift()?.reply(reply);
    // (the card goes first, and gives the keyboard back: the next one takes it from there)
    await tick();
    this.now ??= this.#waiting[0]?.asked ?? null;
  }
}
