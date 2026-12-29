/*
 * Restoring Lite backups (#133; core: commands/restore.rs): the archives are looked for before anything is restored, and
 * when one can't be had the user is told and decides (RestoreCard.svelte). After the import the mods are made again
 * from the archives on this PC, then from those downloaded (Premium) or as they arrive (a free account). What still
 * waits is on the game's Restore page (RestorePage.svelte).
 */
import { invoke } from '@tauri-apps/api/core';
import { plural } from '#lib/format.ts';
import { load, READING, valueOf, type Loaded } from '#lib/loaded.ts';
import { Queue } from '#lib/queue.svelte.ts';
import { refusedText, toAsk, type Restored, type RestoreCheck, type Wanted } from '#lib/restore.ts';
import type { Game, Tab } from '#lib/types.ts';
import type { Workbench } from './context';
import type { Downloads } from './downloads.svelte';
import type { SignInReason } from './nexusaccount.svelte';
import { bytesTold, shareTold, type Operations, type Tell } from './operations.svelte';

export interface RestoresHost extends Pick<Workbench, 'call' | 'notify'> {
  readonly games: Game[];
  readonly operations: Operations;
  readonly downloads: Pick<Downloads, 'downloadFile'>;
  /** The account is Premium: files download from here. */
  readonly premium: boolean;
  signInFor(reason: SignInReason): Promise<boolean>;
  /** Reads the games and the open list again. */
  refresh(): Promise<void>;
  openTab(tab: Tab): void;
  readonly activeTab: string;
  /** The browser was opened on a page of Nexus Mods. */
  pageOpened(): void;
}

/** What the card shows, and what the user answers (null: Cancel). */
export interface RestoreAsk {
  name: string;
  check: RestoreCheck;
  premium: boolean;
}
export type RestoreAnswer = 'restore' | 'files' | 'look';

/** A backup that may be restored: whether it is a Lite one, and the files the user gave for it. */
export interface Prepared {
  lite: boolean;
  given: string[];
}

const LOOKING = 'restore-look';
export const restoreTask = (game: string) => `restore:${game}`;
export const tabId = (game: string) => `restore-page:${game}`;

export class Restores {
  /** Each open tab's game, by tab id. */
  tabs = $state<Record<string, string>>({});
  /** What still waits, by game, as it was looked for last. */
  checks = $state.raw<Record<string, Loaded<RestoreCheck>>>({});
  /** Why mods couldn't be made again the last time, by game and mod. */
  troubles = $state.raw<Record<string, ReadonlyMap<string, string>>>({});
  /** The card that shows. */
  asks = new Queue<RestoreAsk, RestoreAnswer | null>();
  #host: RestoresHost;

  constructor(host: RestoresHost) {
    this.#host = host;
  }

  runs = (game: string) => this.#host.operations.runs(restoreTask(game));

  tab(game: { id: string; name: string }): Tab {
    const id = tabId(game.id);
    this.tabs[id] = game.id;
    return { id, label: `Restore: ${game.name}`, icon: 'history' };
  }

  /** The tab that was open when Stroma was closed, from its id; null: no such tab, or its game is gone. */
  restored(id: string, games: { id: string; name: string }[]): Tab | null {
    const game = games.find((g) => tabId(g.id) === id);
    return game ? this.tab(game) : null;
  }

  /** Game `old` goes by another id now (it was moved to another library). */
  moved(old: string, id: string) {
    const { [old]: check, ...rest } = this.checks;
    if (check) this.checks = { ...rest, [id]: check };
    if (!(tabId(old) in this.tabs)) return;
    delete this.tabs[tabId(old)];
    this.tabs[tabId(id)] = id;
  }

