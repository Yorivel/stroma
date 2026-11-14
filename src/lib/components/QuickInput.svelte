<script lang="ts">
  /*
   * VS Code's quick input (platform/quickinput/browser/*, media/quickInput.css, contrib/modernUI/.../roundedCorners.css,
   * padding.css, frostedGlass.css): the box at the top centre, over the title bar, for picking from a list (quick
   * pick) or typing a value (input box). Typing filters with VS Code's matcher (lib/filters.ts: as typed, the label's
   * start, word initials, or anywhere), best matches first, the matched letters bold and blue. Up / Down (wrapping),
   * PageUp / PageDown and Ctrl+Home / End move; Enter chooses; Escape or a click outside closes. The pointer only
   * highlights a row; it doesn't move the active one. It shows while `request` is set, and sets it back to null when it
   * closes.
   */
  import { scrollbar } from '$lib/scrollbar';
  import { tick } from 'svelte';
  import { reveal } from '$lib/dom';
  import { matchesFuzzy, type Match } from '$lib/filters';
  import { pieces } from '$lib/find';
  import { navigate } from '$lib/keys';
  import type { PickItem, QuickRequest } from '$lib/types';

  let { request = $bindable() }: { request: QuickRequest | null } = $props();

  /** Rows shown at once (quickInputList.ts: 20 of 22 px). */
  const VISIBLE = 20;

  let input = $state<HTMLInputElement>();
  let list = $state<HTMLDivElement>();
  let value = $state('');
  /** The active row as last moved to; `active` keeps it within the matches. */
  let wanted = $state(0);

  // A new request: its starting text (selected), the first row active.
  $effect(() => {
    if (!request) return;
    value = request.value ?? '';
    wanted = 0;
    tick().then(() => {
      input?.focus();
      input?.select();
    });
  });

  /** The items that match, best first (an earlier match first, then the list's own order), with their ranges. */
  const matches = $derived.by(() => {
    const items = request?.items;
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
  const active = $derived(Math.min(wanted, Math.max(0, matches.length - 1)));
  const problem = $derived(request && !request.items && request.validate ? request.validate(value) : null);
  const rowId = (i: number) => `quick-input-row-${i}`;

  function close() {
    request = null;
  }

  function moveTo(i: number) {
    wanted = i;
    reveal(list, `#${rowId(i)}`);
  }

  function choose(i: number) {
    const m = matches[i];
    if (!request || !m || m.item.disabled) return;
    const { onpick } = request;
    close();
    onpick?.(m.item);
  }

  function submit() {
    if (!request || problem || !value.trim()) return;
    const { onsubmit } = request;
    close();
    onsubmit?.(value.trim());
  }

  function keydown(e: KeyboardEvent) {
    const n = matches.length;
    // (Up / Down only: Home / End move the caret in the field; Ctrl+Home / End below move in the list.)
    const step = navigate(e.key, active, n, { orientation: 'vertical', homeEnd: false });
    if (e.key === 'Escape') close();
    else if (step !== null) moveTo(step);
    else if (e.key === 'PageDown' && n) moveTo(Math.min(n - 1, active + VISIBLE - 1));
    else if (e.key === 'PageUp' && n) moveTo(Math.max(0, active - VISIBLE + 1));
    else if (e.ctrlKey && e.key === 'End' && n) moveTo(n - 1);
    else if (e.ctrlKey && e.key === 'Home' && n) moveTo(0);
    else if (e.key === 'Enter') {
      if (request?.items) choose(active);
      else submit();
    } else return;
    e.preventDefault();
  }
</script>

{#if request}
  {@const { title, placeholder, items } = request}
  <!-- A click outside closes it, as in VS Code (it closes when it loses focus). -->
  <div class="backdrop" role="presentation" onpointerdown={close}></div>
  <div class="quick-input-widget glass" role="dialog" aria-label={title || placeholder}>
    {#if title}<div class="quick-input-titlebar"><div class="quick-input-title">{title}</div></div>{/if}
    <div class="quick-input-header">
      <div class="quick-input-box monaco-inputbox" class:invalid={problem}>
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
          aria-activedescendant={items && matches.length ? rowId(active) : undefined}
        />
      </div>
      {#if problem}<div class="quick-input-message">{problem}</div>{/if}
    </div>
    {#if items && matches.length}
      <div class="quick-input-list" id="quick-input-list" role="listbox" bind:this={list} use:scrollbar>
        {#each matches as { item, hits }, i (item.id)}
          <!-- (The field keeps the focus and its keys move the active row, as VS Code's combobox does.) -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            id={rowId(i)}
            class="row"
            class:focused={i === active}
            class:disabled={item.disabled}
            role="option"
            tabindex="-1"
            aria-selected={i === active}
            aria-disabled={item.disabled}
            onclick={() => choose(i)}
          >
            <span class="label">
              {#each pieces(item.label, hits) as piece}{#if piece.match}<span class="highlight">{piece.text}</span
                  >{:else}{piece.text}{/if}{/each}</span
            >
            {#if item.description}<span class="label-description description">{item.description}</span>{/if}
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
  /* The input (app.css .monaco-inputbox). */
  .quick-input-box {
    border: 1px solid transparent; /* (input.border: none in Dark+, but it takes its pixel: 26 px tall, as captured) */
  }
  .quick-input-box input {
    padding: 4px 6px;
    line-height: 17px;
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
  .description {
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
