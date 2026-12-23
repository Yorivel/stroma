<script lang="ts">
  /*
   * The Output view's filter (browser/parts/views/viewFilter.ts, views.css:302-382; measured live, 1.150): a 24 px box
   * with 12 px text and "More Filters..." inside it (the levels shown). In the view's title while the view is 600 px
   * wide or more (or 100 px tall or less); else at the top of the view, 10 px 20 px around it (viewPane.ts
   * FilterViewPane.shouldShowFilterInHeader, `.pane-body .viewpane-filter-container`).
   */
  import Menu from './Menu.svelte';
  import { hover } from '#lib/hover.ts';
  import { toolbar } from '#lib/keys.ts';
  import { LOG_LEVELS, type LogLevel, type OutputState } from '#lib/output.svelte.ts';
  import type { MenuEntry } from '#lib/types.ts';

  let {
    output,
    filterBox = $bindable(),
    inBody = false,
  }: {
    output: OutputState;
    filterBox?: HTMLInputElement;
    /** At the top of the view rather than in its title. */
    inBody?: boolean;
  } = $props();

  const LEVEL_LABELS: Record<LogLevel, string> = {
    trace: 'Trace',
    debug: 'Debug',
    info: 'Info',
    warning: 'Warning',
    error: 'Error',
  };

  /** A level is hidden: the funnel shows as checked (views.css, inputOption.active*). */
  const filtered = $derived(LOG_LEVELS.some((l) => !output.levels[l]));

  /** The levels menu, from the funnel's left edge (measured). */
  let menu = $state<{ x: number; y: number; keyboard: boolean } | null>(null);
  function openMenu(e: MouseEvent) {
    if (menu) {
      menu = null;
      return;
    }
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { x: r.left, y: r.bottom, keyboard: e.detail === 0 };
  }

  const levelEntries = (): MenuEntry[] =>
    LOG_LEVELS.map((level) => ({
      label: LEVEL_LABELS[level],
      checked: output.levels[level],
      run: () => (output.levels = { ...output.levels, [level]: !output.levels[level] }),
    }));
</script>

<div class={['viewpane-filter-container', { 'in-body': inBody }]}>
  <div class="viewpane-filter monaco-inputbox">
    <input
      placeholder="Filter (e.g. text, !excludeText, text1,text2)"
      aria-label="Filter (e.g. text, !excludeText, text1,text2)"
      spellcheck="false"
      bind:value={output.filter}
      bind:this={filterBox}
      onkeydown={(e) => {
        if (e.key !== 'Escape' || !output.filter) return;
        output.filter = ''; // (as VS Code's: Escape clears the filter, the focus stays)
        e.preventDefault();
      }}
    />
    <div class="viewpane-filter-controls" {@attach toolbar()}>
      <button
        class={['icon-button small codicon codicon-filter', { checked: filtered, active: !!menu }]}
        aria-label="More Filters..."
        {@attach hover({ text: 'More Filters...' })}
        onpointerdown={(e) => e.preventDefault()}
        onclick={openMenu}
      ></button>
    </div>
  </div>
</div>

{#if menu}
  <Menu entries={levelEntries()} x={menu.x} y={menu.y} selectFirst={menu.keyboard} onclose={() => (menu = null)} />
{/if}

<style>
  /* In the title: 200 px wide (150 at least, 400 while focused), the strip's 4 px before the next action (views.css's
     10 px margin doesn't apply in Modern UI: measured); the box 24 px with 12 px text, the input 4 px 25 px 4 px 6 px
     (room for the funnel), the funnel (20 px) flush with its right end. */
  .viewpane-filter-container {
    display: flex;
    width: 200px; /* (a width, not a basis: the strip is as wide as its actions' widths) */
    min-width: 150px;
  }
  .viewpane-filter-container:not(.in-body):focus-within {
    width: 400px;
  }
  /* At the top of the view (views.css:363-367): the view's width, 10 px 20 px around it. */
  .viewpane-filter-container.in-body {
    flex: none;
    width: auto;
    min-width: 0;
    margin: 10px 20px;
  }
  .viewpane-filter {
    position: relative;
    flex: 1;
    min-width: 0; /* (else the input's own width pushes the funnel under the next action) */
    height: 24px;
    font-size: 12px;
    align-items: center;
  }
  .viewpane-filter input {
    height: 100%;
    padding: 4px 25px 4px 6px;
    font: inherit;
  }
  .viewpane-filter-controls {
    position: absolute;
    top: 0;
    bottom: 0;
    right: 0;
    display: flex;
    align-items: center;
  }
  .viewpane-filter-controls .icon-button {
    color: var(--fg-icon);
  }
  .viewpane-filter-controls .icon-button.checked {
    color: var(--toggle-on-fg);
    background: var(--toggle-on-bg);
    box-shadow: inset 0 0 0 1px var(--toggle-on-border);
  }
</style>
