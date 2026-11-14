<script lang="ts">
  /*
   * VS Code's quick input: the box that drops in at the top centre for picking from a list (quick pick) or typing a
   * value (input box). Type to filter (the matching letters are highlighted), Up / Down to move, Enter to choose,
   * Escape or a click outside to close. Used for "Add a Game" and naming profiles.
   */
  import { tick } from 'svelte';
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
  let active = $state(0);

  /** The items whose label contains the typed letters in order, with the matched positions. */
  const matches = $derived.by(() => {
    if (!items) return [];
    const q = value.trim().toLowerCase();
    const out: { item: PickItem; hits: Set<number> }[] = [];
    for (const item of items) {
      const hits = new Set<number>();
      const label = item.label.toLowerCase();
      let at = 0;
      for (const ch of q) {
        const i = label.indexOf(ch, at);
        if (i < 0) break;
        hits.add(i);
        at = i + 1;
      }
      if (hits.size === q.replace(/\s/g, '').length || q === '') out.push({ item, hits });
    }
    return out;
  });
  const problem = $derived(!items && validate ? validate(value) : null);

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

  function choose(i: number) {
    const m = matches[i];
    if (!m || m.item.disabled) return;
    open = false;
    onpick?.(m.item);
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      open = false;
    } else if (e.key === 'ArrowDown' && matches.length) {
      e.preventDefault();
      active = (active + 1) % matches.length;
    } else if (e.key === 'ArrowUp' && matches.length) {
      e.preventDefault();
      active = (active - 1 + matches.length) % matches.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (items) choose(active);
      else if (!problem && value.trim()) {
        open = false;
        onsubmit?.(value.trim());
      }
    }
  }
</script>

{#if open}
  <!-- A click outside closes it, as in VS Code. -->
  <div class="backdrop" role="presentation" onpointerdown={() => (open = false)}></div>
  <div class="quick" role="dialog" aria-label={title || placeholder}>
    {#if title}<div class="title">{title}</div>{/if}
    <div class="field" class:invalid={problem}>
      <input
        bind:this={input}
        bind:value
        {placeholder}
        aria-label={placeholder}
        spellcheck="false"
        onkeydown={keydown}
        role="combobox"
        aria-expanded={!!items}
        aria-controls="quick-list"
      />
    </div>
    {#if problem}<div class="message">{problem}</div>{/if}
    {#if items}
      <div class="list" id="quick-list" role="listbox">
        {#each matches as { item, hits }, i (item.id)}
          <div
            class="row"
            class:active={i === active}
            class:disabled={item.disabled}
            role="option"
            tabindex="-1"
            aria-selected={i === active}
            aria-disabled={item.disabled}
            onpointerenter={() => (active = i)}
            onclick={() => choose(i)}
            onkeydown={() => {}}
          >
            <span class="label">
              {#each item.label.split('') as ch, k}{#if hits.has(k)}<b>{ch}</b>{:else}{ch}{/if}{/each}
            </span>
            {#if item.description}<span class="description">{item.description}</span>{/if}
          </div>
        {:else}
          <div class="empty">No matching results</div>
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
  .quick {
    position: fixed;
    top: calc(var(--title-height) + 6px);
    left: 50%;
    transform: translateX(-50%);
    z-index: 960;
    width: min(600px, calc(100vw - 32px));
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 6px;
    background: var(--bg-widget);
    border: 1px solid var(--border-widget);
    border-radius: var(--radius-large);
    box-shadow: 0 0 8px 2px var(--shadow);
  }
  .title {
    padding: 2px 4px 4px;
    text-align: center;
    color: var(--fg);
  }
  .field {
    height: 26px;
    display: flex;
    border: 1px solid var(--focus-border);
    border-radius: var(--radius-item);
    background: var(--bg-find-input);
  }
  .field.invalid {
    border-color: var(--error-border);
  }
  .field input {
    flex: 1;
    min-width: 0;
    padding: 0 6px;
    background: none;
    border: 0;
    outline: none;
    color: var(--fg);
    user-select: text;
  }
  .message {
    padding: 4px 6px;
    border: 1px solid var(--error-border);
    border-radius: var(--radius-item);
    background: #5a1d1d;
    font-size: 12px;
  }
  .list {
    max-height: min(440px, 60vh);
    overflow-y: auto;
  }
  .row {
    height: 22px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 8px;
    border-radius: var(--radius-item);
    cursor: pointer;
    white-space: nowrap;
  }
  .row.active {
    background: var(--bg-selected);
    outline: 1px solid var(--focus-border);
    outline-offset: -1px;
  }
  .row.disabled {
    opacity: 0.5;
    cursor: default;
  }
  .label {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .label b {
    color: var(--fg-match);
    font-weight: 600;
  }
  .description {
    margin-left: auto;
    color: var(--fg-muted);
    font-size: 12px;
  }
  .empty {
    padding: 4px 8px;
    color: var(--fg-muted);
  }
</style>
