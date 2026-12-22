<script lang="ts">
  /*
   * The Nexus Mods tab (#87, lib/workbench/browse.svelte.ts): a game's mods on Nexus Mods as cards. At the top the
   * search, the order and how fresh the catalogue is (scanning, scanned when, or why the last scan stopped, with
   * Rescan); under them the sources (one at a time, the Settings editor's pills) and the filters (pills that toggle,
   * Clear); then the grid. A card: its picture with its state (Update, Installed, Removed from Nexus Mods, Hidden),
   * name, author, version and endorsements, summary, and its buttons: the one that fits it (Install, Browse, Update,
   * Show in Mod List), Details, and its menu (also its right-click menu).
   */
  import ModGrid from './ModGrid.svelte';
  import PackagePicture from './PackagePicture.svelte';
  import Select from './Select.svelte';
  import { contextMenu } from '#lib/contextmenu.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { ONLYS, SHOWS, SORTS, toggled, type BrowseCard, type NexusBrowse } from '#lib/workbench/browse.svelte.ts';
  import type { MenuEntry } from '#lib/types.ts';

  let {
    browse,
    game,
    menu,
    onshown,
  }: {
    browse: NexusBrowse;
    game: string;
    /** A card's menu. */
    menu: (card: BrowseCard) => MenuEntry[];
    /** Cards came into view (their files are read, for their button). */
    onshown: (cards: BrowseCard[]) => void;
  } = $props();

  let search = $state('');
  /** The search as typed, a moment after the typing stops (filtering thousands of cards per key is felt). */
  let searched = $state('');
  $effect(() => {
    const typed = search;
    const timer = window.setTimeout(() => (searched = typed), typed ? 150 : 0);
    return () => clearTimeout(timer);
  });
  const choice = $derived(browse.choice(game));
  const catalogue = $derived(browse.catalogues[game]);
  const cards = $derived(browse.rows(game, searched));
  const hidden = $derived(new Set(choice.hidden));

  /** How fresh the catalogue is, in words. */
  const freshness = $derived.by(() => {
    if (!catalogue) return '';
    const [next, total] = catalogue.scanning ?? [0, 0];
    if (catalogue.scanning)
      return total
        ? `Scanning Nexus Mods... ${Math.ceil(next / 80)} / ${Math.ceil(total / 80)}`
        : 'Scanning Nexus Mods...';
    const when = catalogue.scanned === null ? 'Not scanned yet' : `Scanned ${ago(catalogue.scanned)}`;
    return catalogue.failed ? `${when} · the last scan failed` : when;
  });

  /** `seconds` (since 1970) as "just now", "5 minutes ago", "3 days ago". */
  function ago(seconds: number) {
    const minutes = Math.floor((Date.now() / 1000 - seconds) / 60);
    const [n, unit] =
      minutes < 1
        ? [0, '']
        : minutes < 60
          ? [minutes, 'minute']
          : minutes < 1440
            ? [Math.floor(minutes / 60), 'hour']
            : [Math.floor(minutes / 1440), 'day'];
    return n ? `${n} ${unit}${n > 1 ? 's' : ''} ago` : 'just now';
  }

  const BUTTON = { install: 'Install', browse: 'Browse', update: 'Update', show: 'Show in Mod List' };
  const count = new Intl.NumberFormat();

  function manage(e: MouseEvent, card: BrowseCard) {
    const at = (e.currentTarget as HTMLElement).getBoundingClientRect();
    browse.selected[game] = card.modId;
    contextMenu.show(menu(card), at.left, at.bottom, e.detail === 0);
  }
</script>

