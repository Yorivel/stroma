<script lang="ts" generics="T">
  /*
   * A grid of cards that only draws what is in view (#87): the Nexus Mods tab's mods, tens of thousands of them for a
   * big game. The cards are as wide as fits (at least `width`, the columns filling the row as CSS's auto-fill would)
   * and `height` high, `gap` apart; the rows in view and `OVERSCAN` around them are drawn, under VS Code's overlay
   * scrollbar. `onshown` hears which items are drawn (to read what they show lazily). Its keys and clicks are every list's
   * (lib/list.svelte.ts); Enter opens the active card; the right-click menu is the card's.
   */
  import { untrack, type Snippet } from 'svelte';
  import { drag, type Dragged } from '#lib/drag.svelte.ts';
  import { ListState } from '#lib/list.svelte.ts';
  import { keepsScroll } from '#lib/place.ts';
  import { keepsFocus, takesFocus } from '#lib/focus.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import type { MenuEntry } from '#lib/types.ts';

  let {
    items,
    key,
    name,
    place,
    shows,
    width = 210,
    height,
    gap = 14,
    label,
    selected = $bindable(),
    card,
    menu,
    onopen,
    onshown,
    onpast,
    dragged,
  }: {
    items: T[];
    key: (item: T) => string | number;
    /** What typing finds an item by. */
    name: (item: T) => string;
    /** The name its place is kept under while it doesn't show (lib/place.ts). */
    place: string;
    /** What it shows (the search, the filters, the order): another starts at its top. */
    shows: string;
    /** A card's least width (px). */
    width?: number;
    height: number;
    gap?: number;
    /** What the grid is (read out). */
    label: string;
    /** The selected item's key. */
    selected: string | number | null;
    /** A card; selected; and active, whose buttons Tab reaches. */
    card: Snippet<[T, boolean, boolean]>;
    menu: (item: T) => MenuEntry[];
    onopen?: (item: T) => void;
    onshown?: (items: T[]) => void;
    /** Page Down on the last item (1), Page Up on the first (-1): in a grid in pages, on to the next. */
    onpast?: (by: -1 | 1) => void;
    /** What a card is when it is dragged out of the grid (lib/drag.svelte.ts); null: it can't be. */
    dragged?: (item: T) => { dragged: Dragged; label: string } | null;
  } = $props();

  /** Rows drawn above and below those in view. */
  const OVERSCAN = 2;
  let scroller = $state<HTMLElement>();
  /** What the cards lie in (its width is theirs, inside whatever margin it is given). */
  let space = $state<HTMLElement>();
  let top = $state(0);
  let viewWidth = $state(0);
  let viewHeight = $state(0);
  const columns = $derived(Math.max(1, Math.floor((viewWidth + gap) / (width + gap))));
  const rowHeight = $derived(height + gap);
  const rowCount = $derived(Math.ceil(items.length / columns));
  const first = $derived(Math.max(0, Math.floor(top / rowHeight) - OVERSCAN));
  const last = $derived(Math.min(rowCount, Math.ceil((top + viewHeight) / rowHeight) + OVERSCAN));
  const rows = $derived(Array.from({ length: Math.max(0, last - first) }, (_, i) => first + i));
  const drawn = $derived(items.slice(first * columns, last * columns));

  $effect(() => {
    // (not before it is measured: until then it has one column, and its few cards would be read on their own)
    if (viewHeight && drawn.length) onshown?.(drawn);
  });

  $effect(() => {
    if (!scroller || !space) return;
    const watch = new ResizeObserver(() => {
      viewWidth = space!.clientWidth;
      viewHeight = scroller!.clientHeight;
    });
    watch.observe(scroller);
    watch.observe(space);
    return () => watch.disconnect();
  });

  /** Scrolls item `index` into view. */
  function reveal(index: number) {
    if (!scroller) return;
    const y = Math.floor(index / columns) * rowHeight;
    if (y < scroller.scrollTop) scroller.scrollTop = y;
    else if (y + height > scroller.scrollTop + viewHeight) scroller.scrollTop = y + height - viewHeight;
  }

  const id = $props.id();
  const model = new ListState({
    keys: () => items.map((i) => `${key(i)}`),
    labels: () => items.map(name),
    columns: () => columns,
    page: () => Math.max(1, Math.floor(viewHeight / rowHeight)),
    place: () => place,
    // (the selected item stays selected while another page shows)
    hidden: () => (selected === null ? [] : [`${selected}`]),
    reveal,
    onopen(k) {
      const item = items.find((i) => `${key(i)}` === k);
      if (item === undefined) return;
      selected = key(item);
      onopen?.(item);
    },
  });
  // (extensionsViews.ts setModel; not when only the cards are made anew, as each time a file of theirs is read)
  let shown = untrack(() => shows);
  $effect(() => {
    if (shows === shown) return;
    shown = shows;
    untrack(() => (model.focused = null));
    if (scroller) scroller.scrollTop = 0;
  });
  // (a card selected from elsewhere: its details' link, the menu)
  $effect(() => {
    const k = selected === null ? null : `${selected}`;
    untrack(() => {
      if (k !== null && !model.selection.has(k) && items.some((i) => `${key(i)}` === k)) model.focus(k, 'alone');
    });
  });
  const choose = (item: T) => {
    model.focus(`${key(item)}`, 'alone');
    selected = key(item);
  };

  /** The first item in view (by its place in `items`). */
  export const firstShown = () => Math.min(items.length - 1, Math.round(top / rowHeight) * columns);

  /** Scrolls item `index` to the top. */
  export function scrollTo(index: number) {
    if (scroller) scroller.scrollTop = Math.floor(index / columns) * rowHeight;
  }

  /** Takes the focus: at its active card, else at the first. */
  export function focus() {
    scroller?.focus({ preventScroll: true });
    if (model.focused === null && items.length) model.focus(`${key(items[0])}`);
  }

  /** Makes the first item active, or the last. */
  export function focusEnd(last: boolean) {
    const item = items.at(last ? -1 : 0);
    if (item !== undefined) model.focus(`${key(item)}`);
  }

  function keydown(e: KeyboardEvent) {
    const at = items.findIndex((i) => `${key(i)}` === model.focused);
    const by = e.key === 'PageDown' && at === items.length - 1 ? 1 : e.key === 'PageUp' && at === 0 ? -1 : 0;
    if (!by || !onpast || e.ctrlKey || e.altKey || e.shiftKey || e.metaKey) return void model.keydown(e);
    e.preventDefault();
    onpast(by);
  }

  const itemOf = (target: Element) => {
    const at = target.closest<HTMLElement>('[data-index]')?.dataset.index;
    return at === undefined ? undefined : items[Number(at)];
  };
