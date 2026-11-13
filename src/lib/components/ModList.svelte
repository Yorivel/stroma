<script lang="ts">
  import type { ModEntry } from '$lib/types';

  let { mods = $bindable() }: { mods: ModEntry[] } = $props();

  let selected = $state<string | null>(null);
  let filter = $state('');
  let collapsed = $state<Record<string, boolean>>({});

  const enabledCount = $derived(mods.filter((m) => !m.isSeparator && m.enabled).length);
  const modCount = $derived(mods.filter((m) => !m.isSeparator).length);

  /** Rows to show: separators carry their group's size; a collapsed or filtered-out group hides its mods. */
  const rows = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    const out: { mod: ModEntry; groupSize: number; hidden: boolean }[] = [];
    let group: string | null = null;
    for (const m of mods) {
      if (m.isSeparator) {
        group = m.name;
        out.push({ mod: m, groupSize: 0, hidden: false });
        continue;
      }
      const sep = group ? out.findLast((r) => r.mod.name === group) : undefined;
      const match = !q || m.label.toLowerCase().includes(q);
      if (sep && match) sep.groupSize++;
      out.push({ mod: m, groupSize: 0, hidden: !match || (group !== null && collapsed[group] === true) });
    }
    return out.filter((r) => !r.hidden && !(r.mod.isSeparator && q && r.groupSize === 0));
  });

  function toggle(m: ModEntry, e: Event) {
    e.stopPropagation();
    m.enabled = !m.enabled;
  }
</script>

<div class="toolbar">
  <label class="filter">
    <span class="codicon codicon-filter"></span>
    <input placeholder="Filter mods" bind:value={filter} />
    <span class="count">{enabledCount} of {modCount} enabled</span>
  </label>
  <div class="spacer"></div>
  <button class="primary"><span class="codicon codicon-play"></span>Launch Game</button>
</div>

<div class="scroll">
  <div class="tree" role="tree" aria-label="Mod list">
    {#each rows as { mod, groupSize } (mod.name)}
      {#if mod.isSeparator}
        <button
          class="group"
          aria-expanded={!collapsed[mod.name]}
          onclick={() => (collapsed[mod.name] = !collapsed[mod.name])}
        >
          <span class="codicon {collapsed[mod.name] ? 'codicon-chevron-right' : 'codicon-chevron-down'}"></span>
          {mod.label}
          <span class="size">{groupSize}</span>
        </button>
      {:else}
        <div
          class="row"
          class:selected={selected === mod.name}
          class:off={!mod.enabled}
          role="treeitem"
          tabindex="-1"
          aria-selected={selected === mod.name}
          onclick={() => (selected = mod.name)}
          onkeydown={(e) => e.key === ' ' && toggle(mod, e)}
        >
          <button
            class="check"
            class:on={mod.enabled}
            role="checkbox"
            aria-checked={mod.enabled}
            aria-label="{mod.enabled ? 'Disable' : 'Enable'} {mod.label}"
            onclick={(e) => toggle(mod, e)}
          >
            {#if mod.enabled}<span class="codicon codicon-check"></span>{/if}
          </button>
          <span class="name">{mod.label}</span>
          <span class="version">{mod.version}</span>
          <span class="spacer"></span>
          {#if mod.note?.kind === 'merged'}
            <span class="note">merged</span>
          {:else if mod.note?.kind === 'conflict'}
            <span class="note warn"><span class="codicon codicon-warning"></span>overwrites {mod.note.files} files</span
            >
          {:else if mod.note?.kind === 'update'}
            <span class="note info"><span class="codicon codicon-arrow-up"></span>{mod.note.version}</span>
          {/if}
          <span class="prio">{mod.priority}</span>
        </div>
      {/if}
    {/each}
  </div>
</div>

<style>
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 20px 8px;
  }
  .filter {
    flex: 1;
    max-width: 520px;
    height: 28px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 10px;
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    color: var(--fg-muted);
  }
  .filter:focus-within {
    border-color: var(--accent);
  }
  .filter input {
    flex: 1;
    min-width: 0;
    background: none;
    border: 0;
    outline: none;
    color: var(--fg);
  }
  .count {
    font-size: 12px;
  }
  .primary {
    height: 28px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 14px;
    background: var(--accent-button);
    border-radius: var(--radius-control);
    color: #fff;
  }
  .primary:hover {
    background: var(--accent-button-hover);
  }
  .spacer {
    flex: 1;
  }
  .scroll {
    flex: 1;
    overflow: auto;
    padding-bottom: 12px;
  }
  .tree {
    display: flex;
    flex-direction: column;
  }
  .group {
    height: 28px;
    margin-top: 6px;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 22px;
    font-weight: 600;
    text-align: left;
  }
  .group .codicon {
    color: #c5c5c5;
  }
  .size {
    margin-left: 6px;
    font-weight: 400;
    color: var(--fg-muted);
  }
  .row {
    height: var(--row-height);
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0 12px;
    padding: 0 10px 0 30px;
    border-radius: var(--radius-row);
    outline: none;
  }
  .row:hover {
    background: var(--bg-hover);
  }
  .row.selected {
    background: var(--bg-selected);
  }
  .check {
    width: 16px;
    height: 16px;
    display: grid;
    place-items: center;
    border-radius: 4px;
    border: 1px solid #6b6b6b;
    background: #3c3c3c;
    color: #fff;
  }
  .check.on {
    border-color: var(--accent);
    background: var(--accent);
  }
  .check .codicon {
    font-size: 14px;
  }
  .row.off .name {
    color: var(--fg-faint);
  }
  .version {
    color: var(--fg-muted);
  }
  .note {
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--fg-muted);
  }
  .note .codicon {
    font-size: 14px;
  }
  .note.warn {
    color: var(--warn);
  }
  .note.info {
    color: var(--info);
  }
  .prio {
    width: 28px;
    text-align: right;
    color: var(--fg-faint);
    font-variant-numeric: tabular-nums;
  }
</style>
