/*
 * The Nexus Mods tab (#87): a game's mods on Nexus Mods as a grid of cards. One source shows at a time (All Mods,
 * Updates, Tracked, Endorsed, Download History), filters narrow it, and the order and search apply on top; each game's
 * choices are remembered in State.toml. Nexus Mods finds and sorts the mods, a page at a time as the user looks
 * (nexuslists.svelte.ts); the Download History is Stroma's own (downloadhistory.svelte.ts, #108). Installed mods, updates,
 * tracking and endorsing come from the Downloads area, so the tab, the Downloads view and the mod list always agree.
 */
import { pictured } from '#lib/adult.ts';
import { invoke } from '@tauri-apps/api/core';
import { byName } from '#lib/format.ts';
import { NEXUS_PAGE, PAGE_SIZE, PAGE_SIZES, pageOf, paged, type Paged } from '#lib/pages.ts';
import { READING, there, type Loaded } from '#lib/loaded.ts';
import type {
  AdultContent,
  BrowseOnly,
  BrowseShow,
  BrowseSort,
  Download,
  HistoryStep,
  NexusBrowseState,
  NexusCard,
  NexusCards,
  Tab,
} from '#lib/types.ts';
import type { Workbench } from './context';
import { DownloadHistories } from './downloadhistory.svelte';
import type { Downloads } from './downloads.svelte';
import { cardsOf, NexusLists, type Question } from './nexuslists.svelte';

/** What the tab needs of the workbench besides the shared context. */
export interface BrowseHost extends Workbench {
  readonly downloads: Downloads;
  /** The shown game's name on Nexus Mods (null: not there, or not known yet). */
  readonly nexusDomain: string | null;
  /** Someone is signed in to Nexus Mods. */
  readonly signedIn: boolean;
  /** Whether someone is, is known: Stroma has just started otherwise. */
  readonly accountKnown: boolean;
  signIn(): void;
  openTab(tab: Tab, preview?: boolean): void;
  /** Shows the right card's mod details (the Downloads view's page of `downloads.open`). */
  showDetails(row: Download, passing: boolean): void;
  /** Whether the right card's mod details show (then they follow the selected card). */
  readonly detailsShown: boolean;
  /** What the account shows of adult content, and reading it again. */
  readonly adult: AdultContent;
  readAdult(): Promise<void>;
  /** Shows a mod: beside the open tab, or in the mod list when that is the open tab. */
  showMod(name: string): void;
}

export const SHOWS: { id: BrowseShow; label: string }[] = [
  { id: 'all', label: 'All Mods' },
  { id: 'updates', label: 'Updates' },
  { id: 'tracked', label: 'Tracked' },
  { id: 'endorsed', label: 'Endorsed' },
  { id: 'history', label: 'Download History' },
];
export const ONLYS: { id: BrowseOnly; label: string }[] = [
  { id: 'notInstalled', label: 'Not Installed' },
  { id: 'installed', label: 'Installed' },
  { id: 'hasUpdate', label: 'Has Update' },
  { id: 'required', label: 'Required by My Mods' },
];
export const SORTS: { id: BrowseSort; label: string }[] = [
  { id: 'endorsements', label: 'Most Endorsed' },
  { id: 'downloads', label: 'Most Downloaded' },
  { id: 'updated', label: 'Last Updated' },
  { id: 'created', label: 'Newest' },
  { id: 'downloaded', label: 'Last Downloaded' },
  { id: 'name', label: 'Name' },
];

/** A game's choices: what shows, how it is narrowed and sorted, and the mods hidden. */
export interface BrowseChoice {
  show: BrowseShow;
  only: BrowseOnly[];
  sort: BrowseSort;
  hidden: number[];
  /** The place each source was left at: the first mod of its page, counted from 0 (so pages of another size, or none, keep it);
   *  missing: the start. */
  places: Partial<Record<BrowseShow, number>>;
}
const DEFAULT: BrowseChoice = { show: 'all', only: [], sort: 'endorsements', hidden: [], places: {} };

