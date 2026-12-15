<script lang="ts">
  /**
   * The Conflicts view's tree (M4, #9): each enabled mod that shares files with another, its Winning and Losing files
   * (as MO2's Conflicts tab splits them) and, at each file's end, the mods it wins over or loses to. Laid out as VS
   * Code's Search results (a group with its count, the files with their folder after the name), and it works as
   * VS Code's trees do: one focused and selected row, the arrows, Home / End / Page Up / Page Down, Left and Right to
   * fold, type to jump; virtual, as the mod list (tree.ts). Read only: the right-click menu and Enter act on the row.
   */
  import { scrollbar } from '$lib/scrollbar';
  import { untrack } from 'svelte';
  import { navigate } from '$lib/keys';
  import { contextmenu } from '$lib/contextmenu.svelte';
  import { hover } from '$lib/hover';
  import {
    conflictRows,
    INDENT,
    revealTop,
    ROW_HEIGHT,
    shownRange as shownRangeOf,
    TypeAhead,
    type ConflictRow,
  } from '$lib/tree';
  import type { MenuEntry, ModConflicts } from '$lib/types';

  let {
    conflicts,
    menu,
    onopen,
    onreveal,
  }: {
    /** The core's answer (core: conflicts.rs). */
    conflicts: ModConflicts[];
    /** The right-click menu of a row. */
    menu: (row: ConflictRow) => MenuEntry[] | null;
    /** Enter or a double click on a mod's or a file's row. */
    onopen: (row: ConflictRow) => void;
    /** Shift+Alt+R (the Explorer's Reveal in File Explorer) on a row. */
    onreveal: (row: ConflictRow) => void;
  } = $props();

  let folded = $state<Record<string, boolean>>({});
  let focused = $state<string | null>(null);
  let tree = $state<HTMLDivElement>();
  let scroller = $state<HTMLDivElement>();
  let viewHeight = $state(0);
  let scrollTop = $state(0);
  let scrolled = $state(false);

  const rows = $derived(conflictRows(conflicts, folded));
  const shownRange = $derived(shownRangeOf(scrollTop, viewHeight, rows.length));
  const shownRows = $derived(rows.slice(shownRange.first, shownRange.last));

  // A row gone (a mod turned off, a group folded away): no focus on it.
  $effect(() => {
    const keys = new Set(rows.map((r) => r.key));
    untrack(() => {
      if (focused && !keys.has(focused)) focused = null;
    });
  });

  /** Focuses (and selects) a row, scrolling it into view. */
  function setFocus(key: string) {
    focused = key;
    const index = rows.findIndex((r) => r.key === key);
    if (!scroller || index < 0) return;
    const to = revealTop(index, scroller.scrollTop, scroller.clientHeight);
    if (to !== scroller.scrollTop) scroller.scrollTop = to;
    scrollTop = scroller.scrollTop;
  }

  function fold(row: ConflictRow, open?: boolean) {
    if (!row.foldable) return;
    folded = { ...folded, [row.key]: open === undefined ? !folded[row.key] : !open };
  }

  /** Focuses mod `name`'s row, unfolded (the mod list's Show Conflicts). */
  export function reveal(name: string) {
    const key = `m:${name}`;
    if (folded[key]) folded = { ...folded, [key]: false };
    tree?.focus({ preventScroll: true });
    setFocus(key);
  }

  /** Folds every mod (the view's Collapse All, as the Search view's). */
  export function collapseAll() {
    folded = Object.fromEntries(conflicts.map((m) => [`m:${m.name}`, true]));
    focused = null;
  }

  function rowClick(row: ConflictRow) {
    tree?.focus();
    setFocus(row.key);
    // (a group folds with a single click, as folders do with workbench.tree.expandMode "singleClick")
    fold(row);
  }

  const typeAhead = new TypeAhead();

  /** Keys while the tree has focus (listCommands.ts). */
  function treeKeydown(e: KeyboardEvent) {
    if (e.target !== tree) return;
    const at = rows.findIndex((r) => r.key === focused);
    const row = rows[at];
    if (e.key.toLowerCase() === 'r' && e.shiftKey && e.altKey && !e.ctrlKey && !e.metaKey && row) {
      e.preventDefault();
      return onreveal(row);
    }
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    const page = Math.max(1, Math.floor(viewHeight / ROW_HEIGHT) - 1);
    const move = (to: number) => {
      const r = rows[Math.max(0, Math.min(rows.length - 1, to))];
      if (r) setFocus(r.key);
    };
    const step = navigate(e.key, at, rows.length, { orientation: 'vertical', wrap: false, start: 'first' });
    if (step !== null) move(step);
    else if (e.key === 'PageDown') move(at + page);
    else if (e.key === 'PageUp') move(at - page);
    else if (e.key === 'ArrowLeft' && row) {
      if (row.foldable && !folded[row.key]) fold(row, false);
      else if (row.depth > 0) move(rows.slice(0, at).findLastIndex((r) => r.depth < row.depth));
    } else if (e.key === 'ArrowRight' && row?.foldable) {
      if (folded[row.key]) fold(row, true);
      else if (rows[at + 1]?.depth === row.depth + 1) move(at + 1);
    } else if (e.key === ' ' && row) fold(row);
    else if (e.key === 'Enter' && row) onopen(row);
    else if (e.key === 'Escape') focused = null;
    else if (e.key.length === 1 && !e.shiftKey) {
      const to = typeAhead.find(
        e.key,
        at,
        rows.map((r) => r.label),
      );
      if (to >= 0) setFocus(rows[to].key);
    } else return;
    e.preventDefault();
  }

  function rowMenu(target: Element): MenuEntry[] | null {
    const key = target === tree ? focused : target.closest<HTMLElement>('[data-key]')?.dataset.key;
    const row = key ? rows.find((r) => r.key === key) : undefined;
    if (!row) return null;
    focused = row.key;
    return menu(row);
  }
