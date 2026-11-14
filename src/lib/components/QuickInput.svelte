<script lang="ts">
  /*
   * VS Code's quick input (platform/quickinput/browser/*, media/quickInput.css, contrib/modernUI/.../roundedCorners.css,
   * padding.css, frostedGlass.css): the box at the top centre, over the title bar, for picking from a list (quick
   * pick) or typing a value (input box). Typing filters with VS Code's matcher (lib/filters.ts: as typed, the label's
   * start, word initials, or anywhere), best matches first, the matched letters bold and blue. Up / Down (wrapping),
   * PageUp / PageDown and Ctrl+Home / End move; Enter chooses; Escape or a click outside closes. The pointer only
   * highlights a row; it doesn't move the active one.
   */
  import { scrollbar } from '$lib/scrollbar';
  import { tick } from 'svelte';
  import { matchesFuzzy, type Match } from '$lib/filters';
  import type { PickItem } from '$lib/types';

  let {
    open = $bindable(false),
    placeholder = '',
    title = '',
    items = null,
    value = $bindable(''),
    validate,
    onpick,
    onsubmit,
  }: {
    open?: boolean;
    placeholder?: string;
    title?: string;
    /** A list to pick from; null for an input box. */
    items?: PickItem[] | null;
    value?: string;
    /** For an input box: a message when the value can't be used, else null. */
    validate?: (value: string) => string | null;
    onpick?: (item: PickItem) => void;
    onsubmit?: (value: string) => void;
  } = $props();

  let input = $state<HTMLInputElement>();
  let list = $state<HTMLDivElement>();
  let active = $state(0);

  /** The items that match, best first (an earlier match first, then the list's own order), with their ranges. */
  const matches = $derived.by(() => {
    if (!items) return [];
    const q = value.trim();
    const out: { item: PickItem; hits: Match[]; order: number }[] = [];
    items.forEach((item, order) => {
      const hits = q ? matchesFuzzy(q, item.label) : [];
      if (hits) out.push({ item, hits, order });
    });
    if (q) out.sort((a, b) => (a.hits[0]?.start ?? 0) - (b.hits[0]?.start ?? 0) || a.order - b.order);
    return out;
  });
  const problem = $derived(!items && validate ? validate(value) : null);
  /** Rows shown at once (quickInputList.ts: 20 of 22 px). */
  const VISIBLE = 20;

  $effect(() => {
    if (open) {
      active = 0;
      tick().then(() => {
        input?.focus();
        input?.select();
      });
    }
  });
  $effect(() => {
    void matches.length;
    active = Math.min(active, Math.max(0, matches.length - 1));
  });

  async function moveTo(i: number) {
    active = i;
    await tick();
    list?.querySelectorAll('.row')[active]?.scrollIntoView({ block: 'nearest' });
  }

  function choose(i: number) {
    const m = matches[i];
    if (!m || m.item.disabled) return;
    open = false;
    onpick?.(m.item);
  }

  function keydown(e: KeyboardEvent) {
    const n = matches.length;
    if (e.key === 'Escape') {
      open = false;
    } else if (e.key === 'ArrowDown' && n) {
      moveTo((active + 1) % n);
    } else if (e.key === 'ArrowUp' && n) {
      moveTo((active - 1 + n) % n);
    } else if (e.key === 'PageDown' && n) {
      moveTo(Math.min(n - 1, active + VISIBLE - 1));
    } else if (e.key === 'PageUp' && n) {
      moveTo(Math.max(0, active - VISIBLE + 1));
    } else if (e.ctrlKey && e.key === 'End' && n) {
      moveTo(n - 1);
    } else if (e.ctrlKey && e.key === 'Home' && n) {
      moveTo(0);
    } else if (e.key === 'Enter') {
      if (items) choose(active);
      else if (!problem && value.trim()) {
        open = false;
        onsubmit?.(value.trim());
      }
    } else return;
    e.preventDefault();
  }

  /** A label in pieces, the matched ones marked. */
  function pieces(label: string, hits: Match[]): { text: string; match: boolean }[] {
    const out: { text: string; match: boolean }[] = [];
    let at = 0;
    for (const h of hits) {
      if (h.start > at) out.push({ text: label.slice(at, h.start), match: false });
      out.push({ text: label.slice(h.start, h.end), match: true });
      at = h.end;
    }
    if (at < label.length) out.push({ text: label.slice(at), match: false });
    return out;
  }
