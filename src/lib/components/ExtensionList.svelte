<script lang="ts" generics="Row">
  /*
   * A list as VS Code's Extensions list (contrib/extensions/browser/extensionsList.ts, media/extension.css, Modern UI's
   * padding.css; measured live 2026-12-12): 72 px rows 4 px in from the sides, a 36 px picture, the name in semi-bold
   * with the version at the right, the summary dimmed, and a footer with the author and the row's actions (a snippet
   * of the list's user). Up / Down / Home / End move through the list, which is one Tab stop (listWidget.ts). Virtual,
   * as VS Code's listView: only the rows in view of the scrolling side bar (and tree.ts's overscan) are in the page,
   * spacers stand for the rest, so a list of hundreds costs as much as one of a dozen. Used by the Downloads view's
   * sections and the Collections view.
   */
  import { fadeIn, inView } from '#lib/dom.ts';
  import { navigate } from '#lib/keys.ts';
  import { shownRange } from '#lib/tree.ts';
  import { tick, type Snippet } from 'svelte';
  import type { ExtensionLook } from '#lib/types.ts';

  let {
    label,
    rows,
    key,
    look,
    waiting = () => false,
    selected = $bindable(null),
    onopen,
    actions,
    onend,
  }: {
    /** The list's name, for screen readers. */
    label: string;
    rows: Row[];
    /** A row's key (the selection, `data-row`). */
    key: (row: Row) => string;
    look: (row: Row) => ExtensionLook;
    /** The row's details are on their way: its picture and text are skeleton bars until they come. */
    waiting?: (row: Row) => boolean;
    /** The selected row's key. */
    selected?: string | null;
    /** A row was clicked (not on a button) or Enter pressed on it. */
    onopen?: (row: Row) => void;
    /** The footer's buttons. */
    actions?: Snippet<[Row]>;
    /** The list's end came into view (a list read in pages reads the next). */
    onend?: () => void;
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
  /** The row that takes the focus when Tab reaches the list: the selected one, else the first. */
  const tabStop = $derived(
    Math.max(
      0,
      rows.findIndex((r) => key(r) === selected),
    ),
  );
  /** The row that takes the focus when Tab reaches the list: the selected one if it is in the page, else the first
   *  in the page. */
  const tabRow = $derived(tabStop >= first && tabStop < last ? tabStop : first);
  async function keydown(e: KeyboardEvent) {
    if (e.target !== e.currentTarget) return; // (keys in the row's own buttons)
    const at = rows.findIndex((r) => key(r) === (e.currentTarget as HTMLElement).dataset.row);
    if (e.key === 'Enter' && at >= 0) {
      e.preventDefault();
      onopen?.(rows[at]);
      return;
    }
    const to = navigate(e.key, at, rows.length, { orientation: 'vertical', wrap: false, start: 'first' });
    if (to === null) return;
    e.preventDefault();
    // (a row out of the page: scroll it into view first, as little as needed, then focus it)
    if (scroller && list && (to < first || to >= last)) {
      const top = list.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
      scroller.scrollTop = to < first ? top + to * ROW : top + (to + 1) * ROW - scroller.clientHeight;
      measure();
      await tick();
    }
    list?.querySelector<HTMLElement>(`.row[data-row="${CSS.escape(key(rows[to]))}"]`)?.focus();
  }
</script>

<div class="list list-rows" role="listbox" aria-label={label} bind:this={list} {@attach track}>
  <div class="spacer" style:height="{first * ROW}px"></div>
  {#each shownRows as r, n (key(r))}
    {const i = $derived(first + n)}
    {const k = $derived(key(r))}
    {const l = $derived(look(r))}
    {const picture = $derived(l.picture && !broken[k] ? l.picture : null)}
    {const loading = $derived(waiting(r))}
    {const bars = $derived(barWidths(i))}
    {const fade = $derived(waited.has(k))}
    <div
      class={['row list-row', { selected: k === selected }]}
      role="option"
      aria-selected={k === selected}
      aria-label={l.name}
      aria-setsize={rows.length}
      aria-posinset={i + 1}
      tabindex={i === tabRow ? 0 : -1}
      data-row={k}
      {@attach inView()}
      onclick={(e) => {
        selected = k;
        if (!(e.target as Element).closest('button')) onopen?.(r);
      }}
      onfocus={(e) => e.target === e.currentTarget && (selected = k)}
      onkeydown={keydown}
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
      <div class="details">
        <div class="header">
          {#if loading}
            <span class="skeleton bar" style:width="{bars[0]}%"></span>
          {:else}
            <span class={['name', { 'text-in': fade }]}>{l.name}</span>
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
          <span class="actions">{@render actions?.(r)}</span>
        </div>
      </div>
    </div>
  {/each}
  <div class="spacer" style:height="{(rows.length - last) * ROW}px"></div>
</div>

<style>
  .list {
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
  .row:focus-visible {
    outline-offset: -1px;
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
  .list:focus-within .row.selected .description {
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