/** A card as the tab shows it: the page with what the game's mods say of it. */
export interface BrowseCard extends NexusCard {
  /** The installed mods from the page. */
  installed: string[];
  update: boolean;
  /** Nexus Mods no longer lists the page. */
  gone: boolean;
}

/** What the cards are checked against: the game's mods and the account's lists (null: no one signed in). */
export interface BrowseFacts {
  installed: Map<number, string[]>;
  updates: Set<number>;
  tracked: Set<number> | null;
  endorsed: Set<number> | null;
  /** The pages the game's mods list as required. */
  required: Set<number>;
  /** Pages Nexus Mods no longer lists, as far as Stroma has seen. */
  gone: Set<number>;
}

/** What the tab shows of a list. */
export interface BrowseView {
  cards: BrowseCard[];
  /** How many mods the list has; null: not known (yet). */
  total: number | null;
  /** The page that shows. */
  at: Paged;
  read: Loaded<unknown>;
}

/** The choice as State.toml has it, with unknown names as their defaults. */
export function choiceOf(saved: NexusBrowseState | undefined): BrowseChoice {
  if (!saved) return { ...DEFAULT };
  const show = SHOWS.find((s) => s.id === saved.show)?.id ?? DEFAULT.show;
  const sort = SORTS.find((s) => s.id === saved.sort)?.id ?? DEFAULT.sort;
  const only = ONLYS.filter((o) => saved.only.includes(o.id)).map((o) => o.id);
  // (State.toml can be edited by hand)
  const places = Object.fromEntries(
    Object.entries(saved.places ?? {}).map(([s, first]) => [s, Math.max(0, Math.floor(first) || 0)]),
  );
  return { show, sort, only, hidden: [...saved.hidden], places };
}

/** `only` with `filter` turned on or off; Installed and Not Installed rule each other out. */
export function toggled(only: BrowseOnly[], filter: BrowseOnly): BrowseOnly[] {
  if (only.includes(filter)) return only.filter((o) => o !== filter);
  const other = filter === 'installed' ? 'notInstalled' : filter === 'notInstalled' ? 'installed' : null;
  return [...only.filter((o) => o !== other), filter];
}

/** The cards with the game's facts. */
export const withFacts = (cards: NexusCard[], facts: BrowseFacts): BrowseCard[] =>
  cards.map((c) => ({
    ...c,
    installed: facts.installed.get(c.modId) ?? [],
    update: facts.updates.has(c.modId),
    gone: facts.gone.has(c.modId),
  }));

/** The installed mods whose page is gone: Nexus Mods doesn't find them, so they are shown from what Stroma knows. */
export const goneCards = (facts: BrowseFacts, named: (id: number) => string): BrowseCard[] =>
  withFacts(
    [...facts.installed.keys()]
      .filter((id) => facts.gone.has(id))
      .map((modId) => ({
        modId,
        name: named(modId),
        summary: null,
        author: null,
        version: null,
        endorsements: 0,
        downloads: 0,
        thumbnailUrl: null,
        createdAt: null,
        updatedAt: null,
        downloaded: null,
        tracked: false,
        endorsed: false,
        adult: false,
      })),
    facts,
  );

/** The order asked of Nexus Mods: it doesn't know the day of a download, which only the Download History has. */
export const orderOf = ({ show, sort }: Pick<BrowseChoice, 'show' | 'sort'>): BrowseSort =>
  sort === 'downloaded' && show !== 'history' ? DEFAULT.sort : sort;

/** The orders the source that shows can have. */
export const sortsOf = (show: BrowseShow) => SORTS.filter((s) => s.id !== 'downloaded' || show === 'history');

/** The words of a search Nexus Mods takes: none of one letter. */
export const wordsOf = (search: string) => search.split(/\s+/).filter((w) => [...w].length > 1);

/**
 * What Nexus Mods is asked for `choice` and `search`; null: the account's list isn't known. `key` names the list: what is
 * left out of it (the hidden mods, the installed ones under Not Installed) isn't in it, so that hiding or installing one
 * takes its card away without asking again.
 */
