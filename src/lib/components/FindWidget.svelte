<script lang="ts">
  /*
   * VS Code's find box (Ctrl+F), from editor/contrib/find/browser/findWidget.css + findWidget.ts and Modern UI's
   * rounding: 419 px wide and 34 px tall, 4 px below the top of the area it searches and 28 px from its right edge; it
   * slides down from under the edge when opened and back up when closed (200 ms, linear). The thin edge on its left
   * widens it by dragging (never below 419 px); a double-click widens it as far as it goes, or back to 419. In a narrow
   * area it drops the match count (reduced), shrinks (narrow) or keeps only the field (collapsed).
   *
   * Keys while it has focus: Enter / F3 next match, Shift+Enter / Shift+F3 previous, Escape or Shift+Escape closes,
   * Alt+C / Alt+W / Alt+R toggle match case / whole word / regular expression, Tab reaches the toggles. (VS Code's
   * Alt+L is Find in Selection, so "show only matches" has no key.)
   */
  import type { FindOptions } from '$lib/find';
  import { hover } from '$lib/hover';

  let {
    open,
    query = $bindable(''),
    options = $bindable(),
    filter = $bindable(false),
    total,
    current,
    invalid,
    onnext,
    onprevious,
    onclose,
  }: {
    open: boolean;
    query?: string;
    options: FindOptions;
    filter?: boolean;
    /** How many matches there are. */
    total: number;
    /** The current match's index, or -1 when none is current. */
    current: number;
    /** The query is a broken regular expression. */
    invalid: boolean;
    onnext: () => void;
    onprevious: () => void;
    onclose: () => void;
  } = $props();

  /** VS Code's starting width, which is also the narrowest (FIND_WIDGET_INITIAL_WIDTH). */
  const MIN_WIDTH = 419;
  /** The match count's minimum width (MAX_MATCHES_COUNT_WIDTH). */
  const COUNT_WIDTH = 69;
  let width = $state(MIN_WIDTH);
  let resized = $state(false);
  let areaWidth = $state(1000);
  let input = $state<HTMLInputElement>();
  let box = $state<HTMLDivElement>();

  const count = $derived(
    query === ''
      ? 'No results'
      : invalid || total === 0
        ? 'No results'
        : `${current >= 0 ? current + 1 : '?'} of ${total}`,
  );
  const noResults = $derived(query !== '' && (invalid || total === 0));
  const canMove = $derived(query !== '' && total > 0);
  // (findWidget.ts _tryUpdateWidgetWidth)
  const reduced = $derived(!resized && MIN_WIDTH + 28 >= areaWidth);
  const narrow = $derived(!resized && MIN_WIDTH + 28 - COUNT_WIDTH >= areaWidth);
  const collapsed = $derived(!resized && MIN_WIDTH + 28 - COUNT_WIDTH >= areaWidth + 50);
  const maxWidth = $derived(areaWidth - 28 - 15);

  $effect(() => {
    const area = box?.parentElement;
    if (!area) return;
    const observer = new ResizeObserver(() => (areaWidth = area.clientWidth));
    observer.observe(area);
    return () => observer.disconnect();
  });

  /** Puts the focus in the field and selects its text (Ctrl+F while the box is open does the same). */
  export function focus() {
    input?.focus();
    input?.select();
  }

  function keydown(e: KeyboardEvent) {
    const key = e.key.toLowerCase();
    if (e.key === 'Escape') {
      e.preventDefault();
      onclose();
    } else if ((e.key === 'Enter' && e.target === input) || e.key === 'F3') {
      e.preventDefault();
      if (e.shiftKey) onprevious();
      else onnext();
    } else if (e.altKey && !e.ctrlKey && ['c', 'w', 'r'].includes(key)) {
      e.preventDefault();
      if (key === 'c') options.matchCase = !options.matchCase;
      if (key === 'w') options.wholeWord = !options.wholeWord;
      if (key === 'r') options.regex = !options.regex;
    }
  }

  // The edge on the left widens the box (it is anchored on the right); it lights up after 300 ms (sash.ts).
  let dragFrom = 0;
  let dragWidth = 0;
  let sashHover = $state(false);
  let sashTimer = 0;
  function resizeStart(e: PointerEvent) {
    if (e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    dragFrom = e.clientX;
    dragWidth = width;
    document.documentElement.classList.add('resizing');
  }
  function resizeMove(e: PointerEvent) {
    if (!dragFrom) return;
    const next = dragWidth + dragFrom - e.clientX;
    if (next < MIN_WIDTH) return; // (only wider: findWidget.ts:1279-1297)
    width = Math.round(Math.min(maxWidth, next));
    resized = true;
  }
  function resizeEnd() {
    dragFrom = 0;
    document.documentElement.classList.remove('resizing');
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
  class="find-widget"
  class:visible={open}
  class:no-results={noResults}
  class:reduced-find-widget={reduced}
  class:narrow-find-widget={narrow}
  class:collapsed-find-widget={collapsed}
  style:width="{width}px"
  bind:this={box}
  inert={!open}
  role="dialog"
  tabindex="-1"
  aria-label="Find"
  onkeydown={keydown}
>
  <div class="find-part">
    <div class="monaco-findInput" class:invalid>
      <input bind:this={input} bind:value={query} placeholder="Find" aria-label="Find" spellcheck="false" />
      <div class="controls">
        <button
          class="monaco-custom-toggle"
          class:checked={options.matchCase}
          aria-pressed={options.matchCase}
          aria-label="Match Case"
          use:hover={{ text: 'Match Case (Alt+C)' }}
          onclick={() => (options.matchCase = !options.matchCase)}
        >
          <span class="codicon codicon-case-sensitive"></span>
        </button>
        <button
          class="monaco-custom-toggle"
          class:checked={options.wholeWord}
          aria-pressed={options.wholeWord}
          aria-label="Match Whole Word"
          use:hover={{ text: 'Match Whole Word (Alt+W)' }}
          onclick={() => (options.wholeWord = !options.wholeWord)}
        >
          <span class="codicon codicon-whole-word"></span>
        </button>
        <button
          class="monaco-custom-toggle"
          class:checked={options.regex}
          aria-pressed={options.regex}
          aria-label="Use Regular Expression"
          use:hover={{ text: 'Use Regular Expression (Alt+R)' }}
          onclick={() => (options.regex = !options.regex)}
        >
          <span class="codicon codicon-regex"></span>
        </button>
      </div>
    </div>

    <div class="matchesCount" aria-live="polite">{count}</div>

    <button
      class="button"
      aria-label="Previous Match"
      disabled={!canMove}
      use:hover={{ text: 'Previous Match (Shift+Enter)' }}
      onclick={onprevious}
    >
      <span class="codicon codicon-arrow-up"></span>
    </button>
    <button
      class="button"
      aria-label="Next Match"
      disabled={!canMove}
      use:hover={{ text: 'Next Match (Enter)' }}
      onclick={onnext}
    >
      <span class="codicon codicon-arrow-down"></span>
    </button>
    <button
      class="button toggle"
      class:checked={filter}
      aria-pressed={filter}
      aria-label="Show Only Matches"
      use:hover={{ text: 'Show Only Matches' }}
      onclick={() => (filter = !filter)}
    >
      <span class="codicon codicon-list-filter"></span>
    </button>
  </div>

  <button class="button close" aria-label="Close" use:hover={{ text: 'Close (Escape)' }} onclick={onclose}>
    <span class="codicon codicon-close"></span>
  </button>

  <div
    class="sash"
    class:hover={sashHover}
    role="separator"
    aria-orientation="vertical"
    aria-label="Resize the find box"
    onpointerenter={() => (sashTimer = window.setTimeout(() => (sashHover = true), 300))}
    onpointerleave={() => (clearTimeout(sashTimer), (sashHover = false))}
    onpointerdown={resizeStart}
    onpointermove={resizeMove}
    onpointerup={resizeEnd}
    onpointercancel={resizeEnd}
    ondblclick={resizeReset}
  ></div>
</div>

<style>
  /* The box (findWidget.css:7-44, roundedCorners.css:216-218). */
  .find-widget {
    position: absolute;
    top: 0;
    right: 28px;
    z-index: 10;
    height: 34px;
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
  /* The field (findInput.css, inputBox.css, roundedCorners.css:31-35). */
  .monaco-findInput {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 25px;
    display: flex;
    background: var(--input-bg);
    border-radius: var(--radius-s);
  }
  .monaco-findInput:focus-within {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .monaco-findInput.invalid {
    outline: 1px solid var(--validation-error-border);
    outline-offset: -1px;
  }
  .monaco-findInput input {
    flex: 1;
    min-width: 0;
    padding: 2px 70px 2px 4px; /* (room for the three toggles) */
    background: none;
    border: 0;
    outline: none;
    color: var(--fg);
    font-size: 13px;
    user-select: text;
  }
  .monaco-findInput input::placeholder {
    color: var(--input-placeholder);
  }
  .monaco-findInput input::selection {
    background: var(--input-selection);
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
  /* Buttons (findWidget.css:127-178, 255-281). */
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
    border: 1px solid transparent;
    border-radius: 5px;
  }
  .button:hover:enabled {
    background: var(--toolbar-hover);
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
  .sash.hover {
    background: var(--focus);
  }
</style>
