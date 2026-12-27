/*
 * The Nexus Mods tab (#87): a game's mods on Nexus Mods as a grid of cards, from its catalogue (the core's
 * nexus::browse: every page of the game with what the account did with it, scanned when the tab opens and the last
 * scan is a day old). One source shows at a time (All Mods, Updates, Tracked, Endorsed, Download History), filters
 * narrow it, and the order and search apply on top; each game's choices are remembered in State.toml. Installed
 * mods, updates, tracking and endorsing come from the Downloads area, so the tab, the Downloads view and the mod list
 * always agree.
 */
import { invoke } from '@tauri-apps/api/core';
import { byName } from '#lib/format.ts';
import { PAGE_SIZE, PAGE_SIZES } from '#lib/pages.ts';
import { load, READING, valueOf, type Loaded } from '#lib/loaded.ts';
import type {
  AdultContent,
  BrowseOnly,
  BrowseShow,
  BrowseSort,
  Catalogue,
  Download,
  NexusBrowseState,
  NexusCard,
  ScanStep,
  Tab,
} from '#lib/types.ts';
import type { Workbench } from './context';
import type { Downloads } from './downloads.svelte';

/** What the tab needs of the workbench besides the shared context. */
export interface BrowseHost extends Workbench {
  readonly downloads: Downloads;
  /** The shown game's name on Nexus Mods (null: not there, or not known yet). */
  readonly nexusDomain: string | null;
  openTab(tab: Tab, preview?: boolean): void;
  /** Shows the right card's mod details (the Downloads view's page of `downloads.open`). */
  showDetails(): void;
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

/** A card as the tab shows it: the catalogue's page with what the game's mods say of it. */
export interface BrowseCard extends NexusCard {
  /** The installed mods from the page. */
  installed: string[];
  update: boolean;
  /** Installed, but Nexus Mods no longer lists the page (after a whole scan). */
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

/** The catalogue's cards with the game's facts, and installed pages Nexus Mods no longer lists (`whole`: the last
 *  scan read every page, so a page missing from it is gone). */
export function withFacts(cards: NexusCard[], facts: BrowseFacts, whole: boolean, named: (id: number) => string) {
  const known = new Set(cards.map((c) => c.modId));
  const shown: BrowseCard[] = cards.map((c) => ({
    ...c,
    installed: facts.installed.get(c.modId) ?? [],
    update: facts.updates.has(c.modId),
    gone: false,
  }));
  if (!whole) return shown;
  for (const [modId, installed] of facts.installed)
    if (!known.has(modId))
      shown.push({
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
        installed,
        update: facts.updates.has(modId),
        gone: true,
      });
  return shown;
}

/** Whether a page shows, as the account has adult content on Nexus Mods; what is installed always does (it is the
 *  user's own by then, and its update has to be found). */
export const allowed = (card: NexusCard, adult: AdultContent, installed: Pick<Set<number>, 'has'>) =>
  !card.adult || adult.shown || installed.has(card.modId);

/** The cards the tab shows for `choice` and `search` (hidden ones too with `showHidden`). */
export function rows(
  cards: BrowseCard[],
  choice: BrowseChoice,
  facts: BrowseFacts,
  search: string,
  showHidden: boolean,
): BrowseCard[] {
  const hidden = new Set(choice.hidden);
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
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
  const found = (c: BrowseCard) => {
    const text = `${c.name} ${c.author ?? ''} ${c.summary ?? ''}`.toLowerCase();
    return words.every((w) => text.includes(w));
  };
  const shown = cards.filter((c) => (showHidden || !hidden.has(c.modId)) && inSource(c) && passes(c) && found(c));
  return shown.sort(order(choice.sort));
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
  /** Each game's catalogue as read (raw: replaced whole). */
  catalogues = $state.raw<Record<string, Catalogue>>({});
  /** How the reading of each game's catalogue stands. */
  reads = $state<Record<string, Loaded<unknown>>>({});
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
  /** The domain of each game a scan step is for (steps name the domain). */
  #domains: Record<string, string> = {};
  #host: BrowseHost;

  constructor(host: BrowseHost) {
    this.#host = host;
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
    this.catalogues = keys(this.catalogues);
    this.reads = keys(this.reads);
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

  /** Opens the open game's tab: its catalogue at once, then a scan when it is stale. */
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

  /** Reads what the tab of the open game shows. */
  async #fill(domain: string, game: string) {
    const downloads = this.#host.downloads;
    void this.#host.readAdult();
    if (downloads.game !== game) void downloads.load(); // (updates and installed pages come from there)
    if (downloads.tracked === null) void downloads.loadTracked(game, false);
    if (downloads.endorsed === null) void downloads.loadEndorsed(game);
    await this.ready(domain, game);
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
    if (game && nexusDomain && current?.game.id === game && !this.reads[game]) void this.#fill(nexusDomain, game);
  }

  /** Reads a game's catalogue, then scans it when it is stale. */
  async ready(domain: string, game: string) {
    this.#domains[domain] = game;
    await this.read(game);
    await this.scan(game, false);
  }

  /** Reads a game's catalogue as last scanned. */
  async read(game: string) {
    if (!this.catalogues[game]) this.reads[game] = READING;
    const read = await load(
      `catalogue of ${game}`,
      () => invoke<Catalogue | null>('nexus_catalogue', { game }),
      () => void this.read(game).then(() => this.scan(game, false)),
    );
    this.reads[game] = read;
    const found = valueOf(read);
    if (found) this.catalogues = { ...this.catalogues, [game]: found };
  }

  /** Scans a game's catalogue when it is stale, or `again` (Rescan). */
  async scan(game: string, again: boolean) {
    if (again) {
      this.#host.downloads.refreshLists();
      void this.#host.readAdult();
    }
    const started = await this.#host.call<boolean>('nexus_scan', { game, again });
    const catalogue = this.catalogues[game];
    if (started && catalogue && !catalogue.scanning)
      this.catalogues = { ...this.catalogues, [game]: { ...catalogue, scanning: [0, 0], failed: null } };
  }

  /** A scan's step (the core's `nexus-scan` event): its pages in, how far it is; at its end the catalogue again. */
  step(step: ScanStep) {
    const game = this.#domains[step.domain];
    const catalogue = game ? this.catalogues[game] : undefined;
    if (!game || !catalogue) return;
    if (step.ended) {
      void this.read(game).then(() => {
        if (step.failed) this.#host.notify('warning', `The Nexus Mods scan stopped: ${step.failed}`);
      });
      return;
    }
    const byId = new Map(catalogue.cards.map((c) => [c.modId, c]));
    for (const card of step.cards) byId.set(card.modId, card);
    this.catalogues = {
      ...this.catalogues,
      [game]: { ...catalogue, cards: [...byId.values()], scanning: [step.next, step.total] },
    };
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
    return {
      installed,
      updates,
      tracked: downloads.tracked ? downloads.trackedIds : null,
      endorsed: downloads.endorsed,
      required,
    };
  }

  /** The cards the tab of `game` shows. */
  rows(game: string, search: string): BrowseCard[] {
    const catalogue = this.catalogues[game];
    if (!catalogue || this.#host.current?.game.id !== game) return [];
    const facts = this.facts();
    const whole = catalogue.scanned !== null && !catalogue.scanning;
    const pages = this.#host.downloads.pages;
    const { adult } = this.#host;
    const cards = withFacts(
      catalogue.cards.filter((c) => allowed(c, adult, facts.installed)),
      facts,
      whole,
      (id) => facts.installed.get(id)?.[0] ?? pages[id]?.name ?? `Mod ${id}`,
    );
    return rows(cards, this.choice(game), facts, search, !!this.showHidden[game]);
  }

  /** How many of the game's mods don't show because the account hides adult content. */
  adultHidden(game: string): number {
    const { adult, current } = this.#host;
    if (adult.shown || current?.game.id !== game) return 0;
    const { installed } = this.facts();
    return this.catalogues[game]?.cards.filter((c) => !allowed(c, adult, installed)).length ?? 0;
  }

  /** The catalogue without the pages that don't show (Choose Nexus Page...). */
  catalogueShown(game: string): Catalogue | undefined {
    const catalogue = this.catalogues[game];
    if (!catalogue || !this.adultHidden(game)) return catalogue;
    const { installed } = this.facts();
    return { ...catalogue, cards: catalogue.cards.filter((c) => allowed(c, this.#host.adult, installed)) };
  }

  /** A card's picture: none for an adult mod whose pictures the account doesn't show. */
  picture(card: NexusCard): string | null {
    const { shown, blurred } = this.#host.adult;
    return card.adult && (!shown || blurred) ? null : card.thumbnailUrl;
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
    if (this.#host.detailsShown) this.details(card);
  }

  /** Shows a card's page in the right card (its Details, Browse). */
  details(card: BrowseCard) {
    this.#show(this.row(card), card.modId);
  }

  /** Shows a mod's page there by its number (a collection's mod). */
  page(modId: number, name: string) {
    this.#show(this.#host.downloads.rowOf(modId, name), modId);
  }

  #show(row: Download, modId: number) {
    const downloads = this.#host.downloads;
    downloads.browse(row);
    downloads.readPage(modId);
    this.#host.showDetails();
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
