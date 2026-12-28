/*
 * The account's download history of each game (#108): as Stroma keeps it (the core's nexus::history), and the one read of a
 * game's mods for what was downloaded before, which only the user starts. Its cards are the pages as they were last
 * seen; those on the screen are asked for again, so that they are current, and a page that is gone is marked.
 */
import { invoke } from '@tauri-apps/api/core';
import { SvelteMap } from 'svelte/reactivity';
import { untrack } from 'svelte';
import { load, READING, valueOf, type Loaded } from '#lib/loaded.ts';
import { log } from '#lib/log.ts';
import { NEXUS_PAGE } from '#lib/pages.ts';
import type { DownloadHistory, HistoryStep, NexusCard, NexusCards, NexusQuery } from '#lib/types.ts';
import type { Workbench } from './context';
import { FRESH } from './nexuslists.svelte';

/** A page as Nexus Mods has it now: null, it has none any more; undefined, the answer isn't here. */
interface Seen {
  at: number;
  card?: NexusCard | null;
}

export class DownloadHistories {
  /** Each game's, by its id (raw: replaced whole). */
  #kept = $state.raw<Record<string, DownloadHistory | null>>({});
  /** How the reading of each stands. */
  reads = $state.raw<Record<string, Loaded<unknown>>>({});
  /** The pages asked for again, by game and page id. */
  #seen = new SvelteMap<string, Seen>();
  #host: Workbench;

  constructor(host: Workbench) {
    this.#host = host;
  }

  /** The history of `game`; null: no one is signed in; undefined: not read. */
  of = (game: string): DownloadHistory | null | undefined => this.#kept[game];

  /** Its mods, each page as it was seen last. */
  cards(game: string): NexusCard[] {
    return (this.#kept[game]?.cards ?? []).map((card) => {
      const now = this.#seen.get(`${game}|${card.modId}`)?.card;
      return now ? { ...now, downloaded: card.downloaded } : card;
    });
  }

  /** The mods whose page Nexus Mods no longer has. */
  gone = (game: string): Set<number> =>
    new Set(
      (this.#kept[game]?.cards ?? [])
        .map((c) => c.modId)
        .filter((id) => this.#seen.get(`${game}|${id}`)?.card === null),
    );

  /** Reads what Stroma keeps (Nexus Mods isn't asked). */
  async load(game: string) {
    if (untrack(() => !this.#kept[game])) this.reads = { ...this.reads, [game]: READING };
    const read = await load(
      `download history of ${game}`,
      () => invoke<DownloadHistory | null>('nexus_history', { game }),
      () => void this.load(game),
    );
    this.reads = { ...this.reads, [game]: read };
    if (read.state === 'there') this.#kept = { ...this.#kept, [game]: valueOf(read) };
  }

  /** Reads all of the game's mods on Nexus Mods for what was downloaded before, from where that was stopped. */
  async start(game: string) {
    const kept = this.#kept[game];
    if (!kept || kept.reading) return;
    this.#change(game, { reading: kept.stopped ?? [0, 0], stopped: null });
    if (!(await this.#host.call<boolean>('nexus_read_history', { game }))) await this.load(game);
  }

  /** Stops that: it goes on from there the next time. */
  stop = (game: string) => void this.#host.call('nexus_stop_history', { game });

  #change(game: string, what: Partial<DownloadHistory>) {
    const kept = this.#kept[game];
    if (kept) this.#kept = { ...this.#kept, [game]: { ...kept, ...what } };
  }

  /** Something new in the history of `game`. */
  step(game: string, step: HistoryStep) {
    const kept = this.#kept[game];
    if (!kept || kept.account !== step.account) return; // (read when it shows)
    if (step.ended) {
      void this.load(game);
      if (step.failed)
        this.#host.notify('warning', `Your earlier downloads couldn't all be looked up: ${step.failed}`, '', {
          label: 'Go On',
          run: () => void this.start(game),
        });
      return;
    }
    const cards = new Map(kept.cards.map((c) => [c.modId, c]));
    for (const card of step.cards) {
      const before = cards.get(card.modId)?.downloaded ?? '';
      cards.set(card.modId, before > (card.downloaded ?? '') ? { ...card, downloaded: before } : card);
    }
    this.#change(game, { cards: [...cards.values()], ...(step.reading && { reading: step.reading }) });
  }

  /** Asks for the pages of `ids` as they are now, but for those seen a moment ago. A failure leaves them as they were. */
  async freshen(game: string, ids: number[]) {
    const now = Date.now();
    const due = untrack(() => ids.filter((id) => now - (this.#seen.get(`${game}|${id}`)?.at ?? 0) > FRESH));
    for (let at = 0; at < due.length; at += NEXUS_PAGE) {
      const some = due.slice(at, at + NEXUS_PAGE);
      for (const id of some) this.#seen.set(`${game}|${id}`, { ...this.#seen.get(`${game}|${id}`), at: now });
      const query: NexusQuery = { only: some, sort: 'created', offset: 0 };
      try {
        const { cards } = await invoke<NexusCards>('nexus_mods', { game, query });
        const found = new Map(cards.map((c) => [c.modId, c]));
        for (const id of some) this.#seen.set(`${game}|${id}`, { at: now, card: found.get(id) ?? null });
      } catch (e) {
        return void log.warn(`pages of the download history of ${game}: ${e}`);
      }
    }
  }

  /** The next look at the pages of `game` asks again. */
  refresh(game: string) {
    for (const [id, seen] of [...this.#seen]) if (id.startsWith(`${game}|`)) this.#seen.set(id, { ...seen, at: 0 });
  }

  /** Someone else is signed in, or no one: each history is read again when it shows. */
  forget() {
    this.#kept = {};
    this.reads = {};
  }

  /** The name a mod in the history of `game` has. */
  name = (game: string, modId: number) => untrack(() => this.#kept[game]?.cards.find((c) => c.modId === modId)?.name);

  /** A game moved to another library. */
  gameMoved(old: string, id: string) {
    const keys = <T>(record: Record<string, T>): Record<string, T> =>
      Object.fromEntries(Object.entries(record).map(([game, kept]) => [game === old ? id : game, kept]));
    this.#kept = keys(this.#kept);
    this.reads = keys(this.reads);
  }
}
