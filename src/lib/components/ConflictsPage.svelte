<script lang="ts">
  /*
   * The Conflicts tab (#89, lib/conflicttab.ts): the profile's conflict rules and what each does now, then every two mods
   * that share files with the files by folder. The header is the Nexus Mods tab's (heading, counts, search, Show with its
   * menu), the list the side bar's tree, as VS Code's Search editor is the Search view with more room.
   */
  import { untrack } from 'svelte';
  import LoadState from './LoadState.svelte';
  import Menu from './Menu.svelte';
  import SearchBox from './SearchBox.svelte';
  import Tree from './Tree.svelte';
  import {
    CONFLICT_SHOWS,
    conflictPage,
    RULES_KEY,
    ruleStates,
    type ConflictPageRow,
    type ConflictShow,
  } from '#lib/conflicttab.ts';
  import { finds } from '#lib/finds.ts';
  import { plural } from '#lib/format.ts';
  import { hover } from '#lib/hover.ts';
  import { Folds } from '#lib/list.svelte.ts';
  import type { Loaded } from '#lib/loaded.ts';
  import { menuButton } from '#lib/menubutton.ts';
  import type { Entry, MenuEntry, ModConflicts, Rule } from '#lib/types.ts';

  let {
    read,
    conflicts,
    everything,
    rules,
    entries,
    profile,
    search = $bindable(),
    show = $bindable(),
    ignored = $bindable(),
    someIgnored,
    menu,
    more,
    onopen,
    onactive,
    onkey,
    place,
  }: {
    /** How the reading of the conflicts stands. */
    read: Loaded<unknown>;
    /** Those that show: without the ignored ones unless they are asked for. */
    conflicts: ModConflicts[];
    /** All of them: what the rules do counts ignored ones too. */
    everything: ModConflicts[];
    rules: Rule[];
    /** The profile's mod list. */
    entries: Entry[];
    /** The profile's name. */
    profile: string;
    search: string;
    show: ConflictShow;
    /** Ignored conflicts show too. */
    ignored: boolean;
    someIgnored: boolean;
    menu: (row: ConflictPageRow, picked: ConflictPageRow[]) => MenuEntry[] | null;
    /** More Actions: what is done to the rules as a whole. */
    more: () => MenuEntry[];
    /** Enter or a double click on a rule, two mods or a file. */
    onopen: (row: ConflictPageRow) => void;
    /** The user went to a row. */
    onactive: (row: ConflictPageRow) => void;
    onkey: (e: KeyboardEvent, row: ConflictPageRow, picked: ConflictPageRow[]) => boolean;
    /** The name its place is kept under (lib/place.ts). */
    place: string;
  } = $props();

  const folds = new Folds(() => place);
  /** The search as typed, a moment after the typing stops (thousands of files are gone through). */
  let searched = $state(untrack(() => search));
  $effect(() => {
    const typed = search;
    const timer = window.setTimeout(() => (searched = typed), typed ? 150 : 0);
    return () => clearTimeout(timer);
  });
  const states = $derived(ruleStates(rules, everything, entries));
  const page = $derived(conflictPage(conflicts, states, { show, search: searched, folds: folds.now }));
  const toCheck = $derived(states.filter((s) => s.check).length);

  const detail = $derived(
    [
      profile,
      show !== 'check' && `${plural(page.files, 'file')} between ${plural(page.pairs, 'pair')} of mods`,
      rules.length > 0 && plural(rules.length, 'rule'),
      toCheck > 0 && `${toCheck} to look at`,
    ]
      .filter(Boolean)
      .join(' · '),
  );
  const none = $derived(
    searched
      ? 'Nothing matches.'
      : show === 'check'
        ? 'No rule needs a look.'
        : show === 'rules'
          ? 'No file is decided by a rule. Right-click a file or a mod and choose Always Win Over... to add one.'
          : someIgnored
            ? 'Every conflict of the enabled mods is ignored.'
            : read.state === 'there' && read.missing
              ? 'No conflicts in the rest.'
              : "No enabled mods get in each other's way: each file the game gets comes from one mod, or is merged from several.",
  );

  let tree = $state<Tree<ConflictPageRow>>();
  let searchBox = $state<SearchBox>();
  let open = $state<{ of: string; entries: MenuEntry[]; x: number; y: number; above: number; keyboard: boolean }>();
  function drop(of: string, button: HTMLElement, keyboard: boolean, entries: MenuEntry[]) {
    if (open?.of === of) return void (open = undefined);
    const r = button.getBoundingClientRect();
    open = { of, entries, x: r.left, y: r.bottom, above: r.top, keyboard };
  }
  const showEntries = (): MenuEntry[] => [
    ...CONFLICT_SHOWS.map(({ id, label }) => ({ label, checked: show === id, run: () => (show = id) })),
    'separator',
    { label: 'Show Ignored Conflicts', checked: ignored, run: () => (ignored = !ignored) },
  ];

  /** Every pair of mods folded, or opened (its folders are open in it). */
  const allFolded = $derived(!page.rows.some((r) => r.depth === 0 && r.key !== RULES_KEY && !page.folded[r.key]));
  const foldAll = () => {
    const pairs = page.rows.filter((r) => r.pair && r.depth === 0).map((r) => [r.key, !allFolded] as const);
    folds.now = { ...folds.now, ...Object.fromEntries(pairs) };
  };