  /** Looks for what the backup `file` of `name` needs, and asks the user when something is to be known before it goes into
   *  `library`; `again`: the whole import, for Retry. Null: it isn't to be restored. */
  async prepare(
    { file, name, library, again }: { file: string; name: string; library: string; again: () => void },
    given: string[] = [],
  ): Promise<Prepared | null> {
    const host = this.#host;
    const looked = await host.operations.run(
      {
        id: LOOKING,
        title: `Looking for the mods of ${name}`,
        failed: `Couldn't look for the mods of ${name}`,
        again,
        cancel: () => void host.call('cancel_task', { id: LOOKING }),
        asksFirst: true,
      },
      async (tell) => {
        tell('');
        const check = await invoke<RestoreCheck | null>('look_for_restore', { file, library, given });
        return host.operations.stopped(LOOKING) ? null : { check };
      },
    );
    if (!looked) return null;
    const { check } = looked;
    if (!check) return { lite: false, given: [] };
    if (!toAsk(check)) return { lite: true, given };
    const answer = await this.asks.ask({ name, check, premium: host.premium });
    if (answer === null) return null;
    if (answer === 'restore') return { lite: true, given };
    if (answer === 'files')
      given = [...new Set([...given.filter((f) => !check.refused.includes(f)), ...(await this.#pick())])];
    return this.prepare({ file, name, library, again }, given);
  }

  #pick = async () => (await this.#host.call<string[]>('pick_restore_files')) ?? [];

  /** "Choose Files..." on the page. */
  async chooseFiles(game: Game) {
    const given = await this.#pick();
    if (given.length) await this.fill(game, { given });
  }

  /** Makes the mods of `game` that wait again: from the archives on this PC and those `given`, then with `download` from
   *  Nexus Mods. `shows`: its page opens after it, which says what still waits. */
  async fill(
    game: Game,
    { given = [], download = false, shows = false }: { given?: string[]; download?: boolean; shows?: boolean } = {},
  ): Promise<void> {
    const host = this.#host;
    const id = restoreTask(game.id);
    if (host.operations.runs(id)) return;
    const failed = new Map<string, string>();
    let made = 0;
    let refused: string[] = [];
    const restore = async (files: string[], tell: Tell) => {
      const onlyGiven = files !== given; // (a download: nothing else came meanwhile)
      const progress = bytesTold(tell);
      const done = await invoke<Restored>('restore_mods', { game: game.id, given: files, onlyGiven, progress });
      for (const [name, why] of done.failed) failed.set(name, why);
      made += done.made;
      if (files === given) ({ refused } = done);
      return done.left;
    };
    let check: RestoreCheck | null = null;
    const done = await host.operations.run(
      {
        id,
        title: `Restoring the mods of ${game.name}`,
        failed: `Couldn't restore the mods of ${game.name}`,
        again: () => void this.fill(game, { given, download }),
        cancel: () => void host.call('cancel_task', { id }),
      },
      async (tell) => {
        const left = await restore(given, tell);
        if (!left || host.operations.stopped(id)) return true;
        check = await invoke<RestoreCheck | null>('look_for_restore', { game: game.id, given: [] });
        if (!download || !check?.download.length || !(await host.signInFor({ name: game.name, from: 'collection' })))
          return true;
        if (!host.premium) return true;
        // (one file can be several mods')
        const files = [...new Map(check.download.map((m) => [m.nexusFileId, m])).values()];
        for (const [at, m] of files.entries()) {
          if (host.operations.stopped(id)) break;
          const share = (part: number | null) =>
            tell(`${m.name} (${at + 1} of ${files.length})`, (at + (part ?? 0)) / files.length);
          share(0);
          try {
            const path = await this.#download(game, m, { id, tell: (_, part = null) => share(part) });
            if (path) await restore([path], () => {});
          } catch (e) {
            failed.set(m.name, String(e)); // (the others go on)
          }
        }
        return true;
      },
    );
    this.troubles = { ...this.troubles, [game.id]: failed };
    if (made) await host.refresh();
    const now = await this.look(game.id);
    if (!done || !now) return;
    if (!now.mods) return host.notify('info', `The mods of ${game.name} have their files again.`);
    const [name, why] = [...failed][0] ?? [];
    const others = failed.size > 1 ? ` ${failed.size - 1} more failed too.` : '';
    const problem = [name && `${name}: ${why}.${others}`, refusedText(refused)].filter(Boolean).join(' ');
    // (the page says how many still wait)
    if (!problem && (shows || this.shows(game.id))) return;
    host.notify(
      problem ? 'warning' : 'info',
      `${plural(now.mods, 'mod')} of ${game.name} still ${now.mods === 1 ? 'waits for its files' : 'wait for their files'}.`,
      problem,
      this.#showing(game),
    );
  }

  #showing = (game: Game) => ({ label: 'Show', run: () => this.show(game) });

  #download(game: Game, m: Wanted, within?: { id: string; tell: Tell }) {
    const link = `nxm://${game.nexusDomain}/mods/${m.nexusId}/files/${m.nexusFileId}`;
    return this.#host.downloads.downloadFile(game, link, () => void this.get(game, m), { within, name: m.name });
  }

  /** "Download" on a mod of the page: its file downloaded (Premium), else its page, where Mod Manager Download brings it. */
  async get(game: Game, m: Wanted): Promise<void> {
    const host = this.#host;
    if (!(await host.signInFor({ name: m.name, from: 'page' }))) return;
    if (host.premium) {
      const path = await this.#download(game, m);
      if (path) await this.arrived(game, path);
      return;
    }
    void host.call('open_link', { url: `${m.page}?tab=files&file_id=${m.nexusFileId}` });
    host.pageOpened();
  }

  /** A file came from Nexus Mods: the mods that wait for it are made again. False: none does. */
  async arrived(game: Game, path: string): Promise<boolean> {
    const done = await this.#host.call<Restored>('restore_mods', {
      game: game.id,
      given: [path],
      onlyGiven: true,
      progress: shareTold(() => {}),
    });
    if (!done || (!done.made && !done.failed.length)) return false;
    this.troubles = { ...this.troubles, [game.id]: new Map(done.failed) };
    if (done.made) await this.#host.refresh();
    await this.look(game.id);
    for (const [name, why] of done.failed)
      this.#host.notify('warning', `Couldn't restore '${name}' from its download: ${why}.`, '', this.#showing(game));
    return true;
  }

  /** Reads what of `game` still waits. */
  async look(game: string): Promise<RestoreCheck | null> {
    if (this.checks[game]?.state !== 'there') this.checks = { ...this.checks, [game]: READING };
    const read = await load(
      'the mods that wait for their files',
      async () => (await invoke<RestoreCheck | null>('look_for_restore', { game, given: [] }))!,
      () => void this.look(game),
    );
    this.checks = { ...this.checks, [game]: read };
    return valueOf(read) ?? null;
  }

  /** Whether the page of `game` is in front. */
  shows = (game: string) => this.#host.activeTab === tabId(game);

  /** Opens the page of `game` (which is read again whenever it comes to the front). */
  show(game: Game) {
    if (this.shows(game.id)) void this.look(game.id);
    this.#host.openTab(this.tab(game));
  }

  /** After the import of a Lite backup as `id`: its mods get their files, and what is left shows. */
  async imported(id: string, { given }: Prepared) {
    const game = this.#host.games.find((g) => g.id === id);
    if (!game) return;
    await this.fill(game, { given, download: true, shows: true });
    if (valueOf(this.checks[id])?.mods) this.show(game);
  }
}
