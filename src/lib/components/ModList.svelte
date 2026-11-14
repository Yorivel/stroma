<script lang="ts">
  /*
   * The mod list of a game's active profile, as a VS Code tree (base/browser/ui/list/listWidget.ts, listView.ts,
   * tree/abstractTree.ts, workbench/browser/actions/listCommands.ts, list.css, tree.css, dnd.css): separators are
   * collapsible rows with their mods under them. Changes go to the core through `ontoggle` / `onmove`; the list shows
   * what the core answers, so it always matches what is saved.
   *
   * Focus and selection are VS Code's: the list itself holds the keyboard focus; one row is focused (outlined while the
   * list has focus) and any number are selected (blue while the list has focus, grey otherwise). Click selects; Ctrl+
   * click adds or removes a row; Shift+click selects from the anchor. Keys: Up / Down, PageUp / PageDown, Home / End
   * (Shift extends), Left / Right fold / unfold or go to the separator, Enter selects, Space ticks a mod or folds a
   * separator, Ctrl+A selects all, Escape clears; typing jumps to the next row starting with the letters typed.
   *
   * Dragging (press and move more than 4 px): a 1 px line shows where it lands, by which quarter of the row the
   * pointer is over (listView.ts getTargetSector); over a separator's middle the separator lights up and the mod goes
   * to the top of its group. Escape cancels.
   */
  import { scrollbar } from '$lib/scrollbar';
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

  /** A row's key: separators and mods may share a name. */
  const keyOf = (e: Entry) => (e.isSeparator ? 's:' : 'm:') + e.name;

  let collapsed = $state<Record<string, boolean>>({});
  let focused = $state<string | null>(null);
  let selection = $state<Set<string>>(new Set());
  let anchor: string | null = null;
  /** The list is scrolled down: VS Code's shadow shows under the breadcrumbs. */
  let scrolled = $state(false);
  let tree = $state<HTMLDivElement>();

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

  // A new search jumps to its first match, as VS Code does while typing.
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
    const group = groupOf(name);
    if (group && collapsed[group]) collapsed[group] = false;
    await tick();
    setFocus('m:' + name, true);
  }

  /** Opens the find box and puts the focus in it (Ctrl+F, Edit > Find). */
  export async function openFind() {
    findOpen = true;
    await tick();
    finder?.focus();
  }

  function closeFind() {
    findOpen = false;
    tree?.focus(); // (back to the list, as VS Code returns the focus to the editor)
  }

  function windowKeydown(e: KeyboardEvent) {
    if (drag && e.key === 'Escape') {
      endDrag(false);
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'f') {
      const target = e.target as HTMLElement;
      if (target.closest('input, textarea, .quick-input') && !target.closest('.find-widget')) return;
      e.preventDefault();
      openFind();
    }
  }

  // --- Rows
  const filtering = $derived(onlyMatches && search.kind === 'ok');

  interface Row {
    entry: Entry;
    key: string;
    /** Its position in `entries`. */
    index: number;
    /** 0 for separators and mods above the first one, 1 for mods in a group. */
    depth: number;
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
        group = { entry, key: keyOf(entry), index, depth: 0, groupSize: 0, hidden: false };
        out.push(group);
        return;
      }
      const shown = !filtering || hits.has(entry.name);
      if (group && shown) group.groupSize++;
      out.push({
        entry,
        key: keyOf(entry),
        index,
        depth: group ? 1 : 0,
        groupSize: 0,
        hidden: !shown || (group !== null && collapsed[group.entry.name]),
      });
    });
    return out.filter((r) => !r.hidden && !(r.entry.isSeparator && filtering && r.groupSize === 0));
  });

  /** Focuses a row, scrolling it into view: `select` makes it the only selected row (and the anchor), `extend` selects
   *  from the anchor to it. */
  async function setFocus(key: string, select: boolean, extend = false) {
    focused = key;
    if (extend && anchor) {
      const a = rows.findIndex((r) => r.key === anchor);
      const b = rows.findIndex((r) => r.key === key);
      const [lo, hi] = a < b ? [a, b] : [b, a];
      selection = new Set(rows.slice(lo, hi + 1).map((r) => r.key));
    } else if (select) {
      selection = new Set([key]);
      anchor = key;
    }
    await tick();
    tree?.querySelector(`[data-key="${CSS.escape(key)}"]`)?.scrollIntoView({ block: 'nearest' });
  }

  function toggleEntry(entry: Entry) {
    ontoggle(entry.name, !entry.enabled);
  }

  function fold(entry: Entry, open?: boolean) {
    collapsed[entry.name] = open === undefined ? !collapsed[entry.name] : !open;
  }

  /** Mouse selection (listWidget.ts MouseController): click, Ctrl+click, Shift+click. */
  function rowClick(e: MouseEvent, row: Row) {
    if (justDragged) return;
    tree?.focus();
    if (e.shiftKey && anchor) {
      setFocus(row.key, false, true);
    } else if (e.ctrlKey) {
      const next = new Set(selection);
      if (next.has(row.key)) next.delete(row.key);
      else next.add(row.key);
      selection = next;
      focused = row.key;
      anchor = row.key;
    } else {
      setFocus(row.key, true);
      // (a separator folds with a single click, as folders do with workbench.tree.expandMode "singleClick")
      if (row.entry.isSeparator) fold(row.entry);
    }
  }

  // Type to jump (TypeNavigationController): letters typed within a second make a prefix.
  let typed = '';
  let typedAt = 0;

  /** Keys while the list has focus (listCommands.ts). */
  function treeKeydown(e: KeyboardEvent) {
    if (e.target !== tree) return;
    const at = rows.findIndex((r) => r.key === focused);
    const row = rows[at];
    const page = Math.max(1, Math.floor((tree?.parentElement?.clientHeight ?? 220) / 22) - 1);
    const move = (to: number) => {
      const r = rows[Math.max(0, Math.min(rows.length - 1, to))];
      if (r) setFocus(r.key, !e.shiftKey, e.shiftKey);
    };
    if (e.key === 'ArrowDown') move(at < 0 ? 0 : at + 1);
    else if (e.key === 'ArrowUp') move(at < 0 ? 0 : at - 1);
    else if (e.key === 'PageDown') move(at + page);
    else if (e.key === 'PageUp') move(at - page);
    else if (e.key === 'Home') move(0);
    else if (e.key === 'End') move(rows.length - 1);
    else if (e.key === 'ArrowLeft' && row) {
      if (row.entry.isSeparator && !collapsed[row.entry.name]) fold(row.entry, false);
      else if (row.depth > 0) {
        for (let i = at - 1; i >= 0; i--) if (rows[i].entry.isSeparator) return void setFocus(rows[i].key, true);
      }
    } else if (e.key === 'ArrowRight' && row) {
      if (row.entry.isSeparator && collapsed[row.entry.name]) fold(row.entry, true);
      else if (row.entry.isSeparator && rows[at + 1]?.depth === 1) setFocus(rows[at + 1].key, true);
    } else if (e.key === 'Enter' && row) setFocus(row.key, true);
    else if (e.key === ' ' && row) {
      if (row.entry.isSeparator) fold(row.entry);
      else toggleEntry(row.entry);
    } else if (e.key === 'a' && e.ctrlKey) {
      selection = new Set(rows.map((r) => r.key));
    } else if (e.key === 'Escape') {
      selection = new Set();
    } else if (e.key.length === 1 && !e.ctrlKey && !e.altKey && e.key !== ' ') {
      const now = performance.now();
      typed = now - typedAt < 1000 ? typed + e.key.toLowerCase() : e.key.toLowerCase();
      typedAt = now;
      const n = rows.length;
      for (let k = 0; k < n; k++) {
        const r = rows[(Math.max(at, 0) + (typed.length === 1 ? 1 : 0) + k) % n];
        if (r.entry.name.toLowerCase().startsWith(typed)) return void setFocus(r.key, true);
      }
      return;
    } else return;
    e.preventDefault();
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
    /** The separator it would go into (dropped on its middle), or null. */
    into: string | null;
  }
  let drag = $state<Drag | null>(null);
  /** A drag just ended: the click that follows it mustn't select or fold. */
  let justDragged = false;

  function pointerDown(e: PointerEvent, row: Row) {
    if (e.button !== 0 || (e.target as HTMLElement).closest('.checkbox')) return;
    drag = {
      from: row.index,
      label: row.entry.name,
      startX: e.clientX,
      startY: e.clientY,
      x: e.clientX,
      y: e.clientY,
      moving: false,
      to: -1,
      into: null,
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
    drag.into = null;
    if (!over) {
      drag.to = -1;
      return;
    }
    const r = over.getBoundingClientRect();
    const i = Number(over.dataset.index);
    const sector = Math.min(3, Math.max(0, Math.floor(((e.clientY - r.top) / r.height) * 4))); // (quarters)
    if (over.dataset.separator === 'true' && (sector === 1 || sector === 2)) {
      drag.into = over.dataset.name ?? null;
      drag.to = i + 1;
    } else {
      drag.to = sector < 2 ? i : i + 1;
    }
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

  /** The landing line: an "after" on one row is drawn as a "before" on the next (listView.ts:1478-1485). */
  function dropEdge(row: Row, i: number): 'before' | 'after' | null {
    if (!drag?.moving || drag.to < 0 || drag.into) return null;
    if (drag.to === row.index) return 'before';
    if (drag.to === row.index + 1 && rows[i + 1]?.index !== drag.to) return 'after';
    return null;
  }
</script>

<svelte:window onkeydown={windowKeydown} />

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

  {#if entries.length === 0}
    <div class="empty">
      <p>No mods in this profile yet.</p>
      <p class="muted">
        Installing mods comes next (milestone M2). Mod folders put into this game's Mods folder show up here.
      </p>
    </div>
  {:else}
    <div class="scroll" class:scrolled onscroll={(e) => (scrolled = e.currentTarget.scrollTop > 0)} use:scrollbar>
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div
        class="monaco-list"
        class:dragging={drag?.moving}
        role="tree"
        aria-label="Mod list"
        aria-multiselectable="true"
        aria-activedescendant={focused ? `row-${focused}` : undefined}
        tabindex="0"
        bind:this={tree}
        onkeydown={treeKeydown}
        onclick={(e) => e.target === tree && !justDragged && ((selection = new Set()), (focused = null))}
      >
        {#each rows as row, i (row.key)}
          {@const entry = row.entry}
          {@const edge = dropEdge(row, i)}
          {@const found = entry.isSeparator ? undefined : hits.get(entry.name)}
          <div
            id="row-{row.key}"
            class="monaco-list-row"
            class:selected={selection.has(row.key)}
            class:focused={focused === row.key}
            class:off={!entry.isSeparator && !entry.enabled}
            class:drop-target={drag?.into === entry.name && entry.isSeparator}
            class:drop-target-before={edge === 'before'}
            class:drop-target-after={edge === 'after'}
            role="treeitem"
            tabindex="-1"
            aria-selected={selection.has(row.key)}
            aria-expanded={entry.isSeparator ? !collapsed[entry.name] : undefined}
            aria-level={row.depth + 1}
            data-key={row.key}
            data-index={row.index}
            data-name={entry.name}
            data-separator={entry.isSeparator}
            onpointerdown={(e) => pointerDown(e, row)}
            onclick={(e) => rowClick(e, row)}
          >
            <span class="indent" class:guide={row.depth > 0} style:width="{row.depth * 8}px"></span>
            <span
              class="twistie"
              class:collapsible={entry.isSeparator}
              class:collapsed={entry.isSeparator && collapsed[entry.name]}
            >
              {#if entry.isSeparator}<span class="codicon codicon-chevron-down"></span>{/if}
            </span>
            {#if !entry.isSeparator}
              <button
                class="checkbox"
                tabindex="-1"
                role="checkbox"
                aria-checked={entry.enabled}
                aria-label="{entry.enabled ? 'Disable' : 'Enable'} {entry.name}"
                onclick={(e) => {
                  e.stopPropagation();
                  toggleEntry(entry);
                }}
              >
                {#if entry.enabled}<span class="codicon codicon-check"></span>{/if}
              </button>
            {/if}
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
            {#if entry.isSeparator}<span class="description">{row.groupSize}</span>{/if}
            {#if entry.version}<span class="description">{entry.version}</span>{/if}
            <span class="spacer"></span>
            {#if entry.missing}
              <span class="note warn"><span class="codicon codicon-warning"></span>folder missing</span>
            {/if}
            {#if !entry.isSeparator}<span class="prio">{entry.priority}</span>{/if}
          </div>
        {/each}
      </div>
    </div>
  {/if}
</div>

{#if drag?.moving}
  <!-- The drag image: VS Code's label pill (base/browser/ui/dnd/dnd.css). -->
  <div class="monaco-drag-image" style:left="{drag.x + 12}px" style:top="{drag.y + 8}px">{drag.label}</div>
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
  .scroll {
    flex: 1;
    overflow: auto;
  }
  .scroll.scrolled {
    box-shadow: var(--scrollbar-shadow) 0 6px 6px -6px inset;
  }
  .monaco-list {
    display: flex;
    flex-direction: column;
    min-height: 100%;
    padding-bottom: 12px;
  }
  .monaco-list:focus,
  .monaco-list:focus-visible {
    outline: none;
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
    color: var(--fg-description);
  }
  /* A row (list.css:34-39, roundedCorners.css:48-50, padding.css:42-47): 22 px, 4 px corners, 4 px in. */
  .monaco-list-row {
    position: relative;
    height: 22px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    margin: 0 4px;
    padding-right: 10px;
    border-radius: var(--radius-s);
    cursor: pointer;
    white-space: nowrap;
  }
  /* Colours (listWidget.ts:919-1050). */
  .monaco-list:not(.dragging) .monaco-list-row:hover:not(.selected):not(.focused) {
    background: var(--list-hover);
  }
  .monaco-list-row.selected {
    background: var(--list-selected-inactive);
  }
  .monaco-list:focus .monaco-list-row.selected {
    background: var(--list-selected);
    color: var(--list-selected-fg);
  }
  .monaco-list:focus .monaco-list-row.focused {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  /* Dropping (listWidget.ts:1030-1050): onto a separator, or between rows. */
  .monaco-list-row.drop-target {
    background: var(--list-drop) !important;
  }
  .monaco-list-row.drop-target-before::before,
  .monaco-list-row.drop-target-after::after {
    content: '';
    position: absolute;
    left: 0;
    width: 100%;
    height: 1px;
    background: var(--list-drop-between);
  }
  .monaco-list-row.drop-target-before::before {
    top: 0;
  }
  .monaco-list-row.drop-target-after::after {
    bottom: 0;
  }
  .monaco-drag-image {
    position: fixed;
    z-index: 1000;
    max-width: 120px;
    padding: 1px 7px;
    border-radius: 10px;
    font-size: 12px;
    background: var(--list-selected);
    color: var(--list-selected-fg);
    outline: 1px solid var(--focus);
    outline-offset: -1px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
  }
  /* The twistie (tree.css:127-150): 16 px, the chevron turned to the right when folded. */
  .indent {
    position: relative;
    flex-shrink: 0;
    align-self: stretch;
  }
  /* Indent guides, shown while the pointer is over the list (tree.css:110-120, workbench.tree.renderIndentGuides
     "onHover"): a line under the separator's chevron for the mods in its group. */
  .indent.guide::before {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: 11px;
    border-left: 1px solid transparent;
    transition: border-color 0.1s linear;
  }
  .monaco-list:hover .indent.guide::before {
    border-color: var(--tree-indent-guide);
  }
  .twistie {
    width: 16px;
    flex-shrink: 0;
    padding-right: 6px;
    box-sizing: content-box;
    transform: translateX(3px);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-icon);
  }
  .twistie .codicon {
    font-size: 16px;
  }
  .twistie.collapsed .codicon::before {
    display: inline-block;
    transform: rotate(-90deg);
  }
  .monaco-list:focus .monaco-list-row.selected .twistie {
    color: var(--list-selected-fg);
  }
  /* The checkbox (toggle.css:54-64, views.css:164-176, checkbox.ts: size 15). */
  .checkbox {
    width: 15px;
    height: 15px;
    flex-shrink: 0;
    margin: 3px 6px 3px 0;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--checkbox-border);
    border-radius: 3px;
    background: var(--checkbox-bg);
    color: var(--checkbox-fg);
  }
  .checkbox .codicon {
    font-size: 13px;
  }
  .monaco-list-row.selected .checkbox {
    background: var(--checkbox-select-bg);
    border-color: var(--checkbox-select-border);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .monaco-list-row.off .name {
    color: var(--fg-deemphasized);
  }
  .monaco-list:focus .monaco-list-row.selected .name {
    color: inherit;
  }
  .description {
    margin-left: 0.5em;
    font-size: 0.9em;
    opacity: 0.7;
  }
  mark {
    background: var(--match-bg);
    color: inherit;
    border-radius: 2px;
  }
  mark.current {
    background: var(--match-current-bg);
  }
  .spacer {
    flex: 1;
  }
  .note {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-right: 12px;
  }
  .note .codicon {
    font-size: 14px;
  }
  .note.warn {
    color: var(--warning);
  }
  .prio {
    width: 28px;
    text-align: right;
    color: var(--fg-deemphasized);
    font-variant-numeric: tabular-nums;
  }
</style>
