<script lang="ts" generics="Row extends TreeRow">
  /**
   * A read-only tree of a side bar view (ConflictsTree, ExplorerTree), working as VS Code's trees do: one focused and
   * selected row, the arrows, Home / End / Page Up / Page Down, Left and Right to fold, type to jump; virtual, as the
   * mod list (tree.ts). A row: its icon, its label, dimmer text after it, then at its end a count, more dim text, or
   * the `!` of a folder that isn't there (VS Code's explorerDecorationsProvider.ts), and a button. The right-click menu
   * and Enter act on the row. With `multiple`, several rows can be selected as in the Explorer (Ctrl and Shift clicks,
   * Shift with the arrows, Ctrl+A), and the menu acts on them.
   */
  import { scrollbar } from '$lib/scrollbar';
  import { untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { navigate } from '$lib/keys';
  import { contextmenu } from '$lib/contextmenu.svelte';
  import { hover } from '$lib/hover';
  import { INDENT, revealTop, ROW_HEIGHT, shownRange as shownRangeOf, TypeAhead, type TreeRow } from '$lib/tree';
  import type { MenuEntry } from '$lib/types';

  let {
    rows,
    folded,
    onfold,
    label,
    menu,
    onopen,
    onpick,
    onkey,
    multiple = false,
    onaction,
  }: {
    /** The rows showing: those under a key in `folded` left out. */
    rows: Row[];
    folded: Record<string, boolean>;
    /** A row folded or unfolded: what `folded` is now. */
    onfold: (folded: Record<string, boolean>) => void;
    /** Its name for screen readers. */
    label: string;
    /** The right-click menu of a row, with the rows selected (it among them), in the tree's order. */
    menu: (row: Row, selected: Row[]) => MenuEntry[] | null;
    /** Enter or a double click on a row. */
    onopen: (row: Row) => void;
    /** A click on a row that doesn't fold. */
    onpick?: (row: Row) => void;
    /** A key the tree has no use for, on the focused row: whether it was used. */
    onkey?: (e: KeyboardEvent, row: Row) => boolean;
    /** Several rows can be selected. */
    multiple?: boolean;
    /** A row's button was pressed. */
    onaction?: (row: Row) => void;
  } = $props();

  const id = $props.id();
  let focused = $state<string | null>(null);
  /** The selected rows' keys, and where a Shift selection starts. */
  const selection = new SvelteSet<string>();
  let anchor: string | null = null;
  let tree = $state<HTMLDivElement>();
  let scroller = $state<HTMLDivElement>();
  let viewHeight = $state(0);
  let scrollTop = $state(0);
  let scrolled = $state(false);

  const shownRange = $derived(shownRangeOf(scrollTop, viewHeight, rows.length));
  const shownRows = $derived(rows.slice(shownRange.first, shownRange.last));

  // A row gone (a mod turned off, a group folded away): no focus on it.
  $effect(() => {
    const keys = new Set(rows.map((r) => r.key));
    untrack(() => {
      if (focused && !keys.has(focused)) focused = null;
      for (const key of selection) if (!keys.has(key)) selection.delete(key);
    });
  });

  /** Makes rows the only ones selected. */
  function select(keys: string[]) {
    selection.clear();
    for (const key of keys) selection.add(key);
  }

  /** Focuses (and selects) a row, scrolling it into view; `extend`: selects from the anchor to it. */
  function setFocus(key: string, extend = false) {
    focused = key;
    const index = rows.findIndex((r) => r.key === key);
    const from = multiple && extend ? rows.findIndex((r) => r.key === anchor) : -1;
    if (from < 0) {
      anchor = key;
      select([key]);
    } else select(rows.slice(Math.min(from, index), Math.max(from, index) + 1).map((r) => r.key));
    if (!scroller || index < 0) return;
    const to = revealTop(index, scroller.scrollTop, scroller.clientHeight);
    if (to !== scroller.scrollTop) scroller.scrollTop = to;
    scrollTop = scroller.scrollTop;
  }

  function fold(row: Row, open?: boolean) {
    if (!row.foldable) return;
    onfold({ ...folded, [row.key]: open === undefined ? !folded[row.key] : !open });
  }

  /** Focuses the tree, at row `key` (it must show) or at the row focused last, else the first. */
  export function focus(key = focused ?? rows[0]?.key) {
    tree?.focus({ preventScroll: true });
    if (key) setFocus(key);
  }

  /** Selects row `key` and scrolls it into view, the focus staying where it is. */
  export const show = (key: string) => setFocus(key);

  function rowClick(e: MouseEvent, row: Row) {
    tree?.focus();
    if (multiple && e.ctrlKey) {
      if (!selection.delete(row.key)) selection.add(row.key);
      focused = anchor = row.key;
      return;
    }
    setFocus(row.key, e.shiftKey);
    if (multiple && e.shiftKey) return;
    // (a group folds with a single click, as folders do with workbench.tree.expandMode "singleClick")
    if (row.foldable) fold(row);
    else onpick?.(row);
  }

  const typeAhead = new TypeAhead();

  /** Keys while the tree has focus (listCommands.ts). */
  function treeKeydown(e: KeyboardEvent) {
    if (e.target !== tree) return;
    const at = rows.findIndex((r) => r.key === focused);
    const row = rows[at];
    if (row && onkey?.(e, row)) return e.preventDefault();
    if (multiple && e.ctrlKey && e.key === 'a') {
      select(rows.map((r) => r.key));
      return e.preventDefault();
    }
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    const page = Math.max(1, Math.floor(viewHeight / ROW_HEIGHT) - 1);
    const move = (to: number) => {
      const r = rows[Math.max(0, Math.min(rows.length - 1, to))];
      if (r) setFocus(r.key, e.shiftKey);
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
    else if (e.key === 'Escape' && focused) {
      focused = null;
      selection.clear();
    } else if (e.key.length === 1 && !e.shiftKey) {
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
    if (selection.has(row.key)) focused = row.key;
    else setFocus(row.key);
    return menu(
      row,
      rows.filter((r) => selection.has(r.key)),
    );
  }
</script>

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
    aria-label={label}
    aria-multiselectable={multiple || undefined}
    aria-activedescendant={focused && shownRows.some((r) => r.key === focused) ? `${id}-${focused}` : undefined}
    tabindex="0"
    bind:this={tree}
    onkeydown={treeKeydown}
    use:contextmenu={rowMenu}
    onclick={(e) => {
      if (e.target !== tree) return;
      focused = null;
      selection.clear();
    }}
  >
    <div class="spacer-rows" style:height="{shownRange.first * ROW_HEIGHT}px"></div>
    {#each shownRows as row, n (row.key)}
      {@const i = shownRange.first + n}
      <div
        id="{id}-{row.key}"
        class="monaco-list-row"
        class:selected={selection.has(row.key)}
        class:focused={focused === row.key}
        class:missing={row.missing}
        class:dim={row.dim}
        role="treeitem"
        tabindex="-1"
        aria-selected={selection.has(row.key)}
        aria-expanded={row.foldable ? !folded[row.key] : undefined}
        aria-level={row.depth + 1}
        aria-setsize={rows.length}
        aria-posinset={i + 1}
        data-key={row.key}
        onclick={(e) => rowClick(e, row)}
        ondblclick={() => onopen(row)}
        use:hover={{ text: row.title ?? row.label }}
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
        {#if row.icon}<span class="icon codicon codicon-{row.icon}"></span>{/if}
        <span class="name">{row.label}</span>
        {#if row.description}<span class="label-description name">{row.description}</span>{/if}
        {#if row.badge !== undefined}<span class="count-badge">{row.badge}</span>{/if}
        {#if row.missing}<span class="decoration">!</span>{/if}
        {#if row.aside}<span class="label-description aside">{row.aside}</span>{/if}
        {#if row.action}
          <button
            class="icon-button action"
            class:always={row.action.always}
            class:last={!row.aside}
            tabindex="-1"
            aria-label={row.action.label}
            use:hover={{ text: row.action.label }}
            onclick={(e) => {
              e.stopPropagation();
              onaction?.(row);
            }}
            ondblclick={(e) => e.stopPropagation()}
          >
            <span class="codicon codicon-{row.action.icon}"></span>
          </button>
        {/if}
      </div>
    {/each}
    <div class="spacer-rows" style:height="{(rows.length - shownRange.last) * ROW_HEIGHT}px"></div>
  </div>
</div>

<style>
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .scroll.scrolled {
    box-shadow: var(--scrollbar-shadow) 0 6px 6px -6px inset;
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
  /* (iconlabel.css: the icon 16 px, 6 px before the label) */
  .icon {
    flex-shrink: 0;
    width: 16px;
    padding-right: 6px;
    box-sizing: content-box;
    font-size: 16px;
    color: var(--fg-icon);
  }
  .dim :is(.name, .icon, .aside) {
    color: var(--fg-deemphasized);
  }
  /* (its room stays while it is hidden, so what is before it doesn't move) */
  .action {
    flex-shrink: 0;
    margin-left: 4px;
    color: inherit;
  }
  .action.last {
    margin-left: auto;
  }
  .action:not(.always) {
    visibility: hidden;
  }
  .monaco-list-row:is(:hover, .focused) .action {
    visibility: visible;
  }
  /* A folder that isn't there (explorerDecorationsProvider.ts: an unresolvable root, its letter and label in
     list.invalidItemForeground). */
  .missing .name,
  .missing .icon,
  .decoration {
    color: var(--list-invalid-fg);
  }
  .decoration {
    margin-left: auto;
    padding: 0 2px 0 8px;
    font-size: 0.9em;
    font-weight: 600;
  }
</style>
