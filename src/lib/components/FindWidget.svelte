<script lang="ts">
  /*
   * VS Code's find box (Ctrl+F), from editor/contrib/find/browser/findWidget.css + findWidget.ts and Modern UI's
   * rounding: 443 px wide (419 and the funnel) and 33 px tall, 4 px below the top of the area it searches and 28 px from its right edge; it
   * slides down from under the edge when opened and back up when closed (200 ms, linear). The thin edge on its left
   * widens it by dragging (never below that); a double-click widens it as far as it goes, or back. In a narrow
   * area it drops the match count (reduced), shrinks (narrow) or keeps only the field (collapsed).
   *
   * Keys while it has focus: Enter / F3 next match, Shift+Enter / Shift+F3 previous, Escape or Shift+Escape closes,
   * Alt+C / Alt+W / Alt+R toggle match case / whole word / regular expression, Tab reaches the toggles, Up / Down in
   * the field walk the search history (a search joins it half a second after typing stops: findWidget.ts:445-453; the
   * placeholder says so while the field has focus and the history isn't empty). (VS Code's Alt+L is Find in
   * Selection, so "show only matches" has no key.)
   *
   * A search that can filter too (`filters`: the mod list's) has a funnel after Show Only Matches, as a notebook's
   * find box has (notebookFindReplaceWidget.ts): its menu ticks them. It is lit while any is on, its hover names them,
   * and with no search typed the count says how many rows pass ("11 of 68").
   */
  import type { FindOptions } from '#lib/find.ts';
  import { findHistory as history } from '#lib/history.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { menuButton } from '#lib/menubutton.ts';
  import { sash } from '#lib/sash.ts';

  let {
    open,
    query = $bindable(''),
    options = $bindable(),
    filter = $bindable(false),
    total,
    current,
    invalid,
    areaWidth,
    filters,
    onnext,
    onprevious,
    onclose,
  }: {
    open: boolean;
    query?: string;
    options: FindOptions;
    /** "Show only matches" is on. */
    filter?: boolean;
    /** How many matches there are. */
    total: number;
    /** The current match's index, or -1 when none is current. */
    current: number;
    /** The query is a broken regular expression. */
    invalid: boolean;
    /** The width of the area it searches (it sizes itself to fit). */
    areaWidth: number;
    /** The funnel and Show Only Matches, where rows can be left out: the names of the filters that are on, how many
     *  rows pass of how many, and its menu opened. A page has neither. */
    filters?: {
      on: string[];
      shown: number;
      of: number;
      open: boolean;
      onopen: (at: DOMRect, keyboard: boolean) => void;
    };
    onnext: () => void;
    onprevious: () => void;
    onclose: () => void;
  } = $props();

  /** VS Code's starting width, which is also the narrowest (FIND_WIDGET_INITIAL_WIDTH: 419), and the funnel's 24. */
  const MIN_WIDTH = 443;
  /** The match count's minimum width (MAX_MATCHES_COUNT_WIDTH). */
  const COUNT_WIDTH = 69;
  /** Its distance from the area's right edge (findWidget.css: right 28 px). */
  const RIGHT_GAP = 28;
  /** Room it leaves on the left when widened as far as it goes (findWidget.ts: 15 px). */
  const LEFT_ROOM = 15;
  /** How much narrower than the reduced box an area may be before only the field shows (findWidget.ts: 50). */
  const COLLAPSE_SLACK = 50;

  /** The toggles in the field, with their Alt keys (findInput.ts). */
  const TOGGLES: { option: keyof FindOptions; label: string; icon: string; key: string }[] = [
    { option: 'matchCase', label: 'Match Case', icon: 'case-sensitive', key: 'c' },
    { option: 'wholeWord', label: 'Match Whole Word', icon: 'whole-word', key: 'w' },
    { option: 'regex', label: 'Use Regular Expression', icon: 'regex', key: 'r' },
  ];

  let width = $state(MIN_WIDTH);
  let resized = $state(false);
  let input = $state<HTMLInputElement>();
  let focused = $state(false);
  let remembered = $state(history.size);
  $effect(() => {
    const value = query;
    const timer = setTimeout(() => {
      history.add(value);
      remembered = history.size;
    }, 500);
    return () => clearTimeout(timer);
  });
  // (inputBox.ts:700-760: the hint is added on focus and removed on blur)
  const placeholder = $derived(focused && remembered > 0 ? 'Find (⇅ for history)' : 'Find');

  const noResults = $derived(query !== '' && (invalid || total === 0));
  const filtering = $derived(!!filters?.on.length);
  const count = $derived(
    query === '' && filters && filtering
      ? `${filters.shown} of ${filters.of}`
      : query === '' || noResults
        ? 'No results'
        : `${current >= 0 ? current + 1 : '?'} of ${total}`,
  );
  const canMove = $derived(query !== '' && total > 0);
  // (findWidget.ts _tryUpdateWidgetWidth)
  const reduced = $derived(!resized && MIN_WIDTH + RIGHT_GAP >= areaWidth);
  const narrow = $derived(!resized && MIN_WIDTH + RIGHT_GAP - COUNT_WIDTH >= areaWidth);
  const collapsed = $derived(!resized && MIN_WIDTH + RIGHT_GAP - COUNT_WIDTH >= areaWidth + COLLAPSE_SLACK);
  const maxWidth = $derived(areaWidth - RIGHT_GAP - LEFT_ROOM);

  /** Puts the focus in the field and selects its text (Ctrl+F while the box is open does the same). */
  export function focus() {
    input?.focus();
    input?.select();
  }

  let funnelButton = $state<HTMLButtonElement>();
  /** The funnel (its menu opens under it). */
  export const funnel = () => funnelButton;

  function keydown(e: KeyboardEvent) {
    const toggle = e.altKey && !e.ctrlKey ? TOGGLES.find((t) => t.key === e.key.toLowerCase()) : undefined;
    if (e.key === 'Escape') {
      e.preventDefault();
      onclose();
    } else if ((e.key === 'Enter' && e.target === input) || e.key === 'F3') {
      e.preventDefault();
      if (e.shiftKey) onprevious();
      else onnext();
    } else if (toggle) {
      e.preventDefault();
      options[toggle.option] = !options[toggle.option];
    } else if ((e.key === 'ArrowUp' || e.key === 'ArrowDown') && e.target === input && !e.altKey && !e.ctrlKey) {
      e.preventDefault();
      query = e.key === 'ArrowUp' ? history.showPrevious(query) : history.showNext(query);
      remembered = history.size;
    }
  }

  // The edge on the left widens the box (it is anchored on the right; only wider: findWidget.ts:1279-1297).
  let dragWidth = 0;
  function resizeMove(dx: number) {
    const next = dragWidth - dx;
    if (next < MIN_WIDTH) return;
    width = Math.round(Math.min(maxWidth, next));
    resized = true;
  }
  function resizeReset() {
    if (width > MIN_WIDTH) {
      width = MIN_WIDTH;
      resized = false;
    } else {
      width = Math.max(MIN_WIDTH, maxWidth);
      resized = true;
    }
  }
