/*
 * The Nexus Mods tab's lists as they are asked for (#108): a page at a time, in blocks of what Nexus Mods answers at once.
 * A list is what one question asks (the search, the filters, the order); what was read of it stays for a while, so that
 * turning back or changing tabs asks nothing. Used by the tab (browse.svelte.ts) and by Choose Its Page... (nexuspage.ts).
 */
import { SvelteMap } from 'svelte/reactivity';
import { untrack } from 'svelte';
import { log } from '#lib/log.ts';
import { NEXUS_PAGE } from '#lib/pages.ts';
import type { NexusCard, NexusCards, NexusQuery } from '#lib/types.ts';

/** How long what was read counts as seen a moment ago. */
export const FRESH = 10 * 60_000;
/** How many lists are kept. */
const KEPT = 40;

/** What a list asks, without the place in it. */
export type Question = Omit<NexusQuery, 'offset'>;

/** A list as far as it was read. */
export interface Listing {
  /** What was asked, as it was then: the later blocks ask the same, or the mods between them would move. */
  question: Question;
  /** How many mods it has; null: not known yet. */
  total: number | null;
  /** What was read, by block (0: the first `NEXUS_PAGE` mods). */
  blocks: Record<number, NexusCard[]>;
  /** The blocks on their way. */
  reading: number[];
  /** Why the last one didn't come. */
  failed: string | null;
  /** When it was first asked (ms). */
  since: number;
}

export class NexusLists {
  #lists = new SvelteMap<string, Listing>();
  #ask: (game: string, query: NexusQuery) => Promise<NexusCards>;
  /** The list someone looks at: it doesn't get old under them. */
  #shown = '';

  constructor(ask: (game: string, query: NexusQuery) => Promise<NexusCards>) {
    this.#ask = ask;
  }

  /** The list of `game` kept as `key`. */
  of = (game: string, key: string): Listing | undefined => this.#lists.get(`${game}|${key}`);

  /** Reads what is missing of the mods `from` up to, not including, `to`; one that failed is asked for again with `again`.
   *  `question` counts when the list is new. */
  need(game: string, key: string, question: () => Question, from: number, to: number, again = false) {
    untrack(() => {
      const id = `${game}|${key}`;
      let list = this.#lists.get(id);
      if (!list || (Date.now() - list.since > FRESH && !list.reading.length && id !== this.#shown)) {
        list = { question: question(), total: null, blocks: {}, reading: [], failed: null, since: Date.now() };
        this.#lists.delete(id); // (the newest at the end)
        this.#lists.set(id, list);
        for (const old of [...this.#lists.keys()].slice(0, -KEPT)) this.#lists.delete(old);
      }
      this.#shown = id;
      if (list.failed !== null && !again) return;
      const end = Math.min(to, list.total ?? to);
      for (let block = Math.floor(from / NEXUS_PAGE); block * NEXUS_PAGE < Math.max(end, 1); block++)
        if (!list.blocks[block] && !list.reading.includes(block)) void this.#read(game, id, block);
    });
  }

  async #read(game: string, id: string, block: number) {
    const asked = this.#lists.get(id)!;
    const { since } = asked;
    this.#lists.set(id, { ...asked, reading: [...asked.reading, block], failed: null });
    /** Puts the answer in, unless the list was asked for anew meanwhile. */
    const put = (what: (list: Listing) => Partial<Listing>) => {
      const list = this.#lists.get(id);
      if (list?.since !== since) return;
      this.#lists.set(id, { ...list, reading: list.reading.filter((b) => b !== block), ...what(list) });
    };
    try {
      const found = await this.#ask(game, { ...asked.question, offset: block * NEXUS_PAGE });
      put((list) => ({ total: found.total, blocks: { ...list.blocks, [block]: found.cards } }));
    } catch (e) {
      log.warn(`mods of ${game} on Nexus Mods: ${e}`);
      put(() => ({ failed: String(e) }));
    }
  }

  /** Nobody looks at a list now: the last one can get old too. */
  left = () => void (this.#shown = '');

  /** Forgets what was read of `game` (all games without one): the next look asks again. */
  forget(game?: string) {
    for (const id of [...this.#lists.keys()])
      if (game === undefined || id.startsWith(`${game}|`)) this.#lists.delete(id);
  }

  /** The name a card read this run has. */
  name(game: string, modId: number): string | undefined {
    return untrack(() => {
      for (const [id, list] of this.#lists)
        if (id.startsWith(`${game}|`))
          for (const cards of Object.values(list.blocks)) {
            const found = cards.find((c) => c.modId === modId);
            if (found) return found.name;
          }
      return undefined;
    });
  }
}

/** The mods of `list` from `from` up to `to`, as far as they are there: up to the first one missing. */
export function cardsOf(list: Listing | undefined, from: number, to: number): NexusCard[] {
  const cards: NexusCard[] = [];
  if (!list) return cards;
  for (let at = from; at < to;) {
    const block = list.blocks[Math.floor(at / NEXUS_PAGE)];
    const start = at % NEXUS_PAGE;
    if (!block || start >= block.length) break;
    const some = block.slice(start, start + to - at);
    cards.push(...some);
    at += some.length;
    if (at % NEXUS_PAGE) break; // (the last block)
  }
  return cards;
}