</script>

<div class="mod-grid">
  <div
    class={['scroll', { 'element-focused': model.focused !== null }]}
    role="grid"
    aria-label={label}
    aria-rowcount={rowCount}
    aria-colcount={columns}
    aria-activedescendant={drawn.some((i) => `${key(i)}` === model.focused) ? `${id}-${model.focused}` : undefined}
    tabindex="0"
    bind:this={scroller}
    onscroll={() => (top = scroller?.scrollTop ?? 0)}
    onkeydown={(e) => e.target === scroller && keydown(e)}
    {@attach takesFocus()}
    {@attach keepsFocus()}
    {@attach scrollbar({ smooth: 125 })}
    {@attach keepsScroll(place)}
    {@attach contextmenu((target, keyboard) => {
      const item = keyboard && target === scroller ? items.find((i) => `${key(i)}` === model.focused) : itemOf(target);
      if (item === undefined) return null;
      choose(item);
      return menu(item);
    })}
  >
    <div class="space" bind:this={space} style:height="{Math.max(0, rowCount * rowHeight - gap)}px">
      {#each rows as row (row)}
        <div class="contents" role="row" aria-rowindex={row + 1}>
          {#each items.slice(row * columns, (row + 1) * columns) as item, i (key(item))}
            {const index = $derived(row * columns + i)}
            <!-- svelte-ignore a11y_click_events_have_key_events (the grid takes the keys: arrows, Enter) -->
            <div
              id="{id}-{key(item)}"
              class={['cell', { focused: `${key(item)}` === model.focused }]}
              role="gridcell"
              tabindex="-1"
              aria-selected={model.selection.has(`${key(item)}`)}
              data-index={index}
              style:top="{Math.floor(index / columns) * rowHeight}px"
              style:left="calc({index % columns} * (100% - {(columns - 1) * gap}px) / {columns} + {(index % columns) *
                gap}px)"
              style:width="calc((100% - {(columns - 1) * gap}px) / {columns})"
              style:height="{height}px"
              onpointerdown={(e) => {
                if (dragged && !(e.target as Element).closest('button, a')) drag.press(e, () => dragged(item));
              }}
              onclick={() => choose(item)}
              ondblclick={() => onopen?.(item)}
            >
              {@render card(item, model.selection.has(`${key(item)}`), `${key(item)}` === model.focused)}
            </div>
          {/each}
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .mod-grid {
    position: relative; /* (the overlay scrollbar's) */
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .scroll {
    flex: 1;
    overflow: hidden auto;
    outline: none;
  }
  .space {
    position: relative;
  }
  .cell {
    position: absolute;
    outline: none;
  }
</style>
