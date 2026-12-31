/*
 * What Windows is told of the work that goes on (the core's at_work.rs), taken from the one list of it
 * (operations.svelte.ts): the PC stays awake, the taskbar button shows how far it is, and a shutdown waits while texts
 * aren't saved. Work that a shutdown cuts short goes on or is taken back later, so only texts hold one up.
 */
import { stillRunning } from './leaving.ts';
import type { Operation } from './operations.svelte';

export interface AtWork {
  awake: boolean;
  bar: 'none' | 'working' | { done: number };
  /** Why a shutdown has to wait. */
  unsaved: string | null;
}

/** Windows shows no more than 256 letters of the reason. */
const LONGEST_NAME = 200;

/** `inBackground`: a small task of the core or an edit goes on (progress.svelte.ts); `unsaved`: the texts that aren't. */
export function atWork(all: Operation[], inBackground: boolean, unsaved: string[]): AtWork {
  const running = stillRunning(all).filter((o) => !o.asking);
  const known = running.flatMap((o) => (o.progress === null ? [] : [o.progress]));
  const share = known.reduce((sum, p) => sum + p, 0) / running.length;
  const [first] = unsaved;
  return {
    awake: running.length > 0 || inBackground,
    bar: !running.length ? 'none' : !known.length ? 'working' : { done: Math.floor(Math.min(share, 1) * 100) },
    unsaved: !first
      ? null
      : `Changes to ${unsaved.length > 1 ? `${unsaved.length} files` : first.slice(0, LONGEST_NAME)} aren't saved.`,
  };
}
