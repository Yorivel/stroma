/*
 * The mods' updates looked for by themselves (#81), as VS Code's `extensions.autoCheckUpdates`: every game of Stroma is
 * asked about once a day while Stroma is open and no game runs, and what is new since the last time is told in one
 * notification for all of them. During a game nothing is asked and nothing told: it comes once the game has ended.
 */
import { invoke } from '@tauri-apps/api/core';
import { plural } from '#lib/format.ts';
import { log } from '#lib/log.ts';
import type { DownloadUpdate, Game, ModUpdatesChecked } from '#lib/types.ts';
import type { Workbench } from './context';
import { isWaiting } from './downloads.svelte';

/** What it needs of the workbench besides the shared context. */
export interface ModUpdatesHost extends Workbench {
  readonly games: Game[];
  /** Settings' Mods: Check for Updates. */
  readonly on: boolean;
  /** A game runs, or is being started. */
  readonly playing: boolean;
  /** A game's updates as they are now: Home's counts, and the open game's list. */
  found(game: string, updates: DownloadUpdate[]): void;
  /** Opens the game at its updates. */
  show(game: string): void;
}

/** How long a game's updates are left alone; how often it is looked whether a day has passed (a PC that slept, a game
 *  Nexus couldn't answer for); and how long after the start: the window comes first. */
const DAY = 86_400_000;
const LOOK = 3_600_000;
const FIRST = 20_000;

/** What was found for a game: every file that waits, and the mods whose file is new. */
interface Found {
  game: Game;
  waiting: number[];
  names: string[];
}

export class ModUpdateCheck {
  /** Each game's last check and the files told of (State.toml). */
  checked = $state.raw<Record<string, ModUpdatesChecked>>({});
  #host: ModUpdatesHost;
  #ready = false;
  #at = false;
  /** Found, and not told yet: a game began meanwhile. */
  #untold: Found[] = [];

  constructor(host: ModUpdatesHost) {
    this.#host = host;
  }

  /** Looks from now on; the answer ends it. */
  start(): () => void {
    const first = setTimeout(() => {
      this.#ready = true;
      void this.look();
    }, FIRST);
    const again = setInterval(() => void this.look(), LOOK);
    return () => {
      clearTimeout(first);
      clearInterval(again);
      this.#ready = false;
    };
  }

  /** The user sees these updates now, the game being open: they aren't told as new. */
  seen(game: string, updates: DownloadUpdate[]) {
    const { checked = 0, told = [] } = this.checked[game] ?? {};
    const more = files(updates).filter((id) => !told.includes(id));
    if (more.length) this.checked = { ...this.checked, [game]: { checked, told: [...told, ...more] } };
  }

  /** Asks about each game whose day has passed, unless a game runs, and tells what is new. */
  async look() {
    const host = this.#host;
    if (!this.#ready || this.#at || host.playing) return;
    this.#at = true;
    try {
      const now = Date.now();
      // (a time in the future: the clock was changed)
      const due = (id: string) => {
        const last = this.checked[id]?.checked ?? 0;
        return now - last >= DAY || last > now;
      };
      for (const game of host.on ? host.games.filter((g) => g.nexusDomain && due(g.id)) : []) {
        if (host.playing) break; // (the rest once it has ended)
        try {
          const updates = await invoke<DownloadUpdate[]>('download_updates', { game: game.id, fresh: true });
          if (!host.games.some((g) => g.id === game.id)) continue; // (removed meanwhile)
          // (what is new is known from here on: the open game's list shows it at once, and it is `seen` then)
          const told = this.checked[game.id]?.told ?? [];
          const names = updates.filter((u) => files([u]).some((id) => !told.includes(id))).map((u) => u.modName);
          this.#untold = this.#untold.filter((u) => u.game.id !== game.id);
          this.#untold.push({ game, waiting: files(updates), names });
          this.checked = { ...this.checked, [game.id]: { checked: now, told } };
          host.found(game.id, updates);
        } catch (e) {
          log.warn(`updates of ${game.name}'s mods: ${e}`); // (asked again in an hour)
        }
      }
      if (!host.playing) this.#tell();
    } finally {
      this.#at = false;
    }
  }

  #tell() {
    const untold = this.#untold;
    this.#untold = [];
    if (!untold.length) return;
    const told = untold.map((u) => [u.game.id, { checked: this.checked[u.game.id]?.checked ?? 0, told: u.waiting }]);
    this.checked = { ...this.checked, ...Object.fromEntries(told) };
    const found = untold.filter((u) => u.names.length);
    if (!found.length) return;
    const host = this.#host;
    const have = (n: number) => `${plural(n, 'mod')} ${n === 1 ? 'has' : 'have'} an update`;
    if (found.length === 1) {
      const [{ game, names }] = found;
      const what = names.length === 1 ? `'${names[0]}' has an update` : have(names.length);
      return host.notify('info', `${game.name}: ${what}.`, '', {
        label: 'Show Updates',
        run: () => host.show(game.id),
      });
    }
    const all = found.reduce((n, f) => n + f.names.length, 0);
    host.notify('info', `${have(all)}: ${found.map((f) => `${f.names.length} in ${f.game.name}`).join(', ')}.`, '', {
      label: 'Show Updates...',
      run: () =>
        host.ask({
          title: 'Mods with an Update',
          placeholder: 'Select the game whose updates to show',
          items: found.map((f) => ({ id: f.game.id, label: f.game.name, description: plural(f.names.length, 'mod') })),
          onaccept: ([picked]) => picked && host.show(picked.id),
        }),
    });
  }
}

const files = (updates: DownloadUpdate[]) =>
  updates.flatMap((u) => (isWaiting(u) && u.update.kind === 'available' ? [u.update.fileId] : []));
