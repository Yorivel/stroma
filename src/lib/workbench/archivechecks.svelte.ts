/*
 * The mods an import brought against the archives they came from (core: commands/archive_check.rs, #121): starts by
 * itself after an import, runs beside everything else, goes on where it was stopped, and is told in the import's report
 * (importreport.ts).
 */
import { invoke } from '@tauri-apps/api/core';
import { plural } from '#lib/format.ts';
import { checkInShort, type ArchiveCheck } from '#lib/importreport.ts';
import type { Game } from '#lib/types.ts';
import type { Workbench } from './context';
import { bytesTold, type Operations } from './operations.svelte';

export interface ArchiveChecksHost extends Pick<Workbench, 'call' | 'notify'> {
  readonly operations: Operations;
  showReport(game: string): void;
}

/** The running comparison of `game`'s mods. */
export const compareTask = (game: string) => `compare:${game}`;

export class ArchiveChecks {
  /** What is known, by game. */
  of = $state.raw<Record<string, ArchiveCheck>>({});
  #host: ArchiveChecksHost;

  constructor(host: ArchiveChecksHost) {
    this.#host = host;
  }

  runs = (game: string) => this.#host.operations.runs(compareTask(game));

  #set(game: string, check: ArchiveCheck) {
    this.of = { ...this.of, [game]: check };
  }

  /** Reads what is known of `game`'s mods; what couldn't be compared this time stays named. */
  async read(game: string): Promise<ArchiveCheck | null> {
    const check = await this.#host.call<ArchiveCheck>('archive_check', { game });
    if (!check) return null;
    const failed = (this.of[game]?.failed ?? []).slice(0, check.left);
    this.#set(game, { ...check, failed, left: check.left - failed.length });
    return check;
  }

  /** Compares the mods that weren't yet; one message at the end, and only when something was found. */
  async compare(game: Game): Promise<void> {
    if (this.runs(game.id)) return;
    const known = await this.read(game.id);
    const count = known && known.left;
    if (!count || this.runs(game.id)) return;
    const host = this.#host;
    const done = await host.operations.run(
      {
        id: compareTask(game.id),
        title: `Comparing ${plural(count, 'mod')} of ${game.name} with ${count === 1 ? 'its archive' : 'their archives'}`,
        failed: `Couldn't compare the mods of ${game.name} with their archives`,
        again: () => void this.compare(game),
        cancel: () => void host.call('cancel_task', { id: compareTask(game.id) }),
      },
      (tell) => invoke<ArchiveCheck>('compare_archives', { game: game.id, progress: bytesTold(tell) }),
    );
    if (!done) return void (await this.read(game.id)); // (as far as it came)
    this.#set(game.id, done);
    const short = checkInShort(done);
    if (!short || done.stopped) return;
    host.notify('info', `The mods of ${game.name} are compared with their archives. ${short}`, '', {
      label: 'Show Report',
      run: () => host.showReport(game.id),
    });
  }

  /** The files of the mods `names` that aren't their archives' are the user's own edits from here on. */
  async keep(game: string, names: string[]): Promise<void> {
    const check = await this.#host.call<ArchiveCheck>('keep_differences', { game, names });
    if (check) this.#set(game, { ...check, failed: this.of[game]?.failed ?? [] });
  }

  /** Game `old` goes by another id now (it was moved to another library). */
  moved(old: string, id: string) {
    const { [old]: check, ...rest } = this.of;
    if (check) this.of = { ...rest, [id]: check };
  }
}
