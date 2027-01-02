<script lang="ts">
  /*
   * The tab that compares two profiles (#166, lib/comparelines.ts), as VS Code's diff editor: two sides that scroll as one, red
   * for what only the left has and green for what only the right has, hatched where a side has nothing, and a strip at the right
   * edge that shows where the changes are. Where there is little room it is one list. Its own: a mod that moved is blue, with
   * where from and where to, and what is the same is folded from the start (VS Code shows it all), since of hundreds of mods
   * only a few differ.
   */
  import { tick, untrack } from 'svelte';
  import { finds } from '#lib/finds.ts';
  import {
    changesOf,
    differences,
    folded,
    inWords,
    linesOf,
    nextChange,
    summary,
    type ComparedLists,
    type Half,
    type Line,
  } from '#lib/comparelines.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { keepsFocus, takesFocus } from '#lib/focus.ts';
  import { plural } from '#lib/format.ts';
  import { hover } from '#lib/hover.ts';
  import { ListState } from '#lib/list.svelte.ts';
  import { pressOf } from '#lib/keybindings.ts';
  import { keepsScroll } from '#lib/place.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { needsMod, takingSays } from '#lib/takeover.ts';
  import { centredTop, revealTop, shownRange, TABLE_ROW_HEIGHT } from '#lib/tree.ts';
  import type { MenuEntry } from '#lib/types.ts';

  interface SideShown {
    name: string;
    /** Its list is locked. */
    locked: boolean;
  }
  let {
    lists,
    left,
    right,
    oneList,
    unchanged,
    open = $bindable(),
    menu,
    onopen,
    onside,
    ontake,
    onundo,
    place,
  }: {
    lists: ComparedLists;
    left: SideShown;
    right: SideShown;
    /** Both in one list, however much room there is. */
    oneList: boolean;
    /** What is the same shows too. */
    unchanged: boolean;
    /** The folds the user opened. */
    open: string[];
    /** The right-click menu of a line, with the lines selected (it among them). */
    menu: (line: Line, picked: Line[]) => MenuEntry[];
    /** Enter or a double click on a mod, plugin or rule. */
    onopen: (line: Line) => void;
    /** A profile's name was pressed. */
    onside: (side: 'left' | 'right') => void;
    /** Differences are to be taken over from the left into the right. */
    ontake: (lines: Line[]) => void;
    /** Ctrl+Z, or with `redo` Ctrl+Y: for the right list; whether there is something to undo. */
    onundo: (redo: boolean) => boolean;
    /** The name its place is kept under (lib/place.ts). */
    place: string;
  } = $props();

  /** Two sides need this much room. VS Code's diff editor asks for 900 px, for lines of code; a mod's name and version fit in
   *  less, and a window of Stroma's own size leaves the tab about 850. */
  const ROOM_FOR_TWO = 640;

  const id = $props.id();
  let list = $state<HTMLDivElement>();
  let scroller = $state<HTMLDivElement>();
  let width = $state(0);
  let viewHeight = $state(0);
  let scrollTop = $state(0);

  const single = $derived(oneList || (width > 0 && width < ROOM_FOR_TWO));
  const names = $derived<[string, string]>([left.name, right.name]);
  const all = $derived(linesOf(lists, single));
  const lines = $derived(unchanged ? all : folded(all, new Set(open)));
  const range = $derived(shownRange(scrollTop, viewHeight, lines.length, TABLE_ROW_HEIGHT));
  const shown = $derived(lines.slice(range.first, range.last));
  const count = $derived(differences(lists));
  const kinds = $derived(summary(lists));

  const rows = new ListState({
    keys: () => lines.map((l) => l.key),
    labels: () => lines.map((l) => l.label),
    multiple: () => true,
    page: () => Math.max(1, Math.floor(viewHeight / TABLE_ROW_HEIGHT) - 1),
    onopen: (key) => act(lineOf(key)!),
    place: () => place,
    reveal(index) {
      if (!scroller) return;
      scroller.scrollTop = revealTop(index, scroller.scrollTop, scroller.clientHeight, TABLE_ROW_HEIGHT);
      scrollTop = scroller.scrollTop;
    },
  });
  const lineOf = (key: string | null | undefined) => lines.find((l) => l.key === key);

  function act(line: Line) {
    if (line.folds) unfold(line.folds);
    else if (line.kind === 'pair') onopen(line);
  }
  /** Shows what a fold hides; the first line of it becomes the active one in its place. */
  function unfold(key: string) {
    const first = all[all.findIndex((l) => `fold:${l.key}` === key)];
    open = [...open, key];
    if (first) void tick().then(() => rows.focus(first.key, 'alone'));
  }

  /** The lines an action on `line` is for, as far as they differ. */
  const along = (line: Line) => rows.picked(line.key).flatMap((key) => (lineOf(key)?.differs ? [lineOf(key)!] : []));
  /** Why `picked` can't be taken over; '': it can. */
  const cannot = (picked: Line[]) => {
    const needs = picked.every((l) => needsMod(l, picked)) && picked[0]?.needs;
    return needs ? `It comes with the mod '${needs}': take that one over` : '';
  };
  /** An undo is on its way: the differences it brings back are selected then. */
  let undoing = false;
  function keydown(e: KeyboardEvent) {
    const press = pressOf(e);
    if (press === 'ctrl+z' || press === 'ctrl+y' || press === 'ctrl+shift+z') {
      e.preventDefault();
      undoing = onundo(press !== 'ctrl+z');
      return;
    }
    const line = lineOf(rows.focused);
    if (e.key !== ' ' || e.ctrlKey || e.shiftKey || e.altKey || e.metaKey || !line) return void rows.keydown(e);
    e.preventDefault();
    const picked = along(line);
    if (line.folds) unfold(line.folds);
    else if (picked.length && !cannot(picked)) ontake(picked);
  }

  /** Previous and Next Change: the change's first line is active then, and in sight with some of what is around it. */
  export function goToChange(by: 1 | -1) {
    const at = nextChange(lines, rows.focused === null ? -1 : lines.findIndex((l) => l.key === rows.focused), by);
    if (at === null || !scroller) return;
    list?.focus({ preventScroll: true });
    scroller.scrollTop = centredTop(at, scroller.scrollTop, scroller.clientHeight, TABLE_ROW_HEIGHT);
    scrollTop = scroller.scrollTop;
    rows.focus(lines[at].key, 'alone');
  }

  // What stands at the top stays there when lines come or go above it (a fold, one list or two, a change to a profile).
  let before: { keys: string[]; differ: Set<string>; top: number } | null = null;
  $effect(() => {
    const keys = lines.map((l) => l.key);
    untrack(() => {
      if (before && scroller && before.top > 0) {
        const at = Math.floor(before.top / TABLE_ROW_HEIGHT);
        const now = new Map(keys.map((key, i) => [key, i]));
        const kept = before.keys.slice(at).find((key) => now.has(key));
        if (kept !== undefined) {
          const shift = (now.get(kept)! - before.keys.indexOf(kept)) * TABLE_ROW_HEIGHT;
          if (shift) scroller.scrollTop = before.top + shift;
        }
      }
      const differ = new Set(lines.flatMap((l) => (l.differs ? [l.key] : [])));
      const back = undoing && before ? [...differ].filter((key) => !before!.differ.has(key)) : [];
      undoing = false;
      before = { keys, differ, top: scroller?.scrollTop ?? 0 };
      if (!back.length) return;
      rows.focus(back[0], 'alone');
      rows.select(back);
    });
  });

  /** Where the changes are, as shares of the whole list: the strip at the edge. */
  const strip = $derived(
    changesOf(lines).flatMap(({ first, last }) => {
      const within = lines.slice(first, last + 1);
      const mark = (is: Half['mark']) => within.some((l) => l.left?.mark === is || l.right?.mark === is);
      const of = { top: (first / lines.length) * 100, height: ((last - first + 1) / lines.length) * 100 };
      return (['removed', 'added', 'moved'] as const).filter(mark).map((is) => ({ ...of, is }));
    }),
  );
  function toStrip(e: PointerEvent & { currentTarget: HTMLElement }) {
    if (!scroller || e.button !== 0) return;
    const box = e.currentTarget.getBoundingClientRect();
    scroller.scrollTop = ((e.clientY - box.top) / box.height) * scroller.scrollHeight - scroller.clientHeight / 2;
  }

  function rowClick(e: MouseEvent, line: Line) {
    if (rows.click(e, line.key) && line.folds) unfold(line.folds);
  }
  function rowMenu(target: Element, keyboard: boolean): MenuEntry[] | null {
    const key = keyboard && target === list ? rows.focused : target.closest<HTMLElement>('[data-key]')?.dataset.key;
    const line = lineOf(key);
    if (!line) return null;
    rows.aim(line.key);
    if (line.folds) return [{ label: 'Show Them', keybinding: 'Enter', run: () => unfold(line.folds!) }];
    return menu(
      line,
      rows.picked(line.key).flatMap((k) => lineOf(k) ?? []),
    );
  }

  const SIGNS = { removed: 'remove', added: 'add', up: 'arrow-up', down: 'arrow-down' };
  const sign = (h: Half) => h.mark && SIGNS[h.mark === 'moved' ? (h.way ?? 'down') : h.mark];
