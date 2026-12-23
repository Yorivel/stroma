<script lang="ts" generics="Row extends TreeRow">
  /**
   * A read-only tree of a side bar view (ConflictsTree, GameFolderTree), working as VS Code's trees do: one focused and
   * selected row, the arrows, Home / End / Page Up / Page Down, Left and Right to fold, type to jump; virtual, as the
   * mod list (tree.ts). A row: its icon, its label, dimmer text after it, then at its end a count, more dim text, or
   * the `!` of a folder that isn't there (VS Code's explorerDecorationsProvider.ts), and a button. The right-click menu
   * and Enter act on the row. With `multiple`, several rows can be selected as in the Explorer (Ctrl and Shift clicks,
   * Shift with the arrows, Ctrl+A), and the menu acts on them. Rows can have a checkbox (`oncheck`, Space too), be
   * dragged into others (`drop`), and have their name typed in place (`edit`).
   */
  import { keepsFocus, takesFocus } from '#lib/focus.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { untrack, type Snippet } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { navigate } from '#lib/keys.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { DRAG_IMAGE_OFFSET, DRAG_THRESHOLD, trackPointer } from '#lib/pointer.ts';
  import { INDENT, revealTop, ROW_HEIGHT, shownRange as shownRangeOf, TypeAhead, type TreeRow } from '#lib/tree.ts';
  import type { MenuEntry } from '#lib/types.ts';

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
    oncheck,
    drop,
    edit = null,
    first = false,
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
    onkey?: (e: KeyboardEvent, row: Row, selected: Row[]) => boolean;
    /** Several rows can be selected. */
    multiple?: boolean;
    /** A row's button was pressed. */
    onaction?: (row: Row) => void;
    /** A row's checkbox was pressed. */
    oncheck?: (row: Row) => void;
    /** Rows can be dragged: whether `to` takes `row`, and putting it there. */
    drop?: { takes: (row: Row, to: Row) => boolean; put: (row: Row, to: Row) => void };
    /** The row (by its key) whose name is typed, and the box for it. */
    edit?: { key: string; box: Snippet } | null;
    /** It takes the focus when the window or view it is in opens (lib/focus.ts). */
    first?: boolean;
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

  // Dragging a row into another (listView.ts; pointer events, as HTML5 drags are dead in this window: viewdrag.svelte.ts)
  let drag = $state<{ row: Row; x: number; y: number; to: string | null } | null>(null);
  let stopDrag: (() => void) | null = null;
  /** A drag just ended: the click after it mustn't select or fold. */
  let justDragged = false;
  function press(e: PointerEvent, row: Row) {
    if (!drop || e.button !== 0 || (e.target instanceof Element && e.target.closest('button, input'))) return;
    const move = (m: PointerEvent) => {
      if (!drag && Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) <= DRAG_THRESHOLD) return;
      const over = document.elementFromPoint(m.clientX, m.clientY)?.closest<HTMLElement>('[data-key]');
      const to = over && tree?.contains(over) ? rows.find((r) => r.key === over.dataset.key) : undefined;
      drag = { row, x: m.clientX, y: m.clientY, to: to && drop.takes(row, to) ? to.key : null };
      document.documentElement.classList.add('dragging-view');
      document.documentElement.classList.toggle('drop-here', drag.to !== null);
    };
    stopDrag = trackPointer(e, { move, end: (_, released) => endDrag(released) });
  }
  function endDrag(released: boolean) {
    stopDrag?.();
    stopDrag = null;
    if (!drag) return;
    document.documentElement.classList.remove('dragging-view', 'drop-here');
    justDragged = true;
    setTimeout(() => (justDragged = false));
    const { row, to } = drag;
    drag = null;
    const target = rows.find((r) => r.key === to);
    if (released && target) drop?.put(row, target);
  }
  $effect(() => () => endDrag(false));

  function rowClick(e: MouseEvent, row: Row) {
    if (justDragged) return;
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
    // (as the menu: the selection when the row is in it, else the row alone)
    const picked = row && !selection.has(row.key) ? [row] : rows.filter((r) => selection.has(r.key));
    if (row && onkey?.(e, row, picked)) return e.preventDefault();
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
    } else if (e.key === ' ' && row) {
      if (oncheck) oncheck(row);
      else fold(row);
    } else if (e.key === 'Enter' && row) onopen(row);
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

<svelte:window
  onkeydowncapture={(e) => {
    if (!drag || e.key !== 'Escape') return;
    e.stopPropagation(); // (Escape ends the drag, not what the tree is in)
    endDrag(false);
  }}
/>

<div
  class={['scroll', { scrolled }]}
  bind:this={scroller}
  bind:clientHeight={viewHeight}
  onscroll={(e) => {
    scrollTop = e.currentTarget.scrollTop;
    scrolled = scrollTop > 0;
  }}
  {@attach scrollbar()}