</script>

<!-- The box handles the keys of the field and buttons inside it (they bubble up), not keys of its own. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class={[
    'find-widget',
    {
      visible: open,
      'no-results': noResults,
      'reduced-find-widget': reduced,
      'narrow-find-widget': narrow,
      'collapsed-find-widget': collapsed,
    },
  ]}
  style:width="{width}px"
  inert={!open}
  data-shortcuts
  role="dialog"
  tabindex="-1"
  aria-label="Find"
  onkeydown={keydown}
>
  <div class="find-part">
    <div class={['monaco-findInput monaco-inputbox', { invalid }]}>
      <input
        bind:this={input}
        bind:value={query}
        {placeholder}
        aria-label="Find"
        spellcheck="false"
        onfocus={() => (focused = true)}
        onblur={() => (focused = false)}
      />
      <div class="controls">
        {#each TOGGLES as t (t.option)}
          <button
            class={['monaco-custom-toggle', { checked: options[t.option] }]}
            aria-pressed={options[t.option]}
            aria-label={t.label}
            {@attach hover({ text: `${t.label} (Alt+${t.key.toUpperCase()})` })}
            onclick={() => (options[t.option] = !options[t.option])}
          >
            <span class="codicon codicon-{t.icon}"></span>
          </button>
        {/each}
      </div>
    </div>

    <div class="matchesCount" aria-live="polite">{count}</div>

    <button
      class="button"
      aria-label="Previous Match"
      disabled={!canMove}
      {@attach hover({ text: 'Previous Match (Shift+Enter)' })}
      onclick={onprevious}
    >
      <span class="codicon codicon-arrow-up"></span>
    </button>
    <button
      class="button"
      aria-label="Next Match"
      disabled={!canMove}
      {@attach hover({ text: 'Next Match (Enter)' })}
      onclick={onnext}
    >
      <span class="codicon codicon-arrow-down"></span>
    </button>
    {#if filters}<button
        class={['button toggle', { checked: filter }]}
        aria-pressed={filter}
        aria-label="Show Only Matches"
        {@attach hover({ text: 'Show Only Matches' })}
        onclick={() => (filter = !filter)}
      >
        <span class="codicon codicon-list-filter"></span>
      </button>
      <button
        bind:this={funnelButton}
        class={['button toggle', { checked: filtering }]}
        aria-haspopup="menu"
        aria-expanded={filters.open}
        aria-label={filtering ? `Filters: ${filters.on.join(', ')}` : 'Filter Mods...'}
        {@attach hover({ text: filtering ? `Filters: ${filters.on.join(', ')}` : 'Filter Mods...' })}
        {@attach menuButton((button, keyboard) => filters.onopen(button.getBoundingClientRect(), keyboard))}
      >
        <span class="codicon codicon-filter"></span>
      </button>{/if}
  </div>

  <button class="button close" aria-label="Close" {@attach hover({ text: 'Close (Escape)' })} onclick={onclose}>
    <span class="codicon codicon-close"></span>
  </button>

  <div
    class="sash"
    role="separator"
    aria-orientation="vertical"
    aria-label="Resize the find box"
    {@attach sash({ onstart: () => (dragWidth = width), onmove: resizeMove, onreset: resizeReset })}
  ></div>
</div>

<style>
  /* The box (findWidget.css:7-44, roundedCorners.css:216-218). */
  .find-widget {
    position: absolute;
    top: 0;
    right: 28px;
    z-index: 10;
    height: 33px; /* (findWidget.ts:87, 833 sets it inline over the CSS's 34: checked live) */
    max-width: calc(100% - 43px);
    margin-top: 4px;
    padding: 0 4px 0 9px;
    line-height: 19px;
    background: var(--widget-bg);
    color: var(--fg);
    border: 1px solid var(--widget-border);
    border-radius: var(--radius-l);
    box-shadow: var(--shadow-lg);
    /* Hidden above the area's top edge (the area clips it); slides down when opened. */
    transform: translateY(calc(-100% - 10px));
    transition: transform 200ms linear;
  }
  .find-widget.visible {
    transform: translateY(0);
  }
  @media (prefers-reduced-motion: reduce) {
    .find-widget {
      transition: none;
    }
  }
  .narrow-find-widget {
    max-width: 257px !important;
  }
  .collapsed-find-widget {
    max-width: 170px !important;
  }
  /* The find part (findWidget.css:62-67). */
  .find-part {
    display: flex;
    margin: 3px 25px 0 17px;
    font-size: 12px;
  }
  /* The field (findInput.css, roundedCorners.css:31-35; app.css .monaco-inputbox). */
  .monaco-findInput {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 25px;
  }
  .monaco-findInput input {
    padding: 2px 70px 2px 7px; /* (VS Code's 1 px edge + 6 px; room for the three toggles on the right) */
    font-size: 13px;
  }
  .controls {
    position: absolute;
    top: 3px;
    right: 2px;
    display: flex;
  }
  /* Toggles (toggle.css:6-31, toggle.ts:237-242). */
  .monaco-custom-toggle {
    width: 20px;
    height: 20px;
    margin-left: 2px;
    padding: 1px;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1px solid transparent;
    border-radius: 3px;
  }
  .monaco-custom-toggle:hover {
    background: var(--toggle-hover);
  }
  .monaco-custom-toggle:focus-visible {
    outline: none;
    border: 1px dashed var(--focus);
  }
  .monaco-custom-toggle.checked,
  .button.toggle.checked {
    background: var(--toggle-on-bg);
    border-color: var(--toggle-on-border);
    color: var(--toggle-on-fg);
  }
  /* The match count (findWidget.css:115-125). */
  .matchesCount {
    min-width: 69px;
    margin-left: 3px;
    padding: 2px 0 0 2px;
    height: 25px;
    line-height: 23px;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .no-results .matchesCount {
    color: var(--fg-error);
  }
  .reduced-find-widget .matchesCount {
    display: none;
  }
  /* Buttons (findWidget.css:127-178, 255-281): 22 px, 3 apart, icon.foreground (`.monaco-workbench .codicon`); the
     filter toggle is a custom toggle like VS Code's Find in Selection: a 1 px edge for its on state, 2 apart. */
  .button {
    width: 16px;
    height: 16px;
    padding: 3px;
    box-sizing: content-box;
    margin-left: 3px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    align-self: center;
    border-radius: 5px;
    color: var(--fg-icon);
  }
  .button.toggle {
    padding: 2px;
    margin-left: 2px;
    border: 1px solid transparent;
    color: var(--fg);
  }
  .button:hover:enabled {
    background: var(--toolbar-hover);
  }
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) .button:hover:enabled {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
  }
  :global(:root[data-theme$='-hc']) .monaco-custom-toggle:hover {
    outline: 1px dashed var(--focus);
    outline-offset: -1px;
  }
  .button:disabled {
    color: var(--fg-disabled);
  }
  .collapsed-find-widget .button:not(.close),
  .collapsed-find-widget .controls {
    display: none;
  }
  .close {
    position: absolute;
    top: 5px;
    right: 4px;
    margin: 0;
  }
  /* The resize edge (findWidget.css:243-246, sash.css). */
  .sash {
    position: absolute;
    left: 0;
    top: 0;
    width: 2px;
    height: 100%;
    background: var(--widget-resize);
    cursor: ew-resize;
    touch-action: none;
    border-radius: var(--radius-l) 0 0 var(--radius-l);
    transition: background-color 0.1s ease-out;
  }
  .sash:global(.hover) {
    background: var(--focus);
  }
</style>
