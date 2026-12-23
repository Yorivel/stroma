<script lang="ts">
  /*
   * VS Code's Output view (contrib/output/browser/outputView.ts) showing Stroma's log: its read-only editor's look -
   * the editor font (Consolas 14 / 19), wrapped lines, no line numbers, a 20 px margin (lineDecorationsWidth), the
   * `log` grammar's colours (lib/logsyntax.ts), the filter's matches highlighted as find matches (measured live, 1.150).
   * New lines scroll into view unless auto scrolling is off; as VS Code's smart scroll, a click on a line other than
   * the last turns it off and a click on the last turns it on. The text can be selected and copied; Ctrl+A selects the
   * log only; Ctrl+F goes to the filter box. Under 600 px wide (and over 100 px tall) the filter is at its top rather
   * than in its title (viewPane.ts FilterViewPane): `narrow` says so.
   */
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { copyText } from '#lib/dom.ts';
  import type { MenuEntry } from '#lib/types.ts';
  import { finds } from '#lib/finds.ts';
  import OutputFilter from './OutputFilter.svelte';
  import { formatLine, parseFilter, type OutputState } from '#lib/output.svelte.ts';
  import { tokenizeLog, type LogPiece } from '#lib/logsyntax.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { tick } from 'svelte';

  let {
    output,
    onfind,
    narrow = $bindable(false),
    filterBox = $bindable(),
  }: {
    output: OutputState;
    /** Ctrl+F: to the filter box (VS Code's output Find). */
    onfind: () => void;
    /** It shows the filter itself (FilterViewPane.shouldShowFilterInHeader's opposite). */
    narrow?: boolean;
    filterBox?: HTMLInputElement;
  } = $props();

  let width = $state(0);
  let height = $state(0);
  $effect(() => {
    narrow = width > 0 && width < 600 && height > 100;
  });

  let view = $state<HTMLDivElement>();

  /** Puts the focus in the log (Ctrl+Shift+U opens the view with it). */
  export function focus() {
    view?.focus();
  }

  /** A line's pieces, split further where the filter's terms match (those get `match`). */
  function pieces(text: string, terms: string[]): (LogPiece & { match?: boolean })[] {
    const out: (LogPiece & { match?: boolean })[] = [];
    for (const piece of tokenizeLog(text)) {
      if (!terms.length) {
        out.push(piece);
        continue;
      }
      const lower = piece.text.toLowerCase();
      let at = 0;
      while (at < piece.text.length) {
        let next = -1;
        let length = 0;
        for (const t of terms) {
          const i = lower.indexOf(t, at);
          if (i >= 0 && (next < 0 || i < next)) [next, length] = [i, t.length];
        }
        if (next < 0) break;
        if (next > at) out.push({ ...piece, text: piece.text.slice(at, next) });
        out.push({ ...piece, text: piece.text.slice(next, next + length), match: true });
        at = next + length;
      }
      if (at < piece.text.length) out.push({ ...piece, text: piece.text.slice(at) });
    }
    return out;
  }

  const terms = $derived(parseFilter(output.filter).includes);

  // New lines: to the bottom, unless auto scrolling is off.
  $effect(() => {
    void output.shown;
    if (!output.autoScroll) return;
    tick().then(() => view?.scrollTo({ top: view.scrollHeight }));
  });

  /** Smart scroll: a click on the last line turns auto scrolling on, on any other line off. */
  function mousedown(e: MouseEvent) {
    const line = e.target instanceof Element ? e.target.closest('.line') : null;
    if (line) output.autoScroll = line === view?.lastElementChild;
  }

  const selectAll = () => view && getSelection()?.selectAllChildren(view);
  /** The log's menu (output.contribution.ts: the read-only editor's Copy, then Clear Output). */
  function menu(): MenuEntry[] {
    const chosen = getSelection()?.toString() ?? '';
    return [
      { label: 'Copy', keybinding: 'Ctrl+C', disabled: !chosen, run: () => void copyText(chosen) },
      { label: 'Select All', keybinding: 'Ctrl+A', run: selectAll },
      'separator',
      { label: 'Clear Output', run: () => output.clear() },
    ];
  }

  function keydown(e: KeyboardEvent) {
    if (!e.ctrlKey || e.shiftKey || e.altKey) return;
    const key = e.key.toLowerCase();
    if (key === 'a' && view) selectAll();
    else return;
    e.preventDefault();
    e.stopPropagation(); // (not the mod list's Find)
  }
</script>

<div {@attach finds(onfind)} class="output-view" bind:clientWidth={width} bind:clientHeight={height}>
  {#if narrow}<OutputFilter {output} bind:filterBox inBody />{/if}
  <!-- (a read-only multi-line text box, as Monaco's editor presents itself to screen readers) -->
  <div class="log-place">
    <div
      class="output"
      role="textbox"
      aria-readonly="true"
      aria-multiline="true"
      aria-label="Output"
      tabindex="0"
      bind:this={view}
      onmousedown={mousedown}
      onkeydown={keydown}
      {@attach contextmenu(menu)}
      {@attach scrollbar({ size: 14 })}
    >
      {#each output.shown as line, i (i)}
        <div class="line">
          {#each formatLine(line).split('\n') as row, r (r)}
            <div class="row">
              {#each pieces(row, terms) as piece, p (p)}<span
                  class={[`log-${piece.token ?? 'text'}`, { match: piece.match }]}
                >
                  {piece.text}
                </span>{/each}
            </div>
          {/each}
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .output-view {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
  }
  .log-place {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .output {
    position: absolute;
    inset: 0;
    overflow-y: auto;
    overflow-x: hidden;
    padding-left: 20px; /* (lineDecorationsWidth: the margin left of the text) */
    font-family: var(--font-editor);
    font-size: 14px;
    line-height: 19px;
    color: var(--editor-fg);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    cursor: text;
    user-select: text;
  }
  /* (reached with the keyboard it has the frame everything has; VS Code's shows its text cursor) */
  .output:focus:not(:focus-visible) {
    outline: none;
  }
  .line {
    content-visibility: auto; /* (thousands of lines: only those on screen are laid out) */
    contain-intrinsic-size: auto 19px;
  }
  .row {
    min-height: 19px;
  }
  /* The log grammar's scopes in the theme's colours (logsyntax.ts says which is which). */
  .log-date {
    color: var(--log-date);
  }
  .log-constant {
    color: var(--log-constant);
  }
  .log-debug {
    color: var(--log-debug);
  }
  .log-info {
    color: var(--log-info);
  }
  .log-warning {
    color: var(--log-warning);
  }
  .log-string,
  .log-error,
  .log-exception {
    color: var(--log-string);
  }
  .log-error {
    font-weight: bold;
  }
  .log-exception {
    font-style: italic;
  }
  .match {
    background: var(--match-bg);
  }
  .output ::selection {
    background: var(--editor-selection);
  }
</style>