</script>

{#snippet half(h: Half | undefined, line: Line)}
  {#if h}
    <div class={['half', h.mark]}>
      <span class="sign">
        {#if sign(h)}<span class="codicon codicon-{sign(h)}"></span>{/if}
      </span>
      {#if line.section === 'rules'}<span class="codicon codicon-law icon"></span>{/if}
      <span class="name">{h.name}</span>
      {#if h.says}<span class="says">{h.says}</span>{/if}
      {#if h.version}<span class={['version', { other: h.otherVersion }]}>{h.version}</span>{/if}
      <span class="place">{h.place ?? ''}</span>
    </div>
  {:else}
    <div class="half nothing"></div>
  {/if}
{/snippet}

{#snippet arrow(line: Line)}
  {#if line.differs}
    {const picked = $derived(along(line))}
    {const why = $derived(cannot(picked))}
    {const says = $derived(takingSays(picked, right.name))}
    <button
      class="icon-button small take"
      tabindex="-1"
      aria-label={says}
      aria-disabled={!!why}
      {@attach hover({ text: why || `${says} (Space)` })}
      onclick={(e) => {
        e.stopPropagation();
        rows.aim(line.key);
        if (!why) ontake(picked);
      }}
      ondblclick={(e) => e.stopPropagation()}
    >
      <span class="codicon codicon-arrow-right"></span>
    </button>
  {:else}
    <span></span>
  {/if}
{/snippet}

{#snippet side(of: SideShown, at: 'left' | 'right')}
  <button
    class="side"
    aria-label="Open '{of.name}'{of.locked ? ', locked mod list' : ''}"
    {@attach hover({ text: `Open '${of.name}'` })}
    onclick={() => onside(at)}
  >
    {#if single}<span class="codicon codicon-{at === 'left' ? 'remove' : 'add'}"></span>{/if}
    <span class="codicon codicon-{of.locked ? 'lock' : 'layers'}"></span>
    <span class="name">{of.name}</span>
  </button>
{/snippet}

<div class={['compare-page', { single }]} bind:clientWidth={width} {@attach finds(() => list?.focus())}>
  <p class="summary" role="status">
    {#if count}
      <strong>{plural(count, 'difference')}</strong>
      {#each kinds as kind (kind)}<span>{kind}</span>{/each}
    {:else}
      <strong>No differences</strong>
      <span>Both have the same mods on, in the same order, with the same options and rules.</span>
    {/if}
  </p>
  <div class="sides">{@render side(left, 'left')}{@render side(right, 'right')}</div>
  <div class="body">
    <div
      class="scroll"
      bind:this={scroller}
      bind:clientHeight={viewHeight}
      onscroll={(e) => {
        scrollTop = e.currentTarget.scrollTop;
        if (before) before.top = scrollTop;
      }}
      {@attach scrollbar()}
      {@attach keepsScroll(place)}
    >
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div
        class="list"
        role="listbox"
        aria-label="'{left.name}' compared with '{right.name}'"
        aria-multiselectable="true"
        aria-activedescendant={shown.some((l) => l.key === rows.focused) ? `${id}-${rows.focused}` : undefined}
        tabindex="0"
        bind:this={list}
        onkeydown={keydown}
        {@attach keepsFocus()}
        {@attach takesFocus()}
        {@attach contextmenu(rowMenu)}
        onclick={(e) => {
          if (e.target === list) rows.clear();
        }}
      >
        <div style:height="{range.first * TABLE_ROW_HEIGHT}px"></div>
        {#each shown as line, n (line.key)}
          <div
            id="{id}-{line.key}"
            class={[
              'row',
              line.kind,
              { selected: rows.selection.has(line.key), focused: rows.focused === line.key, differs: line.differs },
            ]}
            style:height="{TABLE_ROW_HEIGHT}px"
            role="option"
            tabindex="-1"
            aria-label={inWords(line, names)}
            aria-selected={rows.selection.has(line.key)}
            aria-setsize={lines.length}
            aria-posinset={range.first + n + 1}
            data-key={line.key}
            onclick={(e) => rowClick(e, line)}
            ondblclick={() => !line.folds && act(line)}
            {@attach hover({ text: line.differs ? inWords(line, names) : '' })}
          >
            {#if line.kind === 'fold'}
              <span class="codicon codicon-unfold"></span>{line.label}
            {:else if line.kind === 'heading'}
              <span class="name">{line.label}</span>
            {:else if single}
              {@render half(line.left ?? line.right, line)}{@render arrow(line)}
            {:else}
              {@render half(line.left, line)}{@render arrow(line)}{@render half(line.right, line)}
            {/if}
          </div>
        {/each}
        <div style:height="{(lines.length - range.last) * TABLE_ROW_HEIGHT}px"></div>
      </div>
    </div>
    {#if strip.length}
      <div class="strip" aria-hidden="true" onpointerdown={toStrip}>
        <!-- (a short list: each mark beside its line) -->
        <div class="marks" style:max-height="{lines.length * TABLE_ROW_HEIGHT}px">
          {#each strip as { top, height, is } (`${top}${is}`)}
            <div class={['mark', is]} style:top="{top}%" style:height="{height}%"></div>
          {/each}
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .compare-page {
    height: 100%;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--editor-bg);
    --moved: color-mix(in srgb, var(--charts-blue) 15%, transparent);
  }
  .summary {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    gap: 2px 16px;
    margin: 0;
    padding: 8px 16px;
    color: var(--fg-description);
  }
  .summary strong {
    font-weight: 600;
    color: var(--fg);
  }
  .sides {
    flex: none;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0 28px;
    padding: 0 20px 4px 0;
    border-bottom: 1px solid var(--border);
  }
  .single .sides {
    display: flex;
  }
  .side {
    justify-self: start;
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    max-width: 100%;
    height: 24px;
    margin-left: 10px;
    padding: 0 6px;
    border-radius: var(--radius-s);
    font-weight: 600;
  }
  .side:hover {
    background: var(--list-hover);
  }
  .side .name,
  .half .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .scroll {
    flex: 1;
    min-width: 0;
    overflow: auto;
  }
  .list {
    min-height: 100%;
    outline: none;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 28px minmax(0, 1fr);
    cursor: pointer;
    white-space: nowrap;
  }
  .single .row {
    grid-template-columns: minmax(0, 1fr) 28px;
  }
  .half {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    padding: 0 12px 0 10px;
  }
  .sign {
    flex: none;
    width: 16px;
    display: grid;
  }
  .icon {
    flex: none;
    color: var(--fg-icon);
  }
  .half .name {
    flex: 0 1 auto;
  }
  .row:is(.separator, .heading) .name {
    font-weight: 600;
  }
  .heading {
    align-items: center;
    padding-left: 34px;
  }
  .says,
  .version,
  .place {
    color: var(--fg-description);
  }
  .says {
    flex: 0 2 auto;
    min-width: 40px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .version {
    flex: none;
    margin-left: auto;
    max-width: 40%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .place {
    flex: none;
    min-width: 32px;
    margin-left: auto;
    text-align: right;
  }
  .version + .place {
    margin-left: 0;
  }
  /* (diffEditor.insertedLineBackground and removedLineBackground; what differs in a line has the colour a second time, as its
     insertedTextBackground is laid over it) */
  .removed {
    --mark: var(--diff-removed);
    --edge: var(--diff-removed-border);
  }
  .added {
    --mark: var(--diff-added);
    --edge: var(--diff-added-border);
  }
  .moved {
    --mark: var(--moved);
    --edge: transparent;
  }
  :global(:root[data-theme$='-hc']) .moved {
    --mark: transparent;
    --edge: var(--charts-blue);
  }
  .half:is(.removed, .added, .moved) {
    background: var(--mark);
    outline: 1px dashed var(--edge);
    outline-offset: -1px;
  }
  .moved .sign,
  .moved .says {
    color: var(--charts-blue);
  }
  .half:is(.removed, .added) .says,
  .version.other {
    padding: 0 3px;
    border-radius: 2px;
    color: var(--fg);
    background: var(--mark);
  }
  /* (diffEditor.diagonalFill: the text's colour at a fifth) */
  .nothing {
    --line: color-mix(in srgb, var(--fg) 20%, transparent);
    background: linear-gradient(
        -45deg,
        var(--line) 12.5%,
        transparent 12.5% 50%,
        var(--line) 50% 62.5%,
        transparent 62.5%
      )
      0 0 / 8px 8px;
  }
  .fold {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    color: var(--fg-description);
    background: color-mix(in srgb, var(--fg) 4%, transparent);
  }
  .row:hover:not(.selected) {
    background-color: var(--list-hover);
  }
  .row.selected {
    background-color: var(--list-selected-inactive);
  }
  .list:focus .row.selected {
    background-color: var(--list-selected);
    color: var(--list-selected-fg);
  }
  .list:focus .row.selected :is(.says, .version, .place, .sign) {
    color: inherit;
  }
  .list:focus .row.focused {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  :global(:root[data-theme$='-hc']) .row:hover:not(.selected, .focused) {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
  }
  :global(:root[data-theme$='-hc']) .row.selected {
    outline: 1px dotted var(--contrast-active-border);
    outline-offset: -1px;
  }
  /* (the diff editor's revert arrow: there once the pointer or the active line is at the change) */
  .take {
    place-self: center;
    color: inherit;
    opacity: 0;
  }
  .row:is(:hover, .focused) .take {
    opacity: 1;
  }
  .row:is(:hover, .focused) .take[aria-disabled='true'] {
    opacity: 0.4;
    cursor: default;
  }
  .strip {
    flex: none;
    width: 20px;
    border-left: 1px solid var(--border);
    cursor: pointer;
  }
  /* (its ruler: the left's on the left half, the right's on the right half, twice as strong as in the lines) */
  .marks {
    position: relative;
    height: 100%;
  }
  .mark {
    position: absolute;
    min-height: 3px;
    width: 50%;
    background: linear-gradient(var(--mark), var(--mark)), linear-gradient(var(--mark), var(--mark)), var(--edge);
  }
  .mark.added {
    right: 0;
  }
  .mark.moved {
    width: 100%;
    --mark: color-mix(in srgb, var(--charts-blue) 50%, transparent);
    background: var(--mark);
  }
</style>