export function questionOf(
  choice: BrowseChoice,
  facts: BrowseFacts,
  search: string,
  showHidden: boolean,
  adult: AdultContent,
): { key: string; question: Question } | null {
  const sets: Set<number>[] = [];
  if (choice.show === 'updates') sets.push(facts.updates);
  if (choice.show === 'tracked' || choice.show === 'endorsed') {
    const list = facts[choice.show];
    if (!list) return null;
    sets.push(list);
  }
  const installed = new Set(facts.installed.keys());
  if (choice.only.includes('installed')) sets.push(installed);
  if (choice.only.includes('hasUpdate')) sets.push(facts.updates);
  if (choice.only.includes('required')) sets.push(facts.required);
  const only = sets.length
    ? [...sets[0]].filter((id) => sets.every((s) => s.has(id))).sort((a, b) => a - b)
    : undefined;
  const without = [
    ...(showHidden ? [] : choice.hidden),
    ...(choice.only.includes('notInstalled') ? facts.installed.keys() : []),
  ];
  const asked = {
    search: wordsOf(search).join(' ').toLowerCase(),
    only,
    // (what is installed shows in any case, in the lists it can be found in)
    ...(!adult.shown && { hideAdult: true, adultToo: only?.filter((id) => installed.has(id)) ?? [] }),
    sort: orderOf(choice) as Question['sort'],
  };
  return {
    key: JSON.stringify([asked, showHidden, choice.only.includes('notInstalled')]),
    question: { ...asked, without: [...new Set(without)] },
  };
}

/** Whether Nexus Mods can't look for `search`: it has words, but none of two letters. */
export const tooShort = (search: string) => !!search.trim() && !wordsOf(search).length;

/** Whether a page shows, as the account has adult content on Nexus Mods; what is installed always does (it is the
 *  user's own by then, and its update has to be found). */
export const allowed = (card: NexusCard, adult: AdultContent, installed: Pick<Set<number>, 'has'>) =>
  !card.adult || adult.shown || installed.has(card.modId);

/** Those of `cards` that `choice` still has (hidden ones too with `showHidden`), in the order they are in. */
export function narrowed(
  cards: BrowseCard[],
  choice: BrowseChoice,
  facts: BrowseFacts,
  showHidden: boolean,
): BrowseCard[] {
  const hidden = new Set(choice.hidden);
  const inSource = (c: BrowseCard) => {
    switch (choice.show) {
      case 'updates':
        return c.update;
      case 'tracked':
        return facts.tracked ? facts.tracked.has(c.modId) : c.tracked;
      case 'endorsed':
        return facts.endorsed ? facts.endorsed.has(c.modId) : c.endorsed;
      case 'history':
        return c.downloaded !== null;
      default:
        return true;
    }
  };
  const passes = (c: BrowseCard) =>
    choice.only.every((o) =>
      o === 'installed'
        ? c.installed.length > 0
        : o === 'notInstalled'
          ? !c.installed.length
          : o === 'hasUpdate'
            ? c.update
            : facts.required.has(c.modId),
    );
  return cards.filter((c) => (showHidden || !hidden.has(c.modId)) && inSource(c) && passes(c));
}

/** The cards of a list Stroma has whole (the Download History) for `choice` and `search`. */
export function rows(
  cards: BrowseCard[],
  choice: BrowseChoice,
  facts: BrowseFacts,
  search: string,
  showHidden: boolean,
): BrowseCard[] {
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  const found = (c: BrowseCard) => {
    const text = `${c.name} ${c.author ?? ''} ${c.summary ?? ''}`.toLowerCase();
    return words.every((w) => text.includes(w));
  };
  return narrowed(cards, choice, facts, showHidden).filter(found).sort(order(choice.sort));
}

/** How `sort` orders cards: most first, newest first (no date last), names A to Z. */
function order(sort: BrowseSort): (a: BrowseCard, b: BrowseCard) => number {
  const names = (a: BrowseCard, b: BrowseCard) => byName(a.name, b.name);
  const date = (key: 'updatedAt' | 'createdAt' | 'downloaded') => (a: BrowseCard, b: BrowseCard) =>
    (b[key] ?? '').localeCompare(a[key] ?? '') || names(a, b);
  switch (sort) {
    case 'downloads':
      return (a, b) => b.downloads - a.downloads || names(a, b);
    case 'updated':
      return date('updatedAt');
    case 'created':
      return date('createdAt');
    case 'downloaded':
      return date('downloaded');
    case 'name':
      return names;
    default:
      return (a, b) => b.endorsements - a.endorsements || names(a, b);
  }
}

