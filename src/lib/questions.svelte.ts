/*
 * What Stroma asks the user: one question at a time, each a card over the window (components/Questions.svelte), the
 * next one once it is answered. The interface asks with `confirm` and `choose` (tauri.ts), the core through question.rs:
 * it says that something waits, and gets its answers back here.
 */
import { invoke } from '@tauri-apps/api/core';
import { tick } from 'svelte';
import { log } from './log';

/** A question's parts. */
export interface Question {
  kind: 'info' | 'warning';
  message: string;
  /** What is under it; an empty line starts a paragraph. */
  detail: string;
  /** Its buttons, `&` before the letter Alt picks them with ('&Delete'). */
  buttons: string[];
  /** The one Enter picks, which is the blue one; null: Cancel, for what can't be undone. */
  default: number | null;
  /** Cancel after them; else OK (it only tells something). */
  cancel: boolean;
  /** The box to tick ("Do not ask me again"). */
  checkbox: string | null;
}

/** The button chosen (null: Cancel, OK, Escape or the close button), and whether the box was ticked. */
export interface Reply {
  chosen: number | null;
  checked: boolean;
}

/** A question of the core (question.rs `Shown`). */
type FromCore = Question & { id: number };

export class Questions {
  /** The one that shows. */
  now = $state.raw<Question | null>(null);
  #waiting: { question: Question; reply: (reply: Reply) => void }[] = [];
  /** The core's that are here already. */
  #taken = new Set<number>();

  /** Asks it once those before it are answered. */
  ask(question: Question): Promise<Reply> {
    return new Promise((reply) => {
      this.#waiting.push({ question, reply });
      if (this.#waiting.length === 1) this.now = question;
    });
  }

  /** The user's answer to `question`; nothing when it has one already. */
  async answer(question: Question, reply: Reply): Promise<void> {
    if (this.now !== question) return;
    this.now = null;
    this.#waiting.shift()?.reply(reply);
    // (the card goes first, and gives the keyboard back: the next one takes it from there)
    await tick();
    this.now ??= this.#waiting[0]?.question ?? null;
  }

  /** Asks what waits in the core. */
  async takeFromCore(): Promise<void> {
    try {
      const waiting = await invoke<FromCore[]>('open_questions');
      for (const { id, ...question } of waiting.filter((q) => !this.#taken.has(q.id))) {
        this.#taken.add(id);
        void this.ask(question)
          .then((reply) => invoke('answer_question', { id, ...reply }))
          .catch((e) => log.error(`a question's answer didn't reach the core: ${e}`));
      }
    } catch (e) {
      log.error(`the core's questions couldn't be read: ${e}`);
    }
  }
}

/** The window's. */
export const questions = new Questions();

/** A button's label at its `&`: the text before the letter, the letter, the text after; without one all is `before`. */
export function atLetter(label: string): { before: string; letter: string; after: string } {
  const at = label.indexOf('&');
  if (at < 0 || at + 1 >= label.length) return { before: label, letter: '', after: '' };
  return { before: label.slice(0, at), letter: label[at + 1], after: label.slice(at + 2) };
}
