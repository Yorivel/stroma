<script lang="ts">
  /*
   * The mod list's header: VS Code's table header (base/browser/ui/table/table.css, tableWidget.ts, the Keyboard
   * Shortcuts editor's colours; measured live 2026-12-16): 30 px, bold, a bottom line that fades in with the column
   * lines while the pointer is over the table, and a sash between two columns that trades width between them.
   *
   * Ours on top (VS Code's tables don't sort): a click on a title sorts by it, another turns the sort around (the
   * chevron beside the title says which way); dragging a title moves its column (On and Name stay first). Its
   * right-click menu (`menu`) picks the columns.
   */
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import {
    COLUMNS,
    moveColumn,
    ON_WIDTH,
    resizeColumns,
    type ColumnId,
    type Sort,
    type SortKey,
  } from '#lib/modcolumns.ts';
  import { hover } from '#lib/hover.ts';
  import { trackPointer } from '#lib/pointer.ts';
  import { sash } from '#lib/sash.ts';
  import type { MenuEntry } from '#lib/types.ts';

  let {
    columns,
    widths,
    sort,
    onsort,
    onmove,
    onresize,
    menu,
  }: {
    /** The columns after On and Name, in order. */
    columns: ColumnId[];
    widths: Record<string, number>;
    sort: Sort;
    onsort: (by: SortKey) => void;
    onmove: (columns: ColumnId[]) => void;
    onresize: (widths: Record<string, number>) => void;
    menu: () => MenuEntry[];
  } = $props();

  /** How far the pointer moves before a press becomes a drag (as the rows'). */
  const DRAG_THRESHOLD = 4;

  const titles = $derived([
    { id: 'on' as const, label: 'On', tip: undefined },
    { id: 'name' as const, label: 'Name', tip: undefined },
    ...columns.map((id) => ({
      id,
      label: COLUMNS[id].label,
      tip: id === 'priority' ? 'When two mods change the same file, the lower one in the list wins' : undefined,
    })),
  ]);

  let header = $state<HTMLDivElement>();
  /** The column dragged, and the one it would go before (a position in `columns`; its length: the end). */
  let dragged = $state<{ id: ColumnId; to: number } | null>(null);
  let stop: (() => void) | null = null;
  $effect(() => () => stop?.());

  /** A press on a title: let go where it was, a click (it sorts); moved, its column is dragged. */
  function press(e: PointerEvent, id: SortKey) {
    if (e.button !== 0) return;
    const movable = id !== 'on' && id !== 'name';
    let moving = false;
    stop = trackPointer(e, {
      move: (ev) => {
        if (!movable || (!moving && Math.abs(ev.clientX - e.clientX) <= DRAG_THRESHOLD)) return;
        moving = true;
        const cells = [...(header?.querySelectorAll('[data-column]') ?? [])];
        const after = cells.filter((c) => {
          const r = c.getBoundingClientRect();
          return ev.clientX > r.left + r.width / 2;
        });
        dragged = { id, to: after.length };
      },
      end: (_, released) => {
        if (released && !moving) onsort(id);
        else if (released && dragged) onmove(moveColumn(columns, dragged.id, dragged.to));
        dragged = null;
        stop = null;
      },
      cancel() {
        dragged = null;
        return moving;
      },
    });
  }

  /** Where the dragged column would go: the line before a column, or after the last. */
  const edgeOf = (i: number) =>
    dragged?.to === i ? 'before' : dragged?.to === columns.length && i === columns.length - 1 ? 'after' : null;

  let widthsAtStart: Record<string, number> = {};
  function startResize() {
    widthsAtStart = widths;
  }
  function resize(left: 'name' | ColumnId, dx: number) {
    onresize(resizeColumns(columns, widthsAtStart, left, dx, (header?.clientWidth ?? 0) - ON_WIDTH));
  }
  /** A double-click on a line: the two columns beside it get their starting widths back. */
  function resetWidths(left: 'name' | ColumnId) {
    const right = columns[left === 'name' ? 0 : columns.indexOf(left) + 1];
    onresize(Object.fromEntries(Object.entries(widths).filter(([id]) => id !== left && id !== right)));
  }