/** The tab's id for `game`. */
export const tabId = (game: string) => `nexus:${game}`;

export class NexusBrowse {
  /** Each open tab's game, by tab id. */
  tabs = $state<Record<string, string>>({});
  /** The lists as Nexus Mods answered (Choose Its Page... asks them too). */
  lists = new NexusLists((game, query) => invoke<NexusCards>('nexus_mods', { game, query }));
  histories: DownloadHistories;
  /** The games whose tab was filled: what the account shows and tracks is known. */
  #filled = $state<Record<string, boolean>>({});
  /** With no limit on a page: how many mods of the list that shows are wanted, by game. */
  #wanted = $state<Record<string, { key: string; to: number }>>({});
  /** Each game's choices (from State.toml, then as changed). */
  choices = $state<Record<string, BrowseChoice>>({});
  /** The selected card's page id, by game. */
  selected = $state<Record<string, number | null>>({});
  /** What is searched in the tab, by game (kept while another tab shows). */
  searches = $state<Record<string, string>>({});
  /** The place in a search's results, by game: the sources' own stay as they were left, for when it is cleared. */
  #found = $state<Record<string, { search: string; show: BrowseShow; first: number }>>({});
  /** How many mods a page has, in every game's tab; 0: no limit. */
  perPage = $state(PAGE_SIZE);
  /** Show the hidden mods too (the tab's Show Hidden), by game. */
  showHidden = $state<Record<string, boolean>>({});
  /** The game of each domain (the history's steps name the domain). */
  #domains: Record<string, string> = {};
  #host: BrowseHost;

  constructor(host: BrowseHost) {
    this.#host = host;
    this.histories = new DownloadHistories(host);
  }

  /** The choices from State.toml. */
  restore(saved: Record<string, NexusBrowseState> | undefined, perPage: number | undefined) {
    if (perPage !== undefined && PAGE_SIZES.includes(perPage)) this.perPage = perPage;
    this.choices = Object.fromEntries(Object.entries(saved ?? {}).map(([game, s]) => [game, choiceOf(s)]));
  }

  /** The choices for State.toml. */
  saved(): Record<string, NexusBrowseState> {
    return Object.fromEntries(
      Object.entries(this.choices).map(([game, c]) => [game, { ...c, only: [...c.only], places: { ...c.places } }]),
    );
  }