</script>

<div class="conflicts-page" {@attach finds(() => searchBox?.focus())}>
  <header>
    <div class="heading">
      <h1>{CONFLICT_SHOWS.find((s) => s.id === show)?.label}</h1>
      <span class="detail" role="status">{read.state === 'there' ? detail : profile}</span>
    </div>
    <div class="tools">
      <div class="search">
        <SearchBox bind:this={searchBox} label="Search Conflicts" bind:value={search} ondown={() => tree?.focus()} />
      </div>
      <button
        class="monaco-button secondary tool"
        aria-haspopup="menu"
        {@attach menuButton((b, keyboard) => drop('show', b, keyboard, showEntries()))}
      >
        <span class="codicon codicon-filter"></span>Show<span class="codicon codicon-chevron-down"></span>
      </button>
      <button class="monaco-button secondary tool" disabled={!page.pairs || !!searched} onclick={foldAll}>
        <span class="codicon codicon-{allFolded ? 'expand' : 'collapse'}-all"></span>{allFolded
          ? 'Expand All'
          : 'Collapse All'}
      </button>
      <button
        class="icon-button"
        aria-label="More Actions..."
        aria-haspopup="menu"
        {@attach hover({ text: 'More Actions...' })}
        {@attach menuButton((b, keyboard) => drop('more', b, keyboard, more()))}
      >
        <span class="codicon codicon-ellipsis"></span>
      </button>
    </div>
  </header>
  <LoadState of={read} what="the conflicts" />
  {#if read.state !== 'there'}
    <!-- (said above) -->
  {:else if !page.rows.length}
    <p class="view-message">
      {none}
      {#if searched}<button class="link" onclick={() => (search = '')}>Clear Search</button>
      {:else if show !== 'all'}<button class="link" onclick={() => (show = 'all')}>Show All Conflicts</button>
      {:else if someIgnored && !ignored}<button class="link" onclick={() => (ignored = true)}>Show Them</button>{/if}
    </p>
  {:else}
    <div class="list">
      <Tree
        bind:this={tree}
        rows={page.rows}
        folded={page.folded}
        onfold={(next) => {
          // (only what the user folds is kept: the rest stays as it opens)
          const changed = Object.entries(next).filter(([key, at]) => page.folded[key] !== at);
          folds.now = { ...folds.now, ...Object.fromEntries(changed) };
        }}
        label="Conflicts"
        first
        multiple
        {place}
        {menu}
        onopen={(row) => (row.pair || !!row.path || !row.foldable) && onopen(row)}
        {onactive}
        {onkey}
      />
    </div>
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
  .conflicts-page {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
    container-type: inline-size;
    background: var(--editor-bg);
  }
  /* (the Nexus Mods tab's header) */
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
    padding: 1px 0 0;
  }
  .list {
    flex: 1;
    min-height: 0;
    padding: 0 20px 0 24px;
    display: flex;
    flex-direction: column;
  }
  .view-message {
    padding: 4px 40px;
  }
  .link {
    color: var(--fg-link);
  }
  .link:hover {
    color: var(--fg-link-active);
    text-decoration: underline;
  }
  @container (max-width: 700px) {
    header {
      padding: 20px 16px 12px;
    }
    .list {
      padding: 0;
    }
    .view-message {
      padding: 4px 16px;
    }
  }
</style>