</script>

<!-- (a table of its own to screen readers, as the rows under it are a tree's) -->
<div class="columns" role="table" aria-label="Columns">
  <div class="monaco-table-tr" role="row" tabindex="-1" bind:this={header} {@attach contextmenu(menu)}>
    {#each titles as { id, label, tip }, n (id)}
      {const edge = $derived(n > 1 ? edgeOf(n - 2) : null)}
      <div
        class={[
          'monaco-table-th',
          {
            on: id === 'on',
            dragged: dragged?.id === id,
            'drop-before': edge === 'before',
            'drop-after': edge === 'after',
          },
        ]}
        role="columnheader"
        tabindex="-1"
        aria-sort={sort.by === id ? (sort.descending ? 'descending' : 'ascending') : 'none'}
        data-column={n > 1 ? id : undefined}
        aria-label={tip && `${label}: ${tip}`}
        {@attach tip ? hover({ text: tip }) : undefined}
        onpointerdown={(e) => press(e, id)}
      >
        {label}{#if sort.by === id}<span class="codicon codicon-chevron-{sort.descending ? 'down' : 'up'}"></span>{/if}
      </div>
    {/each}
  </div>
</div>
<!-- The column lines, over the header and the rows (not over separators, which lie above them), and their sashes. -->
<div class="lines" aria-hidden="true">
  {#each titles as { id }, n (id)}
    <div class={{ last: n === titles.length - 1 }}>
      {#if id !== 'on' && n < titles.length - 1}
        <div
          class="sash"
          {@attach sash({ onstart: startResize, onmove: (dx) => resize(id, dx), onreset: () => resetWidths(id) })}
        ></div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .columns {
    display: contents;
  }
  .monaco-table-tr,
  .lines {
    display: grid;
    grid-template-columns: var(--columns);
  }
  .monaco-table-tr {
    flex: none;
    height: 31px;
    line-height: 30px;
    font-weight: bold;
    border-bottom: 1px solid transparent;
    transition: border-color 0.2s ease-out;
  }
  /* (over rows that stand in on their cards; the column lines would run through the room between those) */
  :global(.cards) > .columns > .monaco-table-tr {
    margin: 0 var(--row-inset);
  }
  :global(.cards) > .lines {
    inset: 0 var(--row-inset) auto;
    height: 30px;
  }
  .monaco-table-th {
    position: relative;
    padding-left: 10px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    cursor: pointer;
    outline: none;
  }
  .on {
    padding-left: 30px; /* (over the checkboxes) */
  }
  .codicon {
    margin-left: 4px;
    font-size: 14px;
    vertical-align: -2px;
  }
  .on .codicon {
    margin-left: 0;
  }
  .dragged {
    opacity: 0.5;
  }
  .drop-before::before,
  .drop-after::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    background: var(--drop-line);
  }
  .drop-before::before {
    left: 0;
  }
  .drop-after::after {
    right: 0;
  }
  .lines {
    position: absolute;
    inset: 0;
    z-index: 2;
    pointer-events: none;
  }
  .lines > div {
    position: relative;
    border-right: 1px solid transparent;
    transition: border-color 0.2s ease-out;
  }
  :global(.mod-table:hover) > .columns > .monaco-table-tr,
  :global(.mod-table:hover) > .lines > div:not(.last) {
    border-color: var(--table-columns-border);
  }
  .sash {
    position: absolute;
    top: 0;
    right: -2px;
    width: 4px;
    height: 30px;
    pointer-events: auto;
    cursor: ew-resize;
    touch-action: none;
    transition: background-color 0.1s ease-out;
  }
  .sash:global(.hover) {
    background: var(--focus);
  }
</style>
