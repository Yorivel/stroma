<script lang="ts" generics="Row">
  /*
   * A list as VS Code's Extensions list (contrib/extensions/browser/extensionsList.ts, media/extension.css, Modern UI's
   * padding.css; measured live 2026-12-12): 72 px rows 4 px in from the sides, a 36 px picture, the name in semi-bold
   * with the version at the right, the summary dimmed, and a footer with the author and the row's actions (a snippet
   * of the list's user). Its keys and clicks are every list's (lib/list.svelte.ts). Virtual,
   * as VS Code's listView: only the rows in view of the scrolling side bar (and tree.ts's overscan) are in the page,
   * spacers stand for the rest, so a list of hundreds costs as much as one of a dozen. Used by the Downloads view's
   * sections and the Collections view.
   */
  import { drag, type Dragged } from '#lib/drag.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { fadeIn, inView } from '#lib/dom.ts';
  import { keepsFocus } from '#lib/focus.ts';
  import { ListState } from '#lib/list.svelte.ts';
  import { shownRange } from '#lib/tree.ts';
  import { untrack, type Snippet } from 'svelte';
  import type { ExtensionLook, MenuEntry } from '#lib/types.ts';

  let {
    label,
    rows,
    key,
    look,
    waiting = () => false,
    selected = $bindable(null),
    multiple = false,
    place,
    menu,
    onkey,
    onactive,
    onopen,
    actions,
    onend,
    dragged,
  }: {
    /** The list's name, for screen readers. */
    label: string;
    rows: Row[];
    /** A row's key (the selection, `data-row`). */
    key: (row: Row) => string;
    look: (row: Row) => ExtensionLook;
    /** The row's details are on their way: its picture and text are skeleton bars until they come. */
    waiting?: (row: Row) => boolean;
    /** The key of the row last clicked or opened: lists side by side share it, and only its list has it selected. */
    selected?: string | null;
    /** Several rows can be selected. */
    multiple?: boolean;
    /** The name its place is kept under while it doesn't show (lib/place.ts). */
    place?: string;
    /** The right-click menu of a row, for `picked`: the rows selected with it, or it alone. */
    menu?: (row: Row, picked: Row[]) => MenuEntry[] | null;
    /** A key of the list's own on the active row; whether it was used. */
    onkey?: (e: KeyboardEvent, row: Row, picked: Row[]) => boolean;
    /** The user went to a row, by a click (not on a button) or the arrows. */
    onactive?: (row: Row) => void;
    /** A double click on a row (not on a button), or Enter. */
    onopen?: (row: Row) => void;
    /** The footer's buttons; `active`: on the active row, whose buttons Tab reaches. */
    actions?: Snippet<[Row, boolean]>;
    /** The list's end came into view (a list read in pages reads the next). */
    onend?: () => void;
    /** What the rows are when they are dragged out of the list (lib/drag.svelte.ts); null: they can't be. */
    dragged?: (rows: Row[]) => { dragged: Dragged; label: string } | null;
  } = $props();

  /** Pictures that couldn't be loaded (the placeholder shows instead). */
  let broken = $state<Record<string, boolean>>({});
  let list = $state<HTMLElement>();
  /** A row's height (extension.css: 72 px). */
  const ROW = 72;
  /** Where the scroller's view lies over the list, in the list's own px (its top above the view: positive). */
  let viewTop = $state(0);
  let viewHeight = $state(0);
  const range = $derived(shownRange(viewTop, viewHeight, rows.length, ROW));
  const first = $derived(range.first);
  const last = $derived(range.last);
  const shownRows = $derived(rows.slice(first, last));
  $effect(() => {
    if (rows.length && last >= rows.length) onend?.();
  });
  /** The element that scrolls the list (the side bar's panes). */
  let scroller: HTMLElement | null = null;
  /** Reads the view again (after scrolling it from here: the scroll event comes a frame later). */
  let measure = () => {};

  /** Follows the scroller's view over the list (its scrolling, and both's size: sections folding above it). */
  function track(node: HTMLElement) {
    let at: Element | null = node.parentElement;
    while (at && !/auto|scroll/.test(getComputedStyle(at).overflowY)) at = at.parentElement;
    scroller = at as HTMLElement | null;
    const view = scroller ?? document.documentElement;
    const update = () => {
      const s = view.getBoundingClientRect();
      viewTop = s.top - node.getBoundingClientRect().top;
      viewHeight = view.clientHeight;
    };
    update();
    measure = update;
    // (sizes read at the next frame: rows changed inside the observer's own pass made "ResizeObserver loop
    // completed with undelivered notifications")
    let frame = 0;
    const sizes = new ResizeObserver(() => {
      frame ||= requestAnimationFrame(() => {
        frame = 0;
        update();
      });
    });
    sizes.observe(view);
    sizes.observe(node);
    view.addEventListener('scroll', update, { passive: true });
    return () => {
      sizes.disconnect();
      cancelAnimationFrame(frame);
      view.removeEventListener('scroll', update);
    };
  }
  const barWidths = (i: number) => [55 + ((i * 17) % 30), 70 + ((i * 13) % 25), 30 + ((i * 7) % 15)];
  /** The rows that waited for their details: their text fades in when it comes (`.text-in`, a CSS animation: Svelte's
   *  `fade` read each element's style first, 430 of them at once froze the window for half a second); rows that never
   *  waited show it at once. Not reactive: read as the text is made. */
  const waited = new Set<string>();
  $effect.pre(() => {
    for (const r of rows) if (waiting(r)) waited.add(key(r));
  });
  const id = $props.id();
  const rowOf = (k: string | null | undefined) => rows.find((r) => key(r) === k);
  const model = new ListState({
    keys: () => rows.map(key),
    labels: () => rows.map((r) => look(r).name),
    multiple: () => multiple,
    page: () => Math.max(1, Math.floor(viewHeight / ROW) - 1),
    place: () => place,
    onopen: open,
    onmoved: (k) => onactive?.(rowOf(k)!),
    reveal(index) {
      if (!scroller || !list) return;
      const top = list.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
      const above = top + index * ROW;
      if (above < scroller.scrollTop) scroller.scrollTop = above;
      else if (above + ROW > scroller.scrollTop + scroller.clientHeight)
        scroller.scrollTop = above + ROW - scroller.clientHeight;
      measure();
    },
  });
  // (the row last chosen is selected in the list that has it, also when it was opened from elsewhere)
  const mine = $derived(rowOf(selected) !== undefined);
  $effect(() => {
    const k = selected;
    const here = mine;
    untrack(() => {
      if (k === null) return;
      if (!here) model.selection.clear();
      else if (!model.selection.has(k)) model.focus(k, 'alone');
    });
  });

  function open(k: string) {
    const row = rowOf(k);
    if (!row) return;
    selected = k;
    onopen?.(row);
  }
  const picked = (k: string) => model.picked(k).map((other) => rowOf(other)!);

  /** Takes the focus: at its active row, else at the first. */
  export function focus() {
    list?.focus({ preventScroll: true });
    if (model.focused === null && rows[0]) model.focus(key(rows[0]));
  }

  function keydown(e: KeyboardEvent) {
    if (e.target !== list) return; // (keys in the row's own buttons)
    const row = rowOf(model.focused);
    if (row && onkey?.(e, row, picked(key(row)))) e.preventDefault();
    else model.keydown(e);
  }
  function rowMenu(target: Element, keyboard: boolean): MenuEntry[] | null {
    const k = keyboard && target === list ? model.focused : target.closest<HTMLElement>('[data-row]')?.dataset.row;
    const row = rowOf(k);
    if (!row || !menu) return null;
    model.aim(key(row));
    return menu(row, picked(key(row)));
  }
