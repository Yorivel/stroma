<script lang="ts" generics="Row extends TreeRow">
  /**
   * A read-only tree of a side bar view (ConflictsTree, GameFolderTree), working as VS Code's trees do: every list's keys
   * and clicks (lib/list.svelte.ts), Left and Right to fold; virtual, as the mod list (tree.ts). A row: its icon, its label, dimmer text after it, then at its end a count, more dim text, or
   * the `!` of a folder that isn't there (VS Code's explorerDecorationsProvider.ts), and a button. The right-click menu
   * and Enter act on the row. With `multiple`, several rows can be selected as in the Explorer, and the menu acts on
   * them. Rows can have a checkbox (`oncheck`, Space too), be dragged to another place or into others (`drop`), and have
   * their name typed in place (`edit`).
   */
  import { keepsFocus, takesFocus } from '#lib/focus.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { tick, untrack, type Snippet } from 'svelte';
  import { ListState } from '#lib/list.svelte.ts';
  import { keepsScroll } from '#lib/place.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { drag, takesDrops, type DropPlace } from '#lib/drag.svelte.ts';
  import { viewDrag } from '#lib/viewdrag.svelte.ts';
  import {
    INDENT,
    centredTop,
    revealTop,
    ROW_HEIGHT,
    shownRange as shownRangeOf,
    type TreeLanding,
    type TreeRow,
  } from '#lib/tree.ts';
  import type { MenuEntry } from '#lib/types.ts';

  let {
    rows,
    folded,
    onfold,
    label,
    menu,
    onopen,
    onpick,
    onactive,
    onkey,
    multiple = false,
    onaction,
    oncheck,
    drop,
    dropFiles,
    opens,
    edit = null,
    first = false,
    place,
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
    /** The user went to a row, by a click or the keys. */
    onactive?: (row: Row) => void;
    /** A key the tree has no use for, on the focused row: whether it was used. */
    onkey?: (e: KeyboardEvent, row: Row, selected: Row[]) => boolean;
    /** Several rows can be selected. */
    multiple?: boolean;
    /** A row's button was pressed (`all`: the rows selected with it, itself too). */
    onaction?: (row: Row, all: Row[]) => void;
    /** A row's checkbox was pressed, or Space on it: then with those selected with it. */
    oncheck?: (row: Row, all: Row[]) => void;
    /** Rows can be dragged (those that are to move): where `row` lands with the pointer over `over` (null: under the last
     *  row), in its lower half or not; null: nowhere. And putting it there. `all`: the rows selected with it, itself too. */
    drop?: {
      moves?: (row: Row) => boolean;
      land: (row: Row, over: Row | null, lower: boolean, all: Row[]) => TreeLanding | null;
      put: (row: Row, landing: TreeLanding, all: Row[]) => void;
      /** Why it can't land there, for the label at the pointer. */
      refuses?: (row: Row, over: Row | null, lower: boolean, all: Row[]) => string | undefined;
    };
    /** Files from Windows can be dropped: the key of the row they go into with the pointer over `over` (null: beside the
     *  rows; '': the whole tree), what the label says of it, and putting them there. */
    dropFiles?: {
      into: (over: Row | null) => { key: string; says: string };
      put: (paths: string[], key: string) => void;
    };
    /** Rows can be dragged into a group of tabs: what opens there, null for rows that don't (not together with `drop`). */
    opens?: (rows: Row[]) => (() => void) | null;
    /** The row (by its key) whose name is typed, and the box for it. */
    edit?: { key: string; box: Snippet } | null;
    /** It takes the focus when the window or view it is in opens (lib/focus.ts). */
    first?: boolean;
    /** The name its place is kept under while it doesn't show (lib/place.ts). */
    place?: string;
  } = $props();

  const id = $props.id();
  let tree = $state<HTMLDivElement>();
  let scroller = $state<HTMLDivElement>();
  let viewHeight = $state(0);
  let scrollTop = $state(0);
  let scrolled = $state(false);

  const shownRange = $derived(shownRangeOf(scrollTop, viewHeight, rows.length));
  const shownRows = $derived(rows.slice(shownRange.first, shownRange.last));

  const list = new ListState({
    keys: () => rows.map((r) => r.key),
    labels: () => rows.map((r) => r.label),
    multiple: () => multiple,
    page: () => Math.max(1, Math.floor(viewHeight / ROW_HEIGHT) - 1),
    onopen: (key) => onopen(rowOf(key)!),
    onmoved: (key) => onactive?.(rowOf(key)!),
    place: () => place,
    reveal(index) {
      if (!scroller) return;
      const to = revealTop(index, scroller.scrollTop, scroller.clientHeight);
      if (to !== scroller.scrollTop) scroller.scrollTop = to;
      scrollTop = scroller.scrollTop;
    },
  });
  const rowOf = (key: string | null | undefined) => rows.find((r) => r.key === key);

  function fold(row: Row, open?: boolean) {
    if (!row.foldable) return;
    onfold({ ...folded, [row.key]: open === undefined ? !folded[row.key] : !open });
  }

  /** Focuses the tree, at row `key` (it must show), which is selected; or as it was, else at the first row. */
  export function focus(key?: string) {
    tree?.focus({ preventScroll: true });
    if (key) show(key);
    else if (list.focused === null && rows[0]) list.focus(rows[0].key);
  }

  /** Selects row `key` and scrolls it into view, the focus staying where it is. */
  export function show(key: string) {
    const index = rows.findIndex((r) => r.key === key);
    if (scroller && index >= 0) {
      scroller.scrollTop = centredTop(index, scroller.scrollTop, scroller.clientHeight);
      scrollTop = scroller.scrollTop;
    }
    list.focus(key, 'alone');
  }

  // --- Dragging a row to another place, or into another row (lib/drag.svelte.ts)
  const self = {}; // (its rows go nowhere else)
  let landing = $state<TreeLanding | null>(null);
  const draggedRow = () => {
    const { dragged } = drag;
    return dragged?.kind === 'row' && dragged.of === self ? rowOf(dragged.key) : undefined;
  };
  /** The rows that go with `row`: those selected with it. */
  const along = (row: Row) => list.picked(row.key).flatMap((key) => rowOf(key) ?? []);
  const labelOf = (row: Row, all: Row[]) => (all.length > 1 ? `${all.length} selected` : row.label);
  function press(e: PointerEvent, row: Row) {
    const all = opens && along(row);
    const open = all && opens?.(all);
    if (open) viewDrag.press(e, { kind: 'new', id: '', open }, labelOf(row, all), 'editor');
    if (!drop || !(drop.moves?.(row) ?? true) || (e.target instanceof Element && e.target.closest('button, input')))
      return;
    drag.press(e, () => {
      const all = along(row);
      return { dragged: { kind: 'row', of: self, key: row.key }, label: labelOf(row, all) };
    });
  }
  const drops: DropPlace = {
    scrolls: 'y',
    leave: () => (landing = null),
    over(dragged, { y, element }) {
      const row = draggedRow();
      const files = dropFiles && dragged.kind === 'mods' && dragged.files ? dropFiles : null;
      const at = element.closest<HTMLElement>('[data-key]');
      const over = rowOf(at?.dataset.key) ?? null;
      const box = at?.getBoundingClientRect();
      const into = files?.into(over);
      const lower = !!box && y > box.top + box.height / 2;
      landing = into ? { key: into.key, edge: 'into' } : ((row && drop?.land(row, over, lower, along(row))) ?? null);
      const opens = (row || files) && over?.foldable && folded[over.key];
      return {
        accept: !!landing,
        says: into?.says ?? (row && !landing ? drop?.refuses?.(row, over, lower, along(row)) : undefined),
        open: opens ? { key: over.key, run: () => fold(over, true) } : undefined,
      };
    },
    drop(dragged) {
      const row = dragged.kind === 'row' ? rowOf(dragged.key) : undefined;
      if (dragged.kind === 'mods' && dragged.files && landing) dropFiles?.put(dragged.files, landing.key);
      if (row && landing) drop?.put(row, landing, along(row));
    },
  };
  // (rows that opened or changed under a drag: it is aimed again; without its own row it ends)
  $effect(() => {
    void rows;
    untrack(() => {
      const { dragged } = drag;
      if (dragged?.kind === 'mods' && dragged.files) return void tick().then(() => drag.again());
      if (dragged?.kind !== 'row' || dragged.of !== self) return;
      if (draggedRow()) void tick().then(() => drag.again());
      else drag.end(false);
    });
  });
  $effect(() => () => {
    const { dragged } = drag;
    if (dragged?.kind === 'row' && dragged.of === self) drag.end(false);
  });

  function rowClick(e: MouseEvent, row: Row) {
    if (!list.click(e, row.key)) return;
    // (a group folds with a single click, as folders do with workbench.tree.expandMode "singleClick")
    if (row.foldable) fold(row);
    else onpick?.(row);
  }

  /** The rows an action on `row` is for: the selection when it is in it, else it alone. */
  const picked = (row: Row) => list.picked(row.key).map((key) => rowOf(key)!);

  /** Keys while the tree has focus: its part's, the tree's own, then every list's (lib/list.svelte.ts). */
  function treeKeydown(e: KeyboardEvent) {
    if (e.target !== tree) return;
    const at = rows.findIndex((r) => r.key === list.focused);
    const row = rows[at];
    if (row && onkey?.(e, row, picked(row))) return e.preventDefault();
    if (row && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey && treeKey(e.key, row, at)) e.preventDefault();
    else list.keydown(e);
  }

  /** Left and Right fold and go between a group and its rows; Space ticks or folds. */
  function treeKey(key: string, row: Row, at: number): boolean {
    const open = row.foldable && !folded[row.key];
    if (key === 'ArrowLeft' && open) fold(row, false);
    else if (key === 'ArrowLeft') {
      const parent = rows.slice(0, at).findLast((r) => r.depth < row.depth);
      if (parent) list.focus(parent.key);
    } else if (key === 'ArrowRight' && row.foldable && !open) fold(row, true);
    else if (key === 'ArrowRight') {
      if (open && rows[at + 1]?.depth === row.depth + 1) list.focus(rows[at + 1].key);
    } else if (key === ' ') {
      if (oncheck) oncheck(row, picked(row));
      else fold(row);
    } else return false;
    return true;
  }

  function rowMenu(target: Element, keyboard: boolean): MenuEntry[] | null {
    const row = rowOf(
      keyboard && target === tree ? list.focused : target.closest<HTMLElement>('[data-key]')?.dataset.key,
    );
    if (!row) return null;
    list.aim(row.key);
    return menu(row, picked(row));
  }
