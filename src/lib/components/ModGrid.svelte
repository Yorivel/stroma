<script lang="ts" generics="T">
  /*
   * A grid of cards that only draws what is in view (#87): the Nexus Mods tab's mods, tens of thousands of them for a
   * big game. The cards are as wide as fits (at least `width`, the columns filling the row as CSS's auto-fill would)
   * and `height` high, `gap` apart; the rows in view and `OVERSCAN` around them are drawn, under VS Code's overlay
   * scrollbar. `onshown` hears which items are drawn (to read what they show lazily). Arrow keys move the selection
   * card by card; Enter opens it; the right-click menu is the card's.
   */
  import type { Snippet } from 'svelte';
  import { keepsFocus, takesFocus } from '#lib/focus.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import type { MenuEntry } from '#lib/types.ts';

  let {
    items,
    key,
    width = 210,
    height,
    gap = 14,
    label,
    selected = $bindable(),
    card,
    menu,
    onopen,
    onshown,
  }: {
    items: T[];
    key: (item: T) => string | number;
    /** A card's least width (px). */
    width?: number;
    height: number;
    gap?: number;
    /** What the grid is (read out). */
    label: string;
    /** The selected item's key. */
    selected: string | number | null;
    card: Snippet<[T, boolean]>;
    menu: (item: T) => MenuEntry[];
    onopen?: (item: T) => void;
    onshown?: (items: T[]) => void;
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
  const drawn = $derived(items.slice(first * columns, last * columns));

  $effect(() => {
    if (drawn.length) onshown?.(drawn);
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

  // (a new list starts at its top)
  $effect(() => {
    void items;
    if (scroller && !items.some((i) => key(i) === selected)) scroller.scrollTop = 0;
  });

  /** Scrolls item `index` into view. */
  function reveal(index: number) {
    if (!scroller) return;
    const y = Math.floor(index / columns) * rowHeight;
    if (y < scroller.scrollTop) scroller.scrollTop = y;
    else if (y + height > scroller.scrollTop + viewHeight) scroller.scrollTop = y + height - viewHeight;
  }

  function keydown(e: KeyboardEvent) {
    const at = items.findIndex((i) => key(i) === selected);
    const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -columns, ArrowDown: columns }[e.key];
    if (e.key === 'Enter' && at >= 0) {
      e.preventDefault();
      return onopen?.(items[at]);
    }
    const to =
      e.key === 'Home' ? 0 : e.key === 'End' ? items.length - 1 : step === undefined ? null : Math.max(0, at + step);
    if (to === null || !items.length) return;
    e.preventDefault();
    const index = Math.min(items.length - 1, to);
    selected = key(items[index]);
    reveal(index);
  }

  const itemOf = (target: Element) => {
    const at = target.closest<HTMLElement>('[data-index]')?.dataset.index;
    return at === undefined ? undefined : items[Number(at)];
  };
</script>

<div class="mod-grid">
  <div
    class="scroll"
    role="grid"
    aria-label={label}
    aria-rowcount={rowCount}
    tabindex="0"
    bind:this={scroller}
    onscroll={() => (top = scroller?.scrollTop ?? 0)}
    onkeydown={keydown}
    {@attach takesFocus()}
    {@attach keepsFocus()}
    {@attach scrollbar({ smooth: 125 })}
    {@attach contextmenu((target) => {
      const item = itemOf(target);
      if (item === undefined) return null;
      selected = key(item);
      return menu(item);
    })}
  >
    <div class="space" bind:this={space} style:height="{Math.max(0, rowCount * rowHeight - gap)}px">
      {#each drawn as item, i (key(item))}
        {const index = $derived(first * columns + i)}
        <!-- svelte-ignore a11y_click_events_have_key_events (the grid takes the keys: arrows, Enter) -->
        <div
          class="cell"
          role="gridcell"
          tabindex="-1"
          aria-selected={key(item) === selected}
          data-index={index}
          style:top="{Math.floor(index / columns) * rowHeight}px"
          style:left="calc({index % columns} * (100% - {(columns - 1) * gap}px) / {columns} + {(index % columns) *
            gap}px)"
          style:width="calc((100% - {(columns - 1) * gap}px) / {columns})"
          style:height="{height}px"
          onclick={() => (selected = key(item))}
          ondblclick={() => onopen?.(item)}
        >
          {@render card(item, key(item) === selected)}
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
