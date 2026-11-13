<script lang="ts">
  /*
   * VS Code's find box (Ctrl+F), measured from VS Code: 419 px wide and 33 px tall, floating 4 px below the top of
   * the area it searches and 28 px from its right edge. It slides down from under the edge when opened and back up
   * when closed (200 ms, linear), and its left edge can be dragged to make it wider.
   *
   * Keys while it has focus: Enter / F3 next match, Shift+Enter / Shift+F3 previous, Escape closes, Alt+C / Alt+W /
   * Alt+R toggle match case / whole word / regular expression, Alt+L toggles "show only matches".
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
    /** The query is a broken regular expression (shown in red, as in VS Code). */
    invalid: boolean;
    onnext: () => void;
    onprevious: () => void;
    onclose: () => void;
  } = $props();

  /** VS Code's starting width, which is also the narrowest. */
  const MIN_WIDTH = 419;
  let width = $state(MIN_WIDTH);
  let input = $state<HTMLInputElement>();
  let box = $state<HTMLDivElement>();

  const count = $derived(
    invalid || total === 0 ? 'No results' : current >= 0 ? `${current + 1} of ${total}` : `${total} results`,
  );
  const noResults = $derived(query !== '' && (invalid || total === 0));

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
    } else if (e.key === 'Enter' || e.key === 'F3') {
      e.preventDefault();
      if (e.shiftKey) onprevious();
      else onnext();
    } else if (e.altKey && !e.ctrlKey && ['c', 'w', 'r', 'l'].includes(key)) {
      e.preventDefault();
      if (key === 'c') options.matchCase = !options.matchCase;
      if (key === 'w') options.wholeWord = !options.wholeWord;
      if (key === 'r') options.regex = !options.regex;
      if (key === 'l') filter = !filter;
    }
  }

  // Dragging the left edge widens the box (it is anchored on the right).
  let dragFrom = 0;
  let dragWidth = 0;
  function resizeStart(e: PointerEvent) {
    if (e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    dragFrom = e.clientX;
    dragWidth = width;
    document.documentElement.classList.add('resizing');
  }
  function resizeMove(e: PointerEvent) {
    if (!dragFrom || !box?.parentElement) return;
    const room = box.parentElement.clientWidth - 28 - 8;
    width = Math.round(Math.max(MIN_WIDTH, Math.min(room, dragWidth + dragFrom - e.clientX)));
  }
  function resizeEnd() {
    dragFrom = 0;
    document.documentElement.classList.remove('resizing');
  }
</script>

<!-- The box handles the keys of the field and buttons inside it (they bubble up), not keys of its own. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="find"
  class:open
  class:no-results={noResults}
  style:width="{width}px"
  bind:this={box}
  inert={!open}
  role="search"
  onkeydown={keydown}
>
  <div
    class="sash"
    role="separator"
    aria-orientation="vertical"
    aria-label="Resize the find box"
    onpointerdown={resizeStart}
    onpointermove={resizeMove}
    onpointerup={resizeEnd}
    onpointercancel={resizeEnd}
  ></div>

  <div class="field" class:invalid>
    <input bind:this={input} bind:value={query} placeholder="Find" aria-label="Find" spellcheck="false" />
    <div class="toggles">
      <button
        class="toggle"
        class:checked={options.matchCase}
        aria-pressed={options.matchCase}
        aria-label="Match Case"
        use:hover={{ text: 'Match Case (Alt+C)' }}
        onclick={() => (options.matchCase = !options.matchCase)}
      >
        <span class="codicon codicon-case-sensitive"></span>
      </button>
      <button
        class="toggle"
        class:checked={options.wholeWord}
        aria-pressed={options.wholeWord}
        aria-label="Match Whole Word"
        use:hover={{ text: 'Match Whole Word (Alt+W)' }}
        onclick={() => (options.wholeWord = !options.wholeWord)}
      >
        <span class="codicon codicon-whole-word"></span>
      </button>
      <button
        class="toggle"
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

  <div class="count" aria-live="polite">{count}</div>

  <button
    class="action"
    aria-label="Previous Match"
    disabled={total === 0}
    use:hover={{ text: 'Previous Match (Shift+Enter)' }}
    onclick={onprevious}
  >
    <span class="codicon codicon-arrow-up"></span>
  </button>
  <button
    class="action"
    aria-label="Next Match"
    disabled={total === 0}
    use:hover={{ text: 'Next Match (Enter)' }}
    onclick={onnext}
  >
    <span class="codicon codicon-arrow-down"></span>
  </button>
  <button
    class="action"
    class:checked={filter}
    aria-pressed={filter}
    aria-label="Show Only Matches"
    use:hover={{ text: 'Show Only Matches (Alt+L)' }}
    onclick={() => (filter = !filter)}
  >
    <span class="codicon codicon-list-filter"></span>
  </button>
  <button class="action" aria-label="Close" use:hover={{ text: 'Close (Escape)' }} onclick={onclose}>
    <span class="codicon codicon-close"></span>
  </button>
</div>

<style>
  .find {
    position: absolute;
    top: 4px;
    right: 28px;
    z-index: 10;
    height: 33px;
    display: flex;
    align-items: center;
    padding: 0 4px;
    background: var(--bg-widget);
    border: 1px solid var(--border-widget);
    border-radius: var(--radius-widget);
    box-shadow: 0 0 8px 2px var(--shadow);
    /* Hidden above the area's top edge (the area clips it); slides down when opened. */
    transform: translateY(calc(-100% - 10px));
    visibility: hidden;
    transition:
      transform 200ms linear,
      visibility 0s linear 200ms;
  }
  .find.open {
    transform: translateY(0);
    visibility: visible;
    transition: transform 200ms linear;
  }

  .sash {
    position: absolute;
    left: -2px;
    top: 0;
    bottom: 0;
    width: 4px;
    cursor: ew-resize;
    touch-action: none;
  }

  .field {
    flex: 1;
    min-width: 0;
    height: 25px;
    display: flex;
    align-items: center;
    background: var(--bg-find-input);
    border: 1px solid transparent;
    border-radius: 2px;
  }
  .field:focus-within {
    border-color: var(--focus-border);
  }
  .field.invalid {
    border-color: var(--error-border);
  }
  .field input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0 4px;
    background: none;
    border: 0;
    outline: none;
    color: var(--fg);
    font-size: 13px;
    user-select: text;
  }
  .field input::placeholder {
    color: var(--fg-placeholder);
  }
  .field input::selection {
    background: var(--bg-input-selection);
  }
  .toggles {
    display: flex;
    gap: 2px;
    padding-right: 2px;
  }
  .toggle {
    width: 20px;
    height: 20px;
    display: grid;
    place-items: center;
    border: 1px solid transparent;
    border-radius: 3px;
    color: var(--fg);
  }

  .count {
    min-width: 69px;
    margin-left: 3px;
    padding-left: 2px;
    font-size: 12px;
    line-height: 23px;
    white-space: nowrap;
  }
  .no-results .count {
    color: var(--error-fg);
  }

  .action {
    width: 22px;
    height: 22px;
    margin-left: 3px;
    display: grid;
    place-items: center;
    border: 1px solid transparent;
    border-radius: 5px;
  }
  .action:disabled {
    opacity: 0.5;
  }

  .toggle:hover,
  .action:hover:enabled {
    background: var(--bg-toolbar-hover);
  }
  .toggle.checked,
  .action.checked {
    background: var(--bg-toggle-on);
    border-color: var(--border-toggle-on);
    color: var(--fg-strong);
  }
</style>
