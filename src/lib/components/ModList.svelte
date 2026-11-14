<script lang="ts">
  /*
   * The mod list of a game's active profile: groups under their separators, enable checkboxes, selection, VS Code's
   * find box (Ctrl+F) and drag to reorder. Changes go to the core through `ontoggle` / `onmove`; the list shows what
   * the core answers, so it always matches what is saved.
   *
   * Dragging: press on a row (or a separator) and move more than 4 px; a line shows where it will land (above or below
   * the row under the pointer, by which half it is over), Escape cancels.
   */
  import { tick, untrack } from 'svelte';
  import FindWidget from './FindWidget.svelte';
  import { matcher, pieces, ranges, type FindOptions, type Matcher } from '$lib/find';
  import type { Entry } from '$lib/types';

  let {
    entries,
    ontoggle,
    onmove,
  }: {
    entries: Entry[];
    ontoggle: (name: string, enabled: boolean) => void;
    /** Move the entry at `from` so it lands at `to` (positions in `entries`; `to` may be its length). */
    onmove: (from: number, to: number) => void;
  } = $props();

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
    for (const e of entries) {
      if (e.isSeparator) continue;
      const found = ranges(e.name, search.regex);
      if (found.length) out.set(e.name, found);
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
    for (const e of entries) {
      if (e.isSeparator) group = e.name;
      else if (e.name === name) return group;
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
    if (drag && e.key === 'Escape') {
      endDrag(false);
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'f') {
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

  interface Row {
    entry: Entry;
    /** Its position in `entries`. */
    index: number;
    groupSize: number;
    hidden: boolean;
  }

  /** Rows to show: separators carry their group's (visible) size; collapsed groups and, while filtering, mods that
   *  don't match are left out, and so are groups left empty by the filter. */
  const rows = $derived.by(() => {
    const out: Row[] = [];
    let group: Row | null = null;
    entries.forEach((entry, index) => {
      if (entry.isSeparator) {
        group = { entry, index, groupSize: 0, hidden: false };
        out.push(group);
        return;
      }
      const shown = !filtering || hits.has(entry.name);
      if (group && shown) group.groupSize++;
      out.push({ entry, index, groupSize: 0, hidden: !shown || (group !== null && collapsed[group.entry.name]) });
    });
    return out.filter((r) => !r.hidden && !(r.entry.isSeparator && filtering && r.groupSize === 0));
  });

  function toggle(entry: Entry, e: Event) {
    e.stopPropagation();
    ontoggle(entry.name, !entry.enabled);
  }

  // --- Drag to reorder
  interface Drag {
    from: number;
    label: string;
    startX: number;
    startY: number;
    x: number;
    y: number;
    moving: boolean;
    /** Where it would land (a position in `entries`), or -1. */
    to: number;
  }
  let drag = $state<Drag | null>(null);
  /** A drag just ended: the click that follows it mustn't select or fold. */
  let justDragged = false;

  function pointerDown(e: PointerEvent, row: Row) {
    if (e.button !== 0 || (e.target as HTMLElement).closest('.check')) return;
    drag = {
      from: row.index,
      label: row.entry.name,
      startX: e.clientX,
      startY: e.clientY,
      x: e.clientX,
      y: e.clientY,
      moving: false,
      to: -1,
    };
    window.addEventListener('pointermove', pointerMove);
    window.addEventListener('pointerup', pointerUp, { once: true });
  }

  function pointerMove(e: PointerEvent) {
    if (!drag) return;
    drag.x = e.clientX;
    drag.y = e.clientY;
    if (!drag.moving && Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) > 4) drag.moving = true;
    if (!drag.moving) return;
    const over = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-index]');
    if (!over) {
      drag.to = -1;
      return;
    }
    const r = over.getBoundingClientRect();
    const i = Number(over.dataset.index);
    drag.to = e.clientY < r.top + r.height / 2 ? i : i + 1;
  }

  function pointerUp() {
    endDrag(true);
  }

  function endDrag(drop: boolean) {
    window.removeEventListener('pointermove', pointerMove);
    if (drag?.moving) {
      justDragged = true;
      setTimeout(() => (justDragged = false));
      const { from, to } = drag;
      if (drop && to >= 0 && to !== from && to !== from + 1) onmove(from, to);
    }
    drag = null;
  }

  /** Which edge of a row shows the landing line. */
  function dropEdge(index: number): 'before' | 'after' | null {
    if (!drag?.moving || drag.to < 0) return null;
    if (drag.to === index) return 'before';
    if (drag.to === index + 1) return 'after';
    return null;
  }

  function select(name: string) {
    if (!justDragged) selected = name;
  }

  function fold(name: string) {
    if (!justDragged) collapsed[name] = !collapsed[name];
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="area" class:dragging={drag?.moving}>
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

  {#if entries.length === 0}
    <div class="empty">
      <p>No mods in this profile yet.</p>
      <p class="muted">
        Installing mods comes next (milestone M2). Mod folders put into this game's Mods folder show up here.
      </p>
    </div>
  {:else}
    <div class="scroll" class:scrolled onscroll={(e) => (scrolled = e.currentTarget.scrollTop > 0)}>
      <div class="tree" role="tree" aria-label="Mod list" tabindex="-1" bind:this={list}>
        {#each rows as row ((row.entry.isSeparator ? 's:' : 'm:') + row.entry.name)}
          {@const entry = row.entry}
          {@const edge = dropEdge(row.index)}
          {#if entry.isSeparator}
            <button
              class="group"
              class:drop-before={edge === 'before'}
              class:drop-after={edge === 'after'}
              class:lifted={drag?.moving && drag.from === row.index}
              data-index={row.index}
              aria-expanded={!collapsed[entry.name]}
              onpointerdown={(e) => pointerDown(e, row)}
              onclick={() => fold(entry.name)}
            >
              <span class="codicon {collapsed[entry.name] ? 'codicon-chevron-right' : 'codicon-chevron-down'}"></span>
              {entry.name}
              <span class="size">{row.groupSize}</span>
            </button>
          {:else}
            {@const found = hits.get(entry.name)}
            <div
              class="row"
              class:selected={selected === entry.name}
              class:off={!entry.enabled}
              class:drop-before={edge === 'before'}
              class:drop-after={edge === 'after'}
              class:lifted={drag?.moving && drag.from === row.index}
              role="treeitem"
              tabindex="-1"
              data-name={entry.name}
              data-index={row.index}
              aria-selected={selected === entry.name}
              onpointerdown={(e) => pointerDown(e, row)}
              onclick={() => select(entry.name)}
              onkeydown={(e) => e.key === ' ' && toggle(entry, e)}
            >
              <button
                class="check"
                class:on={entry.enabled}
                role="checkbox"
                aria-checked={entry.enabled}
                aria-label="{entry.enabled ? 'Disable' : 'Enable'} {entry.name}"
                onclick={(e) => toggle(entry, e)}
              >
                {#if entry.enabled}<span class="codicon codicon-check"></span>{/if}
              </button>
              <span class="name">
                {#if found}
                  {@const isCurrent = hitNames[current] === entry.name}
                  {#each pieces(entry.name, found) as piece}
                    {#if piece.match}<mark class:current={isCurrent}>{piece.text}</mark>{:else}{piece.text}{/if}
                  {/each}
                {:else}
                  {entry.name}
                {/if}
              </span>
              {#if entry.version}<span class="version">{entry.version}</span>{/if}
              <span class="spacer"></span>
              {#if entry.missing}
                <span class="note warn"><span class="codicon codicon-warning"></span>folder missing</span>
              {/if}
              <span class="prio">{entry.priority}</span>
            </div>
          {/if}
        {/each}
      </div>
    </div>
  {/if}
</div>

{#if drag?.moving}
  <!-- What is being dragged, following the pointer (VS Code shows the item's label). -->
  <div class="ghost" style:left="{drag.x + 12}px" style:top="{drag.y + 8}px">{drag.label}</div>
{/if}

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
  .area.dragging {
    user-select: none;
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
  .empty {
    padding: 24px 32px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .empty p {
    margin: 0;
  }
  .muted {
    color: var(--fg-muted);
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
  /* The landing line while dragging. */
  .drop-before {
    box-shadow: inset 0 2px 0 var(--bg-drop-line);
  }
  .drop-after {
    box-shadow: inset 0 -2px 0 var(--bg-drop-line);
  }
  .lifted {
    opacity: 0.5;
  }
  .ghost {
    position: fixed;
    z-index: 1000;
    padding: 2px 8px;
    background: var(--bg-widget);
    border: 1px solid var(--border-widget);
    border-radius: var(--radius-item);
    box-shadow: 0 0 8px 2px var(--shadow);
    pointer-events: none;
    white-space: nowrap;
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
  .prio {
    width: 28px;
    text-align: right;
    color: var(--fg-faint);
    font-variant-numeric: tabular-nums;
  }
</style>