  /** A game moved to another library: its new id in all that is kept for it. */
  gameMoved(old: string, id: string) {
    const keys = <T>(record: Record<string, T>): Record<string, T> =>
      Object.fromEntries(Object.entries(record).map(([game, kept]) => [game === old ? id : game, kept]));
    this.tabs = Object.fromEntries(
      Object.entries(this.tabs).map(([tab, game]) => (game === old ? [tabId(id), id] : [tab, game])),
    );
    this.histories.gameMoved(old, id);
    this.lists.forget(old);
    this.#filled = keys(this.#filled);
    this.choices = keys(this.choices);
    this.searches = keys(this.searches);
    this.#found = keys(this.#found);
    this.selected = keys(this.selected);
    this.showHidden = keys(this.showHidden);
    for (const [domain, game] of Object.entries(this.#domains)) if (game === old) this.#domains[domain] = id;
  }

  choice(game: string): BrowseChoice {
    return this.choices[game] ?? DEFAULT;
  }

  /** Changes a game's choice. Other filters or another order make other pages: each source starts at its first. */
  choose(game: string, change: Partial<BrowseChoice>) {
    const now = this.choice(game);
    const others =
      (change.sort !== undefined && change.sort !== now.sort) ||
      (change.only !== undefined && [...change.only].sort().join() !== [...now.only].sort().join());
    if (others) delete this.#found[game];
    this.choices[game] = { ...now, places: others ? {} : now.places, ...change };
  }

  /** Where the tab of `game` was left in what it shows for `search` ({@link BrowseChoice.places}; there may be fewer now). */
  firstOf(game: string, search: string): number {
    const { show, places } = this.choice(game);
    if (!search) return places[show] ?? 0;
    const found = this.#found[game];
    return found?.search === search && found.show === show ? found.first : 0;
  }

  /** Goes to the page of it with mod `first`. */
  goTo(game: string, search: string, first: number) {
    const { show, places } = this.choice(game);
    if (search) this.#found[game] = { search, show, first };
    else this.choose(game, { places: { ...places, [show]: first } });
  }

  /** Opens the open game's tab. */
  async open() {
    const host = this.#host;
    const game = host.current?.game;
    if (!game) return;
    if (!host.nexusDomain) return void host.notify('info', `Nexus Mods doesn't list ${game.name}.`);
    host.openTab(this.#tab(game));
    await this.#fill(host.nexusDomain, game.id);
  }

  #tab(game: { id: string; name: string }): Tab {
    const id = tabId(game.id);
    this.tabs[id] = game.id;
    return { id, label: `Nexus Mods: ${game.name}`, icon: 'globe' };
  }

  /** Reads what the tab of the open game's lists go by: the account's settings and lists, and the updates. */
  async #fill(domain: string, game: string) {
    const host = this.#host;
    const { downloads } = host;
    this.#domains[domain] = game;
    if (!host.accountKnown) return; // (`accountChanged` comes with it)
    if (downloads.game !== game) void downloads.load(); // (updates and installed pages come from there)
    if (downloads.tracked === null) void downloads.loadTracked(game, false);
    if (downloads.endorsed === null) void downloads.loadEndorsed(game);
    void this.histories.load(game);
    // (known before the first list is asked for: another answer would ask for it a second time)
    await host.readAdult();
    this.#filled[game] = true;
  }

  /** Someone else signed in, or out: what the open tabs show is read again. */
  accountChanged() {
    this.histories.forget();
    this.lists.forget();
    const { current, nexusDomain } = this.#host;
    const game = current?.game.id;
    this.#filled = {};
    if (game && nexusDomain && Object.values(this.tabs).includes(game)) void this.#fill(nexusDomain, game);
  }

  /** The tab of a game that was open when Stroma was closed, from its id: read when it first shows (`shown`). Null: no
   *  game's, or the game is gone. */
  restored(id: string, games: { id: string; name: string }[]): Tab | null {
    const game = games.find((g) => tabId(g.id) === id);
    return game ? this.#tab(game) : null;
  }

  /** Tab `id` shows: one that came back with the start is read now, once its game is the one shown. */
  shown(id: string) {
    const { current, nexusDomain } = this.#host;
    const game = this.tabs[id];
    if (game && nexusDomain && current?.game.id === game && !this.#filled[game]) void this.#fill(nexusDomain, game);
  }

  /** What Nexus Mods is asked for what the tab of `game` shows; null: nothing (the history, a list that isn't known). */
  #question(game: string, search: string) {
    const choice = this.choice(game);
    if (choice.show === 'history') return null;
    return questionOf(choice, this.facts(), search, !!this.showHidden[game], this.#host.adult);
  }

  /** The mods of a list of `total` that show: the page the tab was left at. */
  #range(game: string, search: string, key: string, total: number | null): Paged {
    const size = this.perPage;
    const page = pageOf(this.firstOf(game, search), size);
    if (size) {
      const from = (page - 1) * size;
      return total === null ? { page, pages: page, from, to: from + size } : paged(total, size, page);
    }
    const wanted = this.#wanted[game]?.key === key ? this.#wanted[game].to : NEXUS_PAGE;
    return { page: 1, pages: 1, from: 0, to: Math.min(wanted, total ?? wanted) };
  }

  /** Reads what the tab of `game` shows, as far as it isn't there; `again`: also what just failed. */
  look(game: string, search: string, again = false) {
    if (!this.#filled[game] || this.#host.current?.game.id !== game || tooShort(search)) return;
    const asked = this.#question(game, search);
    if (!asked) return;
    const { key, question } = asked;
    const { from, to } = this.#range(game, search, key, this.lists.of(game, key)?.total ?? null);
    this.lists.need(game, key, () => question, from, to, again);
  }

  /** Cards came into view: the next ones are read near the end of a list without pages, and those of the history as they
   *  are now. */
  cardsShown(game: string, search: string, cards: BrowseCard[]) {
    if (this.choice(game).show === 'history')
      return void this.histories.freshen(
        game,
        cards.map((c) => c.modId),
      );
    if (this.perPage) return;
    const { cards: all, at, total } = this.view(game, search);
    const key = this.#question(game, search)?.key;
    if (key && total !== null && at.to < total && cards.at(-1)?.modId === all.at(-1)?.modId)
      this.#wanted[game] = { key, to: at.to + NEXUS_PAGE };
  }

  /** Reads what the tab of `game` shows again: the round arrow. */
  refresh(game: string) {
    this.#host.downloads.refreshLists();
    void this.#host.readAdult();
    this.lists.forget(game);
    this.histories.refresh(game);
    void this.histories.load(game);
  }

  /** Something new in a download history (the core's `nexus-history` event). */
  step(step: HistoryStep) {
    const game = this.#domains[step.domain];
    if (game) this.histories.step(game, step);
  }

  /** The facts the open game's cards are checked against. */
  facts(): BrowseFacts {
    const { current, downloads } = this.#host;
    const installed = new Map<number, string[]>();
    const required = new Set<number>();
    for (const e of current?.entries ?? []) {
      if (e.isSeparator) continue;
      if (e.nexusId != null) installed.set(e.nexusId, [...(installed.get(e.nexusId) ?? []), e.name]);
      for (const r of e.requirements ?? []) if (r.nexusId != null) required.add(r.nexusId);
    }
    const byName = new Map([...installed].flatMap(([id, names]) => names.map((n) => [n, id] as const)));
    const updates = new Set<number>();
    for (const u of Object.values(downloads.updates)) {
      const id = byName.get(u.modName);
      if (id !== undefined && u.update.kind === 'available') updates.add(id);
    }
    // (the pages read for the mod list say so)
    const gone = this.histories.gone(current?.game.id ?? '');
    for (const { modId, status } of Object.values(downloads.pages))
      if (status && status !== 'published') gone.add(modId);
    return {
      installed,
      updates,
      gone,
      tracked: downloads.tracked ? downloads.trackedIds : null,
      endorsed: downloads.endorsed,
      required,
    };
  }

  /** What the tab of `game` shows. */
  view(game: string, search: string): BrowseView {
    const nothing = { cards: [], total: null, at: paged(0, this.perPage, 1) };
    if (this.#host.current?.game.id !== game || !this.#filled[game]) return { ...nothing, read: READING };
    const facts = this.facts();
    const choice = this.choice(game);
    const showHidden = !!this.showHidden[game];
    const { adult } = this.#host;
    if (choice.show === 'history') {
      const read = this.histories.reads[game] ?? READING;
      if (!this.histories.of(game)) return { ...nothing, read };
      const kept = this.histories.cards(game).filter((c) => allowed(c, adult, facts.installed));
      const all = rows(withFacts(kept, facts), choice, facts, search, showHidden);
      const at = paged(all.length, this.perPage, pageOf(this.firstOf(game, search), this.perPage));
      return { cards: all.slice(at.from, at.to), total: all.length, at, read };
    }
    const asked = this.#question(game, search);
    if (!asked || tooShort(search)) return { ...nothing, total: 0, read: there(null) };
    const list = this.lists.of(game, asked.key);
    const at = this.#range(game, search, asked.key, list?.total ?? null);
    const found = withFacts(cardsOf(list, at.from, at.to), facts);
    const cards = narrowed(found, choice, facts, showHidden);
    let total = list?.total ?? null;
    if (total !== null) {
      total -= found.length - cards.length;
      // (at the end of the installed ones: those Nexus Mods can't find any more)
      if (choice.show === 'all' && choice.only.join() === 'installed' && !search && at.to >= list!.total!) {
        const { pages } = this.#host.downloads;
        const gone = goneCards(facts, (id) => pages[id]?.name ?? facts.installed.get(id)?.[0] ?? `Mod ${id}`);
        cards.push(...gone);
        total += gone.length;
      }
    }
    const read: Loaded<unknown> = list?.failed
      ? { state: 'failed', why: list.failed, retry: () => this.look(game, search, true) }
      : !list || list.total === null || list.reading.length
        ? READING
        : there(null);
    return { cards, total, at, read };
  }

  /** Whether the lists leave adult mods out, as the account does on Nexus Mods. */
  adultHidden = $derived.by(() => !this.#host.adult.shown);

  /** The account's part of the tab needs a sign-in. */
  signedIn = $derived.by(() => this.#host.signedIn);
  signIn = () => this.#host.signIn();

  /** The name a card of `game` has, wherever it was seen. */
  cardName = (game: string, modId: number) => this.lists.name(game, modId) ?? this.histories.name(game, modId);

  /** A card's picture: none for an adult mod whose pictures the account doesn't show. */
  picture(card: NexusCard): string | null {
    return pictured(card, this.#host.adult).thumbnailUrl;
  }

  /** A card as the Downloads area's row: its page in the right card, its menu. */
  row(card: BrowseCard): Download {
    const downloaded = this.#host.downloads.view?.downloads.find((d) => d.modId === card.modId);
    return (
      downloaded ?? {
        key: `browse:${card.modId}`,
        modId: card.modId,
        name: card.name,
        archives: [],
        installed: card.installed.map((name) => ({ name, version: card.version, fileId: null })),
      }
    );
  }

  /** Selects a card; while the right card shows mod details, they follow. */
  select(game: string, card: BrowseCard) {
    this.selected[game] = card.modId;
    if (this.#host.detailsShown) this.#show(this.row(card), card.modId, true);
  }

  /** Shows a card's page in the right card (its Details, Browse). */
  details(card: BrowseCard) {
    this.#show(this.row(card), card.modId);
  }

  /** Shows a mod's page there by its number (a collection's mod). */
  page(modId: number, name: string) {
    this.#show(this.#host.downloads.rowOf(modId, name), modId);
  }

  #show(row: Download, modId: number, passing = false) {
    const downloads = this.#host.downloads;
    downloads.browse(row);
    downloads.readPage(modId);
    this.#host.showDetails(row, passing);
  }

  /** What a card's button does: Update; Show Mod when installed; Install (one main file) or Browse (several,
   *  or not known yet: its files show in the right card). */
  action(card: BrowseCard): 'update' | 'show' | 'install' | 'browse' {
    if (card.update) return 'update';
    if (card.installed.length) return 'show';
    const files = this.#host.downloads.files[card.modId];
    return files && files.filter((f) => f.category === 'MAIN').length === 1 ? 'install' : 'browse';
  }

  /** What the button of a mod that isn't downloaded says (as on its page). */
  getLabel = $derived.by(() => this.#host.downloads.getLabel);

  /** What runs on a card's mod now. */
  doing = (card: BrowseCard) => this.#host.downloads.doing({ modId: card.modId });

  /** A card as it is dragged into the mod list. */
  dragged = (card: BrowseCard) => (card.gone ? null : this.#host.downloads.dragged([this.row(card)]));

  /** Runs a card's button. */
  act(card: BrowseCard) {
    const host = this.#host;
    const downloads = host.downloads;
    switch (this.action(card)) {
      case 'update': {
        const row = downloads.view?.downloads.find((d) => d.modId === card.modId);
        if (row) void downloads.update(row);
        else this.details(card);
        return;
      }
      case 'show':
        return host.showMod(card.installed[0]);
      case 'install':
        return void downloads.getMod(card.modId);
      default:
        return this.details(card);
    }
  }

  /** Hides a card from the tab, or shows it again. */
  setHidden(game: string, modId: number, hidden: boolean) {
    const now = this.choice(game).hidden.filter((id) => id !== modId);
    this.choose(game, { hidden: hidden ? [...now, modId] : now });
  }
}