</script>

<div
  class={['scroll', { scrolled }]}
  bind:this={scroller}
  bind:clientHeight={viewHeight}
  onscroll={(e) => {
    scrollTop = e.currentTarget.scrollTop;
    scrolled = scrollTop > 0;
  }}
  {@attach scrollbar()}
  {@attach place !== undefined && keepsScroll(place)}
  {@attach (drop || dropFiles) && takesDrops(drops)}
>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class={[
      'monaco-list tree-list twisties',
      { dragging: drag.dragged, 'drop-target': landing?.key === '', 'element-focused': list.focused !== null },
    ]}
    role="tree"
    aria-label={label}
    aria-multiselectable={multiple || undefined}
    aria-activedescendant={shownRows.some((r) => r.key === list.focused) ? `${id}-${list.focused}` : undefined}
    tabindex="0"
    bind:this={tree}
    onkeydown={treeKeydown}
    {@attach keepsFocus()}
    {@attach first && takesFocus()}
    {@attach contextmenu(rowMenu)}
    onclick={(e) => {
      if (e.target === tree) list.clear();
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
            selected: list.selection.has(row.key),
            focused: list.focused === row.key,
            missing: row.missing,
            dim: row.dim,
            'drop-target': landing?.key === row.key && landing.edge === 'into',
            'drop-target-before': landing?.key === row.key && landing.edge === 'before',
            'drop-target-after': landing?.key === row.key && landing.edge === 'after',
          },
        ]}
        role="treeitem"
        tabindex="-1"
        aria-label={[row.label, row.tag, row.description, row.badge, row.mark?.title, row.aside]
          .filter((s) => s !== undefined && s !== '')
          .join(', ')}
        aria-checked={row.check === undefined || row.check === 'none'
          ? undefined
          : row.check === 'mixed'
            ? 'mixed'
            : row.check === 'on'}
        aria-selected={list.selection.has(row.key)}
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
          {#if row.icon}<span class={['icon codicon', `codicon-${row.icon}`, row.as]}></span>{/if}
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
              oncheck?.(row, [row]);
            }}
            ondblclick={(e) => e.stopPropagation()}
          >
            {#if row.check === 'on'}<span class="codicon codicon-check"></span>{/if}
            {#if row.check === 'mixed'}<span class="codicon codicon-dash"></span>{/if}
          </button>
        {/if}
        {#if edit?.key === row.key}{@render edit.box()}{:else}<span
            class={['name', row.mark?.kind, { yields: row.asideYields }]}
          >
            {row.label}
          </span>{/if}
        {#if row.tag}<span class="tag">{row.tag}</span>{/if}
        {#if row.description}<span class="label-description name">{row.description}</span>{/if}
        {#if row.badge !== undefined}<span class="count-badge">{row.badge}</span>{/if}
        {#if row.missing}<span class="decoration">!</span>{/if}
        {#if row.aside}<span class={['label-description aside', { yields: row.asideYields }]}>{row.aside}</span>{/if}
        {#if row.mark}<span class={['mark', row.mark.kind]} role="img" aria-label={row.mark.title}>
            {row.mark.letter}
          </span>{/if}
        {#if row.action}
          <button
            class={[
              `action ${row.action.text ? 'monaco-button secondary' : 'icon-button'}`,
              { always: row.action.always, last: !row.aside && !row.mark },
            ]}
            tabindex="-1"
            aria-label={row.action.label}
            {@attach hover({ text: row.action.text ? '' : row.action.label })}
            onclick={(e) => {
              e.stopPropagation();
              onaction?.(row, along(row));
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
  .name.label-description,
  .name.yields {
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
  .aside.yields {
    flex-shrink: 1000;
  }
  /* (a count goes to the end with what is after it) */
  .count-badge + .aside {
    margin-left: 0;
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
  .icon.wins {
    color: var(--git-added);
  }
  .icon.loses {
    color: var(--error);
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
  /* What the user changed in a mod's file: the Git extension's letter at the row's end. */
  .mark {
    flex-shrink: 0;
    width: 12px;
    padding-left: 8px;
    text-align: center;
    font-size: 0.9em;
  }
  .aside ~ .mark {
    margin-left: 0;
  }
  .mark:not(.aside ~ .mark) {
    margin-left: auto;
  }
  .edited {
    color: var(--git-modified);
  }
  .new {
    color: var(--git-added);
  }
  .warning {
    color: var(--warning);
  }
  .error {
    color: var(--list-invalid-fg);
  }
  /* (on the selection the row's own colour, as VS Code's) */
  .monaco-list:focus .selected :is(.edited, .new, .warning, .error) {
    color: inherit;
  }
  .decoration {
    margin-left: auto;
    padding: 0 2px 0 8px;
    font-size: 0.9em;
    font-weight: 600;
  }
</style>
