/*
 * Mods whose files lie where the game doesn't look, though Stroma knows their place now (core: library/put_right.rs): an
 * earlier version installed them before it learned it. Told once for each game opened, with the button that puts them right.
 */
import { plural } from '#lib/format.ts';
import { log } from '#lib/log.ts';
import type { GameView } from '#lib/types.ts';
import type { Target, Workbench } from './context';
import type { ListLock } from './listlock.ts';

export interface PutRightHost {
  /** Calls the core; a failure is the caller's to tell. */
  core<T>(command: string, args?: Record<string, unknown>): Promise<T>;
  notify: Workbench['notify'];
  readonly lock: Pick<ListLock, 'mayChangeFiles'>;
  /** Takes a profile's view the core gave. */
  takeView(view: GameView): Promise<void>;
}

export class PutRight {
  #host: PutRightHost;
  /** The games looked at. */
  #looked = new Set<string>();

  constructor(host: PutRightHost) {
    this.#host = host;
  }

  /** Looks once whether mods of the target's game can be put right, and offers it. */
  async look(target: Target, game: string) {
    if (this.#looked.has(target.game)) return;
    this.#looked.add(target.game);
    let names: string[];
    try {
      names = await this.#host.core<string[]>('misplaced_mods', { game: target.game });
    } catch (e) {
      log.warn(`mods to put right: ${e}`);
      return;
    }
    if (!names.length) return;
    this.#host.notify(
      'warning',
      `${plural(names.length, 'mod')} of ${game} ${names.length === 1 ? 'has' : 'have'} files where the game doesn't look for them. Stroma knows their place now.`,
      '',
      { label: 'Put Them in Place', run: () => void this.#put(target, names) },
      names,
    );
  }

  async #put(target: Target, names: string[]) {
    const { core, notify, takeView, lock } = this.#host;
    if (!(await lock.mayChangeFiles(target, names))) return;
    try {
      const { view, done, failed } = await core<{ view: GameView; done: string[]; failed: string[] }>(
        'put_mods_right',
        { ...target, names },
      );
      await takeView(view);
      if (done.length)
        notify('info', `The files of ${plural(done.length, 'mod')} are in place now.`, '', undefined, done);
      if (failed.length)
        notify('error', `${plural(failed.length, 'mod')} couldn't be put in place.`, failed.join('\n'), {
          label: 'Try Again',
          run: () => void this.#put(target, names),
        });
    } catch (e) {
      notify('error', "The mods couldn't be put in place.", String(e), {
        label: 'Try Again',
        run: () => void this.#put(target, names),
      });
    }
  }
}
