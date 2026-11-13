<script lang="ts">
  /*
   * The mod list: groups under their separators, enable checkboxes, selection, and VS Code's find box (Ctrl+F) over
   * it. Find highlights the matching names, moves the selection to the current match (expanding its group), and can
   * show only the matches.
   */
  import { tick, untrack } from 'svelte';
  import FindWidget from './FindWidget.svelte';
  import { matcher, pieces, ranges, type FindOptions, type Matcher } from '$lib/find';
  import type { ModEntry } from '$lib/types';

  let { mods = $bindable() }: { mods: ModEntry[] } = $props();

  let selected = $state<string | null>(null);
  let collapsed = $state<Record<string, boolean>>({});
  /** The list is scrolled down: VS Code's shadow shows under the breadcrumbs. */
  let scrolled = $state(false);
  let list = $state<HTMLDivElement>();

  // --- Find (Ctrl+F)
  let findOpen = $state(false);
  let query = $state('');
  let options = $state<FindOptions>({ matchCase: false, wholeWord: false, regex: false });
  let onlyMatches = $state(false);
  /** Index into `hitNames` of the current match, or -1. */
  let current = $state(-1);
  let finder = $state<FindWidget>();

  const search: Matcher = $derived(findOpen ? matcher(query, options) : { kind: 'empty' });
  /** Matching mods (by name, in list order) and where their names match. */
  const hits = $derived.by(() => {
    const out = new Map<string, [number, number][]>();
    if (search.kind !== 'ok') return out;
    for (const m of mods) {
      if (m.isSeparator) continue;
      const found = ranges(m.label, search.regex);
      if (found.length) out.set(m.name, found);
    }
    return out;
  });
  const hitNames = $derived([...hits.keys()]);
  // A string, so toggling a mod (which rebuilds `hits`) doesn't count as a new search.
  const hitKey = $derived(hitNames.join('\n'));

  // A new search jumps to its first match, as VS Code does while typing. Only the search is tracked: moving between
  // matches (which reads and writes `current`) must not count as a new search.
  $effect(() => {
    const empty = hitKey === '';
    untrack(() => {
      if (empty) current = -1;
      else go(0);
    });
  });

  /** The separator a mod sits under, if any. */
  function groupOf(name: string): string | null {
    let group: string | null = null;
    for (const m of mods) {
      if (m.isSeparator) group = m.name;
      else if (m.name === name) return group;
    }
    return null;
  }

  /** Makes match `index` current (wrapping around), selects its mod and scrolls it into view. */
  async function go(index: number) {
    const n = hitNames.length;
    if (n === 0) return;
    current = ((index % n) + n) % n;
    const name = hitNames[current];
    selected = name;
    const group = groupOf(name);
    if (group && collapsed[group]) collapsed[group] = false;
    await tick();
    list?.querySelector(`[data-name="${CSS.escape(name)}"]`)?.scrollIntoView({ block: 'nearest' });
  }

  async function openFind() {
    findOpen = true;
    await tick();
    finder?.focus();
  }

  function closeFind() {
    findOpen = false;
    // Back to the list, as VS Code returns the focus to the editor.
    const row = selected ? list?.querySelector<HTMLElement>(`[data-name="${CSS.escape(selected)}"]`) : null;
    (row ?? list)?.focus();
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      openFind();
    } else if (findOpen && e.key === 'Escape') {
      closeFind();
    } else if (findOpen && e.key === 'F3') {
      e.preventDefault();
      go(e.shiftKey ? current - 1 : current + 1);
    }
  }

  // --- Rows
  const filtering = $derived(onlyMatches && search.kind === 'ok');

  /** Rows to show: separators carry their group's (visible) size; collapsed groups and, while filtering, mods that
   *  don't match are left out, and so are groups left empty by the filter. */
  const rows = $derived.by(() => {
    const out: { mod: ModEntry; groupSize: number; hidden: boolean }[] = [];
    let group: { mod: ModEntry; groupSize: number; hidden: boolean } | null = null;
    for (const m of mods) {
      if (m.isSeparator) {
        group = { mod: m, groupSize: 0, hidden: false };
        out.push(group);
        continue;
      }
      const shown = !filtering || hits.has(m.name);
      if (group && shown) group.groupSize++;
      out.push({ mod: m, groupSize: 0, hidden: !shown || (group !== null && collapsed[group.mod.name] === true) });
    }
    return out.filter((r) => !r.hidden && !(r.mod.isSeparator && filtering && r.groupSize === 0));
  });

  function toggle(m: ModEntry, e: Event) {
    e.stopPropagation();
    m.enabled = !m.enabled;
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="area">
  <FindWidget
    bind:this={finder}
    open={findOpen}
    bind:query
    bind:options
    bind:filter={onlyMatches}
    total={hitNames.length}
    {current}
    invalid={search.kind === 'invalid'}
    onnext={() => go(current + 1)}
    onprevious={() => go(current - 1)}
    onclose={closeFind}
  />

  <div class="scroll" class:scrolled onscroll={(e) => (scrolled = e.currentTarget.scrollTop > 0)}>
    <div class="tree" role="tree" aria-label="Mod list" tabindex="-1" bind:this={list}>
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
          {@const found = hits.get(mod.name)}
          <div
            class="row"
            class:selected={selected === mod.name}
            class:off={!mod.enabled}
            role="treeitem"
            tabindex="-1"
            data-name={mod.name}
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
            <span class="name">
              {#if found}
                {@const isCurrent = hitNames[current] === mod.name}
                {#each pieces(mod.label, found) as piece}
                  {#if piece.match}<mark class:current={isCurrent}>{piece.text}</mark>{:else}{piece.text}{/if}
                {/each}
              {:else}
                {mod.label}
              {/if}
            </span>
            <span class="version">{mod.version}</span>
            <span class="spacer"></span>
            {#if mod.note?.kind === 'merged'}
              <span class="note">merged</span>
            {:else if mod.note?.kind === 'conflict'}
              <span class="note warn"
                ><span class="codicon codicon-warning"></span>overwrites {mod.note.files} files</span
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
</div>

<style>
  /* Clips the find box while it slides in from above. */
  .area {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .scroll {
    flex: 1;
    overflow: auto;
    padding: 4px 0 12px;
  }
  .scroll.scrolled {
    box-shadow: var(--scroll-shadow) 0 6px 6px -6px inset;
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
    cursor: pointer;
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
  mark {
    background: var(--bg-match);
    color: inherit;
    border-radius: 2px;
  }
  mark.current {
    background: var(--bg-match-current);
  }
  .version {
    color: var(--fg-muted);
  }
  .spacer {
    flex: 1;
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
