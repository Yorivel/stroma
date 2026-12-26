/*
 * What a view reads, as it stands: a view never says that there is nothing while it is still read, or after reading
 * failed. LoadState.svelte draws the first two; the view draws what is there, its own words for "nothing" included.
 */
import { log } from '#lib/log.ts';

export type Loaded<T> =
  | { state: 'reading' }
  /** Why it couldn't be read, and reading it again (none: another try can't help). */
  | { state: 'failed'; why: string; retry?: () => void }
  /** `missing`: some of it couldn't be read; why, and reading it again. */
  | { state: 'there'; value: T; missing?: { why: string; retry: () => void } };

export const READING = { state: 'reading' } as const;

/** What needs a game's folder, of a game that isn't on this PC. */
export const notInstalled = (game: { name: string }): Loaded<never> => ({
  state: 'failed',
  why: `${game.name} isn't installed on this PC`,
});

export const there = <T>(value: T): Loaded<T> => ({ state: 'there', value });

/** What is there, else null. */
export const valueOf = <T>(of: Loaded<T>): T | null => (of.state === 'there' ? of.value : null);

/** Reads with `read`; a failure is logged and kept (the view says it), with `retry` to read again. */
export async function load<T>(what: string, read: () => Promise<T>, retry: () => void): Promise<Loaded<T>> {
  try {
    return there(await read());
  } catch (e) {
    log.warn(`${what}: ${e}`);
    return { state: 'failed', why: String(e), retry };
  }
}