</script>

{#if !conflicts.length}
  <p class="message">No enabled mods share a file: each file the game gets has one mod to come from.</p>
{:else}
  <div
    class="scroll"
    class:scrolled
    bind:this={scroller}
    bind:clientHeight={viewHeight}
    onscroll={(e) => {
      scrollTop = e.currentTarget.scrollTop;
      scrolled = scrollTop > 0;
    }}
    use:scrollbar
  >
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
      class="monaco-list tree-list twisties"
      role="tree"
      aria-label="Conflicts"
      aria-activedescendant={focused && shownRows.some((r) => r.key === focused) ? `conflict-${focused}` : undefined}
      tabindex="0"
      bind:this={tree}
      onkeydown={treeKeydown}
      use:contextmenu={rowMenu}
      onclick={(e) => e.target === tree && (focused = null)}
    >
      <div class="spacer-rows" style:height="{shownRange.first * ROW_HEIGHT}px"></div>
      {#each shownRows as row, n (row.key)}
        {@const i = shownRange.first + n}
        <div
          id="conflict-{row.key}"
          class="monaco-list-row"
          class:selected={focused === row.key}
          class:focused={focused === row.key}
          role="treeitem"
          tabindex="-1"
          aria-selected={focused === row.key}
          aria-expanded={row.foldable ? !folded[row.key] : undefined}
          aria-level={row.depth + 1}
          aria-setsize={rows.length}
          aria-posinset={i + 1}
          data-key={row.key}
          onclick={() => rowClick(row)}
          ondblclick={() => (!row.foldable || row.depth === 0 ? onopen(row) : undefined)}
          use:hover={{ text: row.path ?? row.label }}
        >
          <span class="indent" class:guide={row.depth > 0} style:width="{row.depth * INDENT}px"></span>
          <span
            style:padding-left="{INDENT + row.depth * INDENT}px"
            class="twistie"
            class:collapsible={row.foldable}
            class:collapsed={row.foldable && folded[row.key]}
          >
            {#if row.foldable}<span class="codicon codicon-chevron-down"></span>{/if}
          </span>
          <span class="name">{row.label}</span>
          {#if row.description}<span class="label-description name">{row.description}</span>{/if}
          {#if row.badge !== undefined}<span class="count-badge">{row.badge}</span>{/if}
          {#if row.aside}<span class="label-description aside">{row.aside}</span>{/if}
        </div>
      {/each}
      <div class="spacer-rows" style:height="{(rows.length - shownRange.last) * ROW_HEIGHT}px"></div>
    </div>
  </div>
{/if}

<style>
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .scroll.scrolled {
    box-shadow: var(--scrollbar-shadow) 0 6px 6px -6px inset;
  }
  /* (as the side bar's own messages) */
  .message {
    margin: 0;
    padding: 5px 9px 5px 20px;
    overflow-wrap: anywhere;
  }
  /* In a narrow side bar the name gives way last: the folder and the other mods shorten first. */
  .name,
  .aside {
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .name {
    flex-shrink: 0;
    max-width: 70%;
  }
  .name.label-description {
    flex-shrink: 1;
  }
  /* (the badge and the other mods at the row's end: 12 px in from it, as Search's file count) */
  .count-badge,
  .aside {
    margin-left: auto;
    margin-right: 2px;
  }
  .count-badge {
    flex-shrink: 0;
  }
  .aside {
    padding-left: 8px;
  }
</style>