</script>

{#if open}
  <!-- A click outside closes it, as in VS Code (it closes when it loses focus). -->
  <div class="backdrop" role="presentation" onpointerdown={() => (open = false)}></div>
  <div class="quick-input-widget glass" role="dialog" aria-label={title || placeholder}>
    {#if title}<div class="quick-input-titlebar"><div class="quick-input-title">{title}</div></div>{/if}
    <div class="quick-input-header">
      <div class="quick-input-box" class:invalid={problem}>
        <input
          bind:this={input}
          bind:value
          {placeholder}
          aria-label={placeholder}
          spellcheck="false"
          onkeydown={keydown}
          role="combobox"
          aria-expanded={!!items}
          aria-controls="quick-input-list"
        />
      </div>
      {#if problem}<div class="quick-input-message">{problem}</div>{/if}
    </div>
    {#if items && matches.length}
      <div class="quick-input-list" id="quick-input-list" role="listbox" bind:this={list} use:scrollbar>
        {#each matches as { item, hits }, i (item.id)}
          <div
            class="row"
            class:focused={i === active}
            class:disabled={item.disabled}
            role="option"
            tabindex="-1"
            aria-selected={i === active}
            aria-disabled={item.disabled}
            onclick={() => choose(i)}
            onkeydown={() => {}}
          >
            <span class="label">
              {#each pieces(item.label, hits) as piece}{#if piece.match}<span class="highlight">{piece.text}</span
                  >{:else}{piece.text}{/if}{/each}</span
            >
            {#if item.description}<span class="label-description">{item.description}</span>{/if}
          </div>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 950;
  }
  /* The widget (quickInput.css, roundedCorners.css:192, shadows): over the title bar, 6 px from the window's top. */
  .quick-input-widget {
    position: fixed;
    top: 6px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 960;
    width: min(62vw, 600px);
    display: flex;
    flex-direction: column;
    border: 1px solid var(--widget-border);
    border-radius: var(--radius-l);
    box-shadow: var(--shadow-xl);
    overflow: hidden;
  }
  .quick-input-titlebar {
    padding-top: 2px;
    background: var(--quick-title-bg);
  }
  .quick-input-title {
    padding: 3px 0;
    text-align: center;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .quick-input-header {
    padding: 6px 6px 4px;
  }
  /* The input (inputBox.css with Modern UI's 4 px corners). */
  .quick-input-box {
    display: flex;
    background: var(--input-bg);
    border: 1px solid transparent; /* (input.border: none in Dark+, but it takes its pixel: 26 px tall, as captured) */
    border-radius: var(--radius-s);
  }
  .quick-input-box:focus-within {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .quick-input-box.invalid {
    outline: 1px solid var(--validation-error-border);
    outline-offset: -1px;
  }
  .quick-input-box input {
    flex: 1;
    min-width: 0;
    padding: 4px 6px;
    background: none;
    border: 0;
    outline: none;
    color: var(--fg);
    line-height: 17px;
    user-select: text;
  }
  .quick-input-box input::placeholder {
    color: var(--input-placeholder);
  }
  .quick-input-box input::selection {
    background: var(--input-selection);
  }
  .quick-input-message {
    margin: -1px 0 -2px;
    padding: 5px;
    border: 1px solid var(--validation-error-border);
    border-top: 0;
    background: var(--validation-error-bg);
  }
  /* The list (quickInput.css, padding.css:301): 22 px rows, at most 20 shown. */
  .quick-input-list {
    max-height: 440px;
    overflow-y: auto;
    padding: 0 6px 7px;
    line-height: 22px;
  }
  .row {
    height: 22px;
    display: flex;
    align-items: center;
    padding: 0 4px;
    border-radius: var(--radius-s);
    cursor: pointer;
    white-space: nowrap;
  }
  .row:hover:not(.focused) {
    background: var(--list-hover);
  }
  .row.focused {
    background: var(--list-selected);
    color: var(--list-selected-fg);
  }
  .row.disabled {
    opacity: 0.5;
    cursor: default;
  }
  .label {
    margin-left: 5px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .highlight {
    font-weight: bold;
    color: var(--list-highlight);
  }
  .label-description {
    margin-left: 0.5em;
    font-size: 0.9em;
    opacity: 0.7;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
