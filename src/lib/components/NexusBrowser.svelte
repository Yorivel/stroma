<script lang="ts">
  /*
   * The Nexus Mods tab (#87, lib/workbench/browse.svelte.ts): a game's mods on Nexus Mods as cards. At the top Home's
   * header: what shows as the heading, with how many mods; the search; Show (one source at a time), Filter (they combine;
   * hidden mods too) and Sort, each a button with its menu; Refresh. The Download History has a line for looking up what
   * was downloaded before (#108), and "..." to do that again. Then the grid, a page of the mods at a time, and the bar to turn them. A card: its picture with its state (Update, Installed, Removed from Nexus Mods, Hidden),
   * name, author, version and endorsements, summary, and its buttons: the one that fits it (Install, Browse, Update,
   * Show Mod), Details, and its menu (also its right-click menu).
   */
  import { tick, untrack } from 'svelte';
  import { finds } from '#lib/finds.ts';
  import LoadState from './LoadState.svelte';
  import WorkButton from './WorkButton.svelte';
  import CardProgress from './CardProgress.svelte';
  import { confirm } from '#lib/tauri.ts';
  import Menu from './Menu.svelte';
  import SearchBox from './SearchBox.svelte';
  import ModGrid from './ModGrid.svelte';
  import Pager from './Pager.svelte';
  import PackagePicture from './PackagePicture.svelte';
  import { contextMenu } from '#lib/contextmenu.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { menuButton } from '#lib/menubutton.ts';
  import { PAGE_SIZES } from '#lib/pages.ts';
  import {
    ONLYS,
    orderOf,
    SHOWS,
    sortsOf,
    toggled,
    tooShort,
    type BrowseCard,
    type NexusBrowse,
  } from '#lib/workbench/browse.svelte.ts';
  import type { BrowseShow, MenuEntry, QuickRequest } from '#lib/types.ts';

  /** What each choice of Show says when it has no mods. */
  const NONE: Record<BrowseShow, string> = {
    all: 'No mods found.',
    updates: 'All mods are up to date.',
    tracked: "You don't track any mods of this game.",
    endorsed: "You haven't endorsed any mods of this game.",
    history: "You haven't downloaded any mods of this game.",
  };

  let {
    browse,
    game,
    menu,
    ask,
    onupdateall,
    onshown,
  }: {
    browse: NexusBrowse;
    game: string;
    /** A card's menu. */
    menu: (card: BrowseCard) => MenuEntry[];
    /** Asks for a value (the quick input). */
    ask: (request: QuickRequest) => void;
    /** Update All Mods..., above the updates; missing: it isn't possible now. */
    onupdateall?: () => void;
    /** Cards came into view (their files are read, for their button). */
    onshown: (cards: BrowseCard[]) => void;
  } = $props();

  const search = $derived(browse.searches[game] ?? '');
  /** The search as typed, a moment after the typing stops (filtering thousands of cards per key is felt). */
  let searched = $state(untrack(() => search));
  $effect(() => {
    const typed = search;
    const timer = window.setTimeout(() => (searched = typed), typed ? 150 : 0);
    return () => clearTimeout(timer);
  });
  const choice = $derived(browse.choice(game));
  const view = $derived(browse.view(game, searched));
  /** The page that shows, and its cards. */
  const at = $derived(view.at);
  const cards = $derived(view.cards);
  // (what is missing of it is asked for: another search, page, filter or order, or the account's lists came)
  $effect(() => browse.look(game, searched));
  $effect(() => browse.lists.left);
  const hidden = $derived(new Set(choice.hidden));
  /** Pages of another size: the first card in view stays there. */
  async function resize(size: number) {
    const first = at.from + (grid?.firstShown() ?? 0);
    browse.perPage = size;
    browse.goTo(game, searched, first);
    await tick();
    grid?.scrollTo(first - at.from);
  }

  const turn = (page: number) => browse.goTo(game, searched, (page - 1) * browse.perPage);

  /** On to the next page (or back to the one before), the keyboard at its near end. */
  async function turnPast(by: -1 | 1) {
    const page = at.page + by;
    if (page < 1 || page > at.pages) return;
    turn(page);
    await tick();
    grid?.focusEnd(by < 0);
  }

  /** The account's history, in the Download History. */
  const history = $derived(browse.histories.of(game));
  /** What the sources that are the account's have. */
  const NEEDS: Partial<Record<BrowseShow, string>> = {
    tracked: 'the mods you track',
    endorsed: 'the mods you endorsed',
    history: 'what you downloaded',
  };
  const needsAccount = $derived(choice.show in NEEDS);

  /** Looks up the downloads made elsewhere again. */
  async function readAgain() {
    const sure = await confirm(
      'Look up your downloads on Nexus Mods again?',
      "Only mods you downloaded on the website or with another program can be missing. Stroma goes through all of the game's mods once more; for a game as large as Skyrim that takes about 2 minutes.",
      '&Read Again',
    );
    if (sure) await browse.histories.start(game);
  }
  const historyEntries = (): MenuEntry[] => [
    history?.reading
      ? { label: 'Stop Looking Up Earlier Downloads', run: () => browse.histories.stop(game) }
      : history?.stopped
        ? { label: 'Go On Looking Up Earlier Downloads', run: () => void browse.histories.start(game) }
        : history?.read == null
          ? { label: 'Get My Download History', run: () => void browse.histories.start(game) }
          : { label: 'Read Again for Downloads Made Elsewhere...', run: () => void readAgain() },
  ];

  // --- The header's menus (Show, Filter, Sort): one open at a time
  let open = $state<{ of: string; entries: MenuEntry[]; x: number; y: number; above: number; keyboard: boolean }>();
  function drop(of: string, button: HTMLElement, keyboard: boolean, entries: MenuEntry[]) {
    if (open?.of === of) {
      open = undefined;
      return;
    }
    const r = button.getBoundingClientRect();
    open = { of, entries, x: r.left, y: r.bottom, above: r.top, keyboard };
  }
  const showEntries = (): MenuEntry[] =>
    SHOWS.map(({ id, label }) => ({
      label,
      checked: choice.show === id,
      run: () => browse.choose(game, { show: id }),
    }));
  const filterEntries = (): MenuEntry[] => [
    ...ONLYS.map(({ id, label }) => ({
      label,
      checked: choice.only.includes(id),
      run: () => browse.choose(game, { only: toggled(choice.only, id) }),
    })),
    'separator',
    {
      label: 'Show Hidden Mods',
      checked: !!browse.showHidden[game],
      run: () => (browse.showHidden[game] = !browse.showHidden[game]),
    },
    'separator',
    { label: 'Clear Filters', disabled: !choice.only.length, run: clearFilters },
  ];
  const sortEntries = (): MenuEntry[] =>
    sortsOf(choice.show).map(({ id, label }) => ({
      label,
      checked: orderOf(choice) === id,
      run: () => browse.choose(game, { sort: id }),
    }));
  const clearFilters = () => browse.choose(game, { only: [] });

  const BUTTON = $derived({
    install: browse.getLabel,
    browse: 'Browse',
    update: 'Update',
    show: 'Show Mod',
  });
  /** Why there are no cards: what was asked for hides them all, or there are none. */
  /** The downloads from before were looked up, to the end. */
  const wholeHistory = $derived(!!history && history.read !== null && !history.reading && !history.stopped);
  const none = $derived.by(() => {
    if (needsAccount && !browse.signedIn) return `Sign in with Nexus Mods to see ${NEEDS[choice.show]}.`;
    if (tooShort(searched) && choice.show !== 'history') return 'Type at least two letters of a word.';
    if (searched) return 'No mods match.';
    if (choice.only.length) return 'No mods match the filters.';
    if (choice.show === 'history' && !wholeHistory) return 'No downloads known yet.';
    return NONE[choice.show];
  });
  const count = new Intl.NumberFormat();
  let grid = $state<{
    focus(): void;
    firstShown(): number;
    scrollTo(index: number): void;
    focusEnd(last: boolean): void;
  }>();
  let searchBox = $state<SearchBox>();

  function manage(e: MouseEvent, card: BrowseCard) {
    const at = (e.currentTarget as HTMLElement).getBoundingClientRect();
    browse.selected[game] = card.modId;
    contextMenu.show(menu(card), at.left, at.bottom, e.detail === 0);
  }