>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class={['monaco-list tree-list twisties', { dragging: drag }]}
    role="tree"
    aria-label={label}
    aria-multiselectable={multiple || undefined}
    aria-activedescendant={focused && shownRows.some((r) => r.key === focused) ? `${id}-${focused}` : undefined}
    tabindex="0"
    bind:this={tree}
    onkeydown={treeKeydown}
    {@attach keepsFocus()}
    {@attach first && takesFocus()}
    {@attach contextmenu(rowMenu)}
    onclick={(e) => {
      if (e.target !== tree) return;
      focused = null;
      selection.clear();
    }}
  >
    <div class="spacer-rows" style:height="{shownRange.first * ROW_HEIGHT}px"></div>
    {#each shownRows as row, n (row.key)}
      {const i = $derived(shownRange.first + n)}
      <div
        id="{id}-{row.key}"
        class={[
          'monaco-list-row',
          {
            selected: selection.has(row.key),
            focused: focused === row.key,
            missing: row.missing,
            dim: row.dim,
            'drop-target': drag?.to === row.key,
          },
        ]}
        role="treeitem"
        tabindex="-1"
        aria-selected={selection.has(row.key)}
        aria-expanded={row.foldable ? !folded[row.key] : undefined}
        aria-level={row.depth + 1}
        aria-setsize={rows.length}
        aria-posinset={i + 1}
        data-key={row.key}
        onpointerdown={(e) => press(e, row)}
        onclick={(e) => rowClick(e, row)}
        ondblclick={() => onopen(row)}
        {@attach hover({ text: row.title ?? row.label })}
      >
        <span class={['indent', { guide: row.depth > 0 }]} style:width="{row.depth * INDENT}px"></span>
        {#if row.check && row.icon}
          <!-- (the icon in the arrow's place: the checkboxes of a folder's files and folders line up) -->
          <span class="icon codicon codicon-{row.icon}" style:padding-left="{INDENT + row.depth * INDENT}px"></span>
        {:else}
          <span
            style:padding-left="{INDENT + row.depth * INDENT}px"
            class={['twistie', { collapsible: row.foldable, collapsed: row.foldable && folded[row.key] }]}
          >
            {#if row.foldable}<span class="codicon codicon-chevron-down"></span>{/if}
          </span>
          {#if row.icon}<span class="icon codicon codicon-{row.icon}"></span>{/if}
        {/if}
        {#if row.check}
          <button
            class={['monaco-checkbox', { checked: row.check === 'on', absent: row.check === 'none' }]}
            role="checkbox"
            tabindex="-1"
            aria-label={row.label}
            aria-checked={row.check === 'mixed' ? 'mixed' : row.check === 'on'}
            disabled={row.check === 'none'}
            onclick={(e) => {
              e.stopPropagation();
              oncheck?.(row);
            }}
            ondblclick={(e) => e.stopPropagation()}
          >
            {#if row.check === 'on'}<span class="codicon codicon-check"></span>{/if}
            {#if row.check === 'mixed'}<span class="codicon codicon-dash"></span>{/if}
          </button>
        {/if}
        {#if edit?.key === row.key}{@render edit.box()}{:else}<span class="name">{row.label}</span>{/if}
        {#if row.tag}<span class="tag">{row.tag}</span>{/if}
        {#if row.description}<span class="label-description name">{row.description}</span>{/if}
        {#if row.badge !== undefined}<span class="count-badge">{row.badge}</span>{/if}
        {#if row.missing}<span class="decoration">!</span>{/if}
        {#if row.aside}<span class="label-description aside">{row.aside}</span>{/if}
        {#if row.action}
          <button
            class={[
              `action ${row.action.text ? 'monaco-button secondary' : 'icon-button'}`,
              { always: row.action.always, last: !row.aside },
            ]}
            tabindex="-1"
            aria-label={row.action.label}
            {@attach hover({ text: row.action.text ? '' : row.action.label })}
            onclick={(e) => {
              e.stopPropagation();
              onaction?.(row);
            }}
            ondblclick={(e) => e.stopPropagation()}
          >
            {#if row.action.text}{row.action.label}{:else}<span class="codicon codicon-{row.action.icon}"></span>{/if}
          </button>
        {/if}
      </div>
    {/each}
    <div class="spacer-rows" style:height="{(rows.length - shownRange.last) * ROW_HEIGHT}px"></div>
  </div>
</div>

{#if drag}
  <div
    class="monaco-drag-image"
    style:left="{drag.x + DRAG_IMAGE_OFFSET.x}px"
    style:top="{drag.y + DRAG_IMAGE_OFFSET.y}px"
  >
    {drag.row.label}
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
  /* (the mod list's: 15 px) */
  .monaco-checkbox {
    --checkbox-size: 15px;
    --checkbox-tick: 13px;
    margin-right: 6px;
  }
  .monaco-checkbox.absent {
    visibility: hidden;
  }
  .tag {
    flex-shrink: 0;
    margin-left: 8px;
    padding: 0 6px;
    border-radius: 8px;
    font-size: 11px;
    line-height: 16px;
    color: var(--badge-fg);
    background: var(--badge-bg);
  }
  .action.monaco-button {
    width: auto;
    padding: 0 7px;
    font-size: 11px;
    line-height: 16px;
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