</script>

<div
  class={['list list-rows', { 'element-focused': model.focused !== null }]}
  role="listbox"
  aria-label={label}
  aria-multiselectable={multiple || undefined}
  aria-activedescendant={shownRows.some((r) => key(r) === model.focused) ? `${id}-${model.focused}` : undefined}
  tabindex={rows.length ? 0 : -1}
  bind:this={list}
  onkeydown={keydown}
  {@attach track}
  {@attach keepsFocus()}
  {@attach contextmenu(rowMenu)}
>
  <div class="spacer" style:height="{first * ROW}px"></div>
  {#each shownRows as r, n (key(r))}
    {const i = $derived(first + n)}
    {const k = $derived(key(r))}
    {const l = $derived(look(r))}
    {const picture = $derived(l.picture && !broken[k] ? l.picture : null)}
    {const loading = $derived(waiting(r))}
    {const bars = $derived(barWidths(i))}
    {const fade = $derived(waited.has(k))}
    <!-- svelte-ignore a11y_click_events_have_key_events (the list takes the keys) -->
    <div
      id="{id}-{k}"
      class={['row list-row', { selected: model.selection.has(k), focused: k === model.focused }]}
      role="option"
      aria-selected={model.selection.has(k)}
      aria-label={l.name}
      aria-setsize={rows.length}
      aria-posinset={i + 1}
      tabindex="-1"
      data-row={k}
      {@attach inView()}
      onpointerdown={(e) => {
        if (dragged && !(e.target as Element).closest('button')) drag.press(e, () => dragged(picked(k)));
      }}
      onclick={(e) => {
        if ((e.target as Element).closest('button')) model.aim(k);
        else if (model.click(e, k)) selected = k;
      }}
      ondblclick={(e) => !(e.target as Element).closest('button') && open(k)}
    >
      <div class="icon-container">
        {#if loading || picture}
          <span class="icon skeleton fade-placeholder"></span>
        {:else}
          <span class="icon codicon codicon-{l.icon ?? 'package'} fade-placeholder"></span>
        {/if}
        {#if picture}
          <img
            class="icon"
            src={picture}
            alt=""
            {@attach fadeIn(picture)}
            onerror={() => (broken = { ...broken, [k]: true })}
          />
        {/if}
      </div>
      <div
        class="details"
        {@attach hover({
          text: loading ? '' : [`${l.name} ${l.version ?? ''}`, l.summary].filter(Boolean).join('\n'),
          whenCut: true,
        })}
      >
        <div class="header">
          {#if loading}
            <span class="skeleton bar" style:width="{bars[0]}%"></span>
          {:else}
            <span class={['name', { 'text-in': fade }]}>{l.name}</span>
            {#if l.tracked}<span
                class="tracked codicon codicon-eye"
                role="img"
                aria-label="Tracked on Nexus Mods"
                {@attach hover({ text: 'Tracked on Nexus Mods' })}
              ></span>{/if}
            {#if l.version}<span class={['version', { 'text-in': fade }]}>{l.version}</span>{/if}
          {/if}
        </div>
        {#if loading}
          <div class="description"><span class="skeleton bar" style:width="{bars[1]}%"></span></div>
        {:else}
          <div class={['description', { 'text-in': fade }]}>{l.summary ?? ''}</div>
        {/if}
        <div class="footer">
          {#if loading}
            <span class="publisher"><span class="skeleton bar" style:width="{bars[2]}%"></span></span>
          {:else}
            <span class={['publisher', { 'text-in': fade }]}>{l.publisher ?? ''}</span>
          {/if}
          <span class="actions">{@render actions?.(r, k === model.focused)}</span>
        </div>
      </div>
    </div>
  {/each}
  <div class="spacer" style:height="{(rows.length - last) * ROW}px"></div>
</div>

<style>
  .list {
    outline: none;
    display: flex;
    flex-direction: column;
  }
  .spacer {
    flex-shrink: 0;
  }
  /* The row (extension.css:13-20, list.css, roundedCorners.css); its colours are every list's (app.css .list-row). */
  .row {
    flex-shrink: 0;
    height: 72px;
    margin: 0 4px;
    padding-left: 16px;
    display: flex;
    overflow: hidden;
    border-radius: var(--radius-s);
  }
  /* The picture: 36 px, 2 px corners, 16 px before the text (extension.css:22-26, the icon's own rules). */
  .icon-container {
    position: relative;
    flex-shrink: 0;
    width: 52px;
    display: flex;
    align-items: center;
  }
  img.icon {
    position: absolute; /* (over the placeholder until it has loaded) */
    left: 0;
  }
  /* (each bar as tall as the line it stands for: the text takes its place without moving the row) */
  .skeleton.bar {
    height: 10px;
  }
  /* (only the rows in view shimmer: the others' bars stay still, at no cost) */
  .row:not(:global(.in-view)) .skeleton::after {
    animation: none;
  }
  .text-in {
    animation: text-in 0.3s ease-out; /* (the dialogs' fade) */
  }
  @keyframes text-in {
    from {
      opacity: 0;
    }
  }
  .description .skeleton.bar {
    margin: 4px 0 3px; /* (the summary's line: 17 px) */
  }
  .publisher .skeleton.bar {
    margin: 7px 0;
  }
  .icon {
    width: 36px;
    height: 36px;
    border-radius: 2px;
    object-fit: cover;
  }
  .codicon.icon {
    font-size: 36px;
    color: var(--fg-icon);
  }
  .details {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    overflow: hidden;
  }
  /* (extension.css:54-81 and :116-119: the install count's place, 11 px, 6 px before the end) */
  .header {
    height: 20px;
    display: flex;
    align-items: center;
    padding-right: 10px;
    overflow: hidden;
  }
  .name {
    min-width: 0;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tracked {
    flex-shrink: 0;
    margin-left: 6px;
    font-size: 14px;
    color: var(--fg-description);
  }
  .version {
    flex-shrink: 0;
    margin: 0 6px 0 auto;
    padding-left: 6px;
    font-size: 11px;
  }
  /* (extension.css:172-178: dimmed but in a selected row) */
  .description {
    padding-right: 8px;
    line-height: normal;
    color: var(--fg-description);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .list:focus-within .row.selected :is(.description, .publisher, .tracked) {
    color: inherit;
  }
  /* (extension.css:185-206: 24 px under 2 px; the author in 11 px semi-bold) */
  .footer {
    flex-shrink: 0;
    height: 26px;
    padding: 2px 2px 0 0;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    overflow: hidden;
  }
  .publisher {
    flex: 1;
    min-width: 0;
    padding-left: 1px;
    line-height: 24px;
    font-size: 11px;
    font-weight: 600;
    color: var(--fg-description);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .actions {
    display: flex;
    align-items: center;
    margin-right: 4px;
  }
</style>