</script>

{#snippet tool(of: string, icon: string, text: string, entries: () => MenuEntry[])}
  <button
    class="monaco-button secondary tool"
    aria-haspopup="menu"
    {@attach menuButton((b, keyboard) => drop(of, b, keyboard, entries()))}
  >
    <span class="codicon codicon-{icon}"></span>{text}<span class="codicon codicon-chevron-down"></span>
  </button>
{/snippet}

<div class="nexus-browser" {@attach finds(() => searchBox?.focus())}>
  <header>
    <div class="heading">
      <h1>{SHOWS.find((s) => s.id === choice.show)?.label}</h1>
      <span class="detail">
        {#if view.total !== null}{count.format(view.total)}
          {view.total === 1 ? 'mod' : 'mods'}{#if browse.adultHidden}{' · '}<span
              {@attach hover({
                text: browse.signedIn
                  ? 'Your Nexus Mods account hides adult content.\nAfter a change on the site, press Refresh.'
                  : 'Sign in with Nexus Mods to see it, if your account shows it.',
              })}
            >
              without adult content
            </span>{/if}{/if}
      </span>
    </div>
    <div class="tools">
      <div class="search">
        <SearchBox
          bind:this={searchBox}
          label="Search Mods"
          bind:value={() => search, (typed) => (browse.searches[game] = typed)}
          ondown={() => grid?.focus()}
        />
      </div>
      {#if choice.show === 'updates' && onupdateall}
        <button class="monaco-button tool" onclick={onupdateall}>Update All...</button>
      {/if}
      {@render tool('show', 'globe', 'Show', showEntries)}
      {@render tool(
        'filter',
        'filter',
        choice.only.length ? `Filter (${choice.only.length})` : 'Filter',
        filterEntries,
      )}
      {@render tool('sort', 'list-ordered', 'Sort', sortEntries)}
      <button
        class="icon-button"
        aria-label="Refresh"
        {@attach hover({ text: 'Refresh' })}
        onclick={() => browse.refresh(game)}
      >
        <span class="codicon codicon-refresh"></span>
      </button>
      {#if choice.show === 'history' && history}
        <button
          class="icon-button"
          aria-label="More Actions..."
          aria-haspopup="menu"
          {@attach hover({ text: 'More Actions...' })}
          {@attach menuButton((b, keyboard) => drop('more', b, keyboard, historyEntries()))}
        >
          <span class="codicon codicon-ellipsis"></span>
        </button>
      {/if}
    </div>
  </header>
  {#if choice.show === 'history' && history && !wholeHistory}
    <div class="lookup">
      {#if history.reading}
        {const [done, of] = $derived(history.reading)}
        <div class="far">
          <CardProgress
            label="Looking up earlier downloads"
            percent={of ? Math.floor((done / of) * 100) : null}
            doing={of
              ? `Looking up earlier downloads: ${count.format(done)} of the game's ${count.format(of)} mods`
              : 'Looking up earlier downloads...'}
          />
        </div>
        <button class="monaco-button secondary tool" onclick={() => browse.histories.stop(game)}>Stop</button>
      {:else if history.stopped}
        <p>
          Looking up earlier downloads was stopped after {count.format(history.stopped[0])} of the game's
          {count.format(history.stopped[1])} mods.
        </p>
        <button class="monaco-button primary tool" onclick={() => void browse.histories.start(game)}>Go On</button>
      {:else}
        <p>
          Stroma adds every mod you download with it. For what you downloaded before, it can go through the game's mods
          on Nexus Mods once. That takes a few seconds, for a game as large as Skyrim about 2 minutes.
        </p>
        <button class="monaco-button primary tool" onclick={() => void browse.histories.start(game)}>
          Get My Download History
        </button>
      {/if}
    </div>
  {/if}
  {#if !view.cards.length || view.read.state === 'failed'}
    <LoadState of={view.read} what="the mods" />
  {/if}
  {#if !cards.length}
    <p class="view-message" hidden={view.read.state !== 'there'}>
      {none}
      {#if needsAccount && !browse.signedIn}<button class="link" onclick={browse.signIn}>Sign In</button>{/if}
      {#if choice.only.length}<button class="link" onclick={clearFilters}>Clear Filters</button>{/if}
    </p>
  {:else}
    <ModGrid
      items={cards}
      bind:this={grid}
      onpast={(by) => void turnPast(by)}
      key={(c) => c.modId}
      name={(c) => c.name}
      place={`nexus|${game}`}
      shows={JSON.stringify([
        game,
        searched,
        [choice.show, choice.only, choice.sort],
        !!browse.showHidden[game],
        [at.page, browse.perPage],
      ])}
      height={250}
      label="Mods"
      bind:selected={
        () => browse.selected[game] ?? null,
        (id) => {
          const card = cards.find((c) => c.modId === id);
          if (card) browse.select(game, card);
        }
      }
      {menu}
      onopen={(c) => browse.details(c)}
      onshown={(shown) => (onshown(shown), browse.cardsShown(game, searched, shown))}
      dragged={(c) => browse.dragged(c)}
    >
      {#snippet card(c, selected, active)}
        {const action = $derived(browse.action(c))}
        <div class={['card', { selected, active, dimmed: hidden.has(c.modId) }]}>
          <PackagePicture src={browse.picture(c)} wide />
          {#if c.gone}
            <span class="badge gone">Removed from Nexus Mods</span>
          {:else if c.update}
            <span class="badge update">Update</span>
          {:else if c.installed.length}
            <span class="badge installed">Installed</span>
          {/if}
          <div class="body">
            <div class="name" {@attach hover({ text: c.name })}>{c.name}</div>
            <div class="meta">
              {#if c.author}<span class="author">{c.author}</span>{/if}
              {#if c.version}<span>{c.version}</span>{/if}
              {#if !c.gone}<span>
                  <span class="codicon codicon-thumbsup"></span>{count.format(c.endorsements)}
                </span>{/if}
            </div>
            <div class="summary">
              {c.gone ? 'Nexus Mods no longer lists this mod: it may be outdated.' : (c.summary ?? '')}
            </div>
            <div class="actions">
              {#if !c.gone}
                <WorkButton
                  work={browse.doing(c)}
                  class="extension-action"
                  tabindex={active ? 0 : -1}
                  onclick={() => browse.act(c)}
                >
                  {BUTTON[action]}
                </WorkButton>
              {/if}
              <button class="extension-action secondary" tabindex={active ? 0 : -1} onclick={() => browse.details(c)}>
                Details
              </button>
              <button
                class="icon-button manage"
                tabindex={active ? 0 : -1}
                aria-label="Manage"
                {@attach hover({ text: 'Manage' })}
                onclick={(e) => manage(e, c)}
              >
                <span class="codicon codicon-gear"></span>
              </button>
            </div>
          </div>
        </div>
      {/snippet}
    </ModGrid>
    <!-- (nothing to turn or to choose while all fit the smallest page) -->
    {#if view.total !== null && view.total > PAGE_SIZES[0]}
      <Pager {at} total={view.total} size={browse.perPage} onpage={turn} onsize={(size) => void resize(size)} {ask} />
    {/if}
  {/if}
</div>

{#if open}
  <Menu
    entries={open.entries}
    x={open.x}
    y={open.y}
    above={open.above}
    selectFirst={open.keyboard}
    onclose={() => (open = undefined)}
  />
{/if}

<style>
  .nexus-browser {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
    container-type: inline-size;
    background: var(--editor-bg);
  }
  /* Home's header: 32 px down, 40 px at the sides, the heading and its buttons 8 px apart; narrower in a narrow tab. */
  header {
    flex-shrink: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 32px 40px 12px;
  }
  .heading {
    flex: 1 1 auto;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    column-gap: 12px;
  }
  h1 {
    margin: 0;
    font-size: var(--font-heading1);
    font-weight: var(--font-semibold);
    line-height: normal;
    white-space: nowrap;
  }
  .detail {
    color: var(--fg-description);
  }
  /* (as tall as the buttons beside it) */
  .tools {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .search {
    flex: 0 1 220px;
    min-width: 60px;
    display: flex;
  }
  .search :global(.search-box) {
    height: 24px;
    box-sizing: border-box;
    padding: 0 7px;
  }
  .search :global(input) {
    padding: 1px 0 0; /* (its text on the buttons' line) */
  }
  .view-message {
    padding: 4px 40px;
  }
  /* (looking up earlier downloads: under the header, above the cards) */
  .lookup {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 0 40px 12px;
    padding: 8px 12px;
    border: 1px solid var(--section-border);
    border-radius: var(--radius-s);
  }
  .lookup p {
    flex: 1;
    margin: 0;
  }
  .lookup .far {
    flex: 1;
    min-width: 0;
  }
  .lookup .tool {
    flex-shrink: 0;
  }
  .link {
    color: var(--fg-link);
  }
  .link:hover {
    color: var(--fg-link-active);
    text-decoration: underline;
  }
  .nexus-browser :global(.mod-grid .space) {
    margin: 4px 40px 18px;
  }
  @container (max-width: 700px) {
    header {
      padding: 20px 16px 12px;
    }
    .view-message {
      padding: 4px 16px;
    }
    .lookup {
      margin: 0 16px 12px;
    }
    .nexus-browser :global(.mod-grid .space) {
      margin: 4px 16px 18px;
    }
  }
  @container (max-width: 400px) {
    .tools {
      flex-wrap: wrap;
    }
    .search {
      flex: 1 0 100%;
    }
  }
  .card {
    position: relative;
    height: 100%;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--section-border);
    border-radius: var(--radius-s);
    overflow: hidden;
  }
  .card:hover {
    background: var(--list-hover);
  }
  .card.selected {
    background: var(--list-selected-inactive);
  }
  :global(.mod-grid .scroll:focus) .card.active {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .card.dimmed {
    opacity: 0.5;
  }
  .badge {
    position: absolute;
    top: 6px;
    left: 6px;
    padding: 1px 6px;
    font-size: 11px;
    border-radius: var(--radius-s);
    background: var(--badge-bg);
    color: var(--badge-fg);
  }
  .badge.update {
    background: var(--button-bg);
    color: var(--button-fg);
  }
  .badge.gone {
    background: var(--fg-error);
    color: var(--editor-bg);
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 8px 10px 10px;
  }
  .name {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta {
    display: flex;
    gap: 10px;
    margin-top: 2px;
    font-size: 12px;
    color: var(--fg-description);
    white-space: nowrap;
    overflow: hidden;
  }
  .meta .author {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta .codicon {
    font-size: 12px;
    margin-right: 3px;
    vertical-align: -2px;
  }
  .summary {
    margin-top: 6px;
    font-size: 12px;
    line-height: 17px;
    height: 34px;
    overflow: hidden;
    color: var(--fg-description);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: auto;
  }
  .extension-action.secondary {
    background: var(--button-secondary-bg);
    color: var(--button-secondary-fg);
  }
  .extension-action.secondary:hover {
    background: var(--button-secondary-hover);
  }
  .manage {
    margin-left: auto;
  }
</style>