<div class="nexus-browser">
  <div class="header">
    <div class="row">
      <div class="monaco-inputbox search">
        <input placeholder="Search Mods" aria-label="Search Mods" spellcheck="false" bind:value={search} />
      </div>
      <Select
        options={SORTS.map((s) => ({ value: s.id, label: s.label }))}
        value={choice.sort}
        defaultValue="endorsements"
        label="Sort By"
        width={170}
        onchange={(sort) => browse.choose(game, { sort: SORTS.find((s) => s.id === sort)?.id ?? 'endorsements' })}
      />
      <span class={['freshness', { failed: catalogue?.failed && !catalogue.scanning }]}>{freshness}</span>
      <button
        class="icon-button"
        aria-label="Rescan"
        disabled={!!catalogue?.scanning}
        {@attach hover({ text: 'Rescan Nexus Mods' })}
        onclick={() => void browse.scan(game, true)}
      >
        <span class="codicon codicon-refresh"></span>
      </button>
      <button
        class={['icon-button', { checked: browse.showHidden[game] }]}
        aria-label="Show Hidden Mods"
        aria-pressed={!!browse.showHidden[game]}
        {@attach hover({ text: 'Show Hidden Mods' })}
        onclick={() => (browse.showHidden[game] = !browse.showHidden[game])}
      >
        <span class="codicon codicon-eye"></span>
      </button>
    </div>
    <div class="row pills" role="tablist" aria-label="Show">
      <span class="label">Show</span>
      {#each SHOWS as show (show.id)}
        <button
          class={['pill-tab', { checked: choice.show === show.id }]}
          role="tab"
          aria-selected={choice.show === show.id}
          onclick={() => browse.choose(game, { show: show.id })}
        >
          {show.label}
        </button>
      {/each}
    </div>
    <div class="row pills" aria-label="Only">
      <span class="label">Only</span>
      {#each ONLYS as only (only.id)}
        <button
          class={['pill-tab', { checked: choice.only.includes(only.id) }]}
          aria-pressed={choice.only.includes(only.id)}
          onclick={() => browse.choose(game, { only: toggled(choice.only, only.id) })}
        >
          {only.label}
        </button>
      {/each}
      {#if choice.only.length}
        <button class="clear" onclick={() => browse.choose(game, { only: [] })}>Clear</button>
      {/if}
      <span class="found">{count.format(cards.length)} {cards.length === 1 ? 'mod' : 'mods'}</span>
    </div>
  </div>
  {#if !cards.length}
    <p class="view-message">
      {catalogue?.scanning && !catalogue.cards.length ? 'Reading the mods from Nexus Mods...' : 'No mods match.'}
    </p>
  {:else}
    <ModGrid
      items={cards}
      key={(c) => c.modId}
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
      {onshown}
    >
      {#snippet card(c, selected)}
        {const action = $derived(browse.action(c))}
        <div class={['card', { selected, dimmed: hidden.has(c.modId) }]}>
          <PackagePicture src={c.thumbnailUrl} wide />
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
                <button class="extension-action" onclick={() => browse.act(c)}>{BUTTON[action]}</button>
              {/if}
              <button class="extension-action secondary" onclick={() => browse.details(c)}>Details</button>
              <button
                class="icon-button manage"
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
  {/if}
</div>

<style>
  .nexus-browser {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--editor-bg);
  }
  .header {
    flex-shrink: 0;
    padding: 18px 24px 6px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .search {
    flex: 1;
    max-width: 520px;
  }
  .freshness {
    margin-left: 6px;
    color: var(--fg-description);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .freshness.failed {
    color: var(--fg-error);
  }
  .icon-button.checked {
    background: var(--pill-active-bg);
  }
  .pills {
    flex-wrap: wrap;
  }
  .label {
    width: 44px;
    color: var(--fg-description);
    font-size: 11px;
    text-transform: uppercase;
  }
  .clear {
    margin-left: 4px;
    color: var(--fg-link);
  }
  .clear:hover {
    color: var(--fg-link-active);
    text-decoration: underline;
  }
  .found {
    margin-left: auto;
    color: var(--fg-description);
  }
  .nexus-browser :global(.mod-grid .space) {
    margin: 8px 24px 18px;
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
