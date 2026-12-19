<script lang="ts">
  /*
   * One section's downloads in the Downloads view, as VS Code's Extensions list (contrib/extensions/browser/
   * extensionsList.ts, media/extension.css, Modern UI's padding.css; measured live 2026-12-12): 72 px rows 4 px in
   * from the sides, the mod page's 36 px picture, its name in semi-bold with the version at the right, its summary
   * dimmed, and a footer with the author and the row's action: Install (the prominent text button; a mod
   * not downloaded yet, a tracked one: `getLabel`) or, once installed, the Manage gear with its menu (also the row's right-click menu, as VS Code's). Up / Down / Home / End
   * move through the list, which is one Tab stop (listWidget.ts). Virtual, as VS Code's listView: only the rows in view
   * of the scrolling side bar (and tree.ts's overscan) are in the page, spacers stand for the rest, so a list of
   * hundreds costs as much as one of a dozen.
   */
  import { fadeIn, inView } from '$lib/dom';
  import { hover } from '$lib/hover';
  import { navigate } from '$lib/keys';
  import { shownRange } from '$lib/tree';
  import { tick } from 'svelte';
  import type { Download, DownloadUpdate, NexusPage } from '$lib/types';

  let {
    label,
    rows,
    pages,
    loadingPages = false,
    selected = $bindable(null),
    oninstall,
    onmanage,
    onopen,
    updates = {},
    onupdate,
    getLabel = 'Install',
    onget,
  }: {
    /** The section's name, for screen readers. */
    label: string;
    rows: Download[];
    /** The Nexus pages read so far, by page id. */
    pages: Record<number, NexusPage>;
    /** Nexus pages are being read: a row waiting for its page shows a skeleton until it comes. */
    loadingPages?: boolean;
    /** The selected download's key. */
    selected?: string | null;
    /** Install was clicked. */
    oninstall: (download: Download) => void;
    /** The Manage gear was clicked (its menu opens under it, right-aligned). */
    onmanage: (download: Download, at: { x: number; y: number; keyboard: boolean }) => void;
    /** A row was clicked or Enter pressed on it: its page opens. */
    onopen?: (download: Download) => void;
    /** The installed downloads' updates, by key. */
    updates?: Record<string, DownloadUpdate>;
    /** "Update to ..." was clicked. */
    onupdate?: (download: Download) => void;
    /** A mod not downloaded yet: its button's text, and what it does. */
    getLabel?: string;
    onget?: (download: Download) => void;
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
    return {
      destroy() {
        sizes.disconnect();
        cancelAnimationFrame(frame);
        view.removeEventListener('scroll', update);
      },
    };
  }

  const pageOf = (d: Download) => (d.modId === null ? undefined : pages[d.modId]);
  /** The row's page is on its way: its picture and text are skeleton bars until it comes (each bar a width of its
   *  own, so the rows don't look stamped). */
  const waiting = (d: Download) => loadingPages && d.modId !== null && !pages[d.modId];
  const barWidths = (i: number) => [55 + ((i * 17) % 30), 70 + ((i * 13) % 25), 30 + ((i * 7) % 15)];
  /** The rows that waited for their page: their text fades in when it comes (`.text-in`, a CSS animation: Svelte's
   *  `fade` read each element's style first, 430 of them at once froze the window for half a second); rows that never
   *  waited show it at once. Not reactive: read as the text is made. */
  const waited = new Set<string>();
  $effect.pre(() => {
    for (const d of rows) if (waiting(d)) waited.add(d.key);
  });
  const version = (d: Download) => d.installed[0]?.version ?? d.archives[0]?.version ?? '';
  /** The row that takes the focus when Tab reaches the list: the selected one, else the first. */
  const tabStop = $derived(
    Math.max(
      0,
      rows.findIndex((d) => d.key === selected),
    ),
  );

  /** The row that takes the focus when Tab reaches the list: the selected one if it is in the page, else the first
   *  in the page. */
  const tabRow = $derived(tabStop >= first && tabStop < last ? tabStop : first);

  async function keydown(e: KeyboardEvent) {
    if (e.target !== e.currentTarget) return; // (keys in the row's own buttons)
    const key = (e.currentTarget as HTMLElement).dataset.download;
    const at = rows.findIndex((d) => d.key === key);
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
    list?.querySelector<HTMLElement>(`.row[data-download="${CSS.escape(rows[to].key)}"]`)?.focus();
  }
</script>

<div class="list" role="listbox" aria-label={label} bind:this={list} use:track>
  <div class="spacer" style:height="{first * ROW}px"></div>
  {#each shownRows as d, n (d.key)}
    {@const i = first + n}
    {@const page = pageOf(d)}
    {@const picture = page?.thumbnailUrl && !broken[d.key] ? page.thumbnailUrl : null}
    {@const loading = waiting(d)}
    {@const bars = barWidths(i)}
    <div
      class="row"
      class:selected={d.key === selected}
      role="option"
      aria-selected={d.key === selected}
      aria-label={page?.name ?? d.name}
      aria-setsize={rows.length}
      aria-posinset={i + 1}
      tabindex={i === tabRow ? 0 : -1}
      data-download={d.key}
      use:inView
      onclick={(e) => {
        selected = d.key;
        if (!(e.target as Element).closest('button')) onopen?.(d);
      }}
      onfocus={(e) => e.target === e.currentTarget && (selected = d.key)}
      onkeydown={keydown}
    >
      <div class="icon-container">
        {#if loading || picture}
          <span class="icon skeleton fade-placeholder"></span>
        {:else}
          <span class="icon codicon codicon-package fade-placeholder"></span>
        {/if}
        {#if picture}
          <img
            class="icon"
            src={picture}
            alt=""
            use:fadeIn={picture}
            onerror={() => (broken = { ...broken, [d.key]: true })}
          />
        {/if}
      </div>
      <div class="details">
        <div class="header">
          {#if loading}
            <span class="skeleton bar" style:width="{bars[0]}%"></span>
          {:else}
            <span class="name" class:text-in={waited.has(d.key)}>{page?.name ?? d.name}</span>
            {#if version(d)}<span class="version" class:text-in={waited.has(d.key)}>{version(d)}</span>{/if}
          {/if}
        </div>
        {#if loading}
          <div class="description"><span class="skeleton bar" style:width="{bars[1]}%"></span></div>
        {:else}
          <div class="description" class:text-in={waited.has(d.key)}>{page?.summary ?? d.archives[0]?.title ?? ''}</div>
        {/if}
        <div class="footer">
          {#if loading}
            <span class="publisher"><span class="skeleton bar" style:width="{bars[2]}%"></span></span>
          {:else}
            <span class="publisher" class:text-in={waited.has(d.key)}>
              {page?.author ?? (d.modId === null ? 'Not on Nexus Mods' : 'Nexus Mods')}{d.archives.length > 1
                ? ` · ${d.archives.length} files`
                : ''}
            </span>
          {/if}
          <span class="actions">
            {#if updates[d.key]?.updates === 'ignore'}
              <span
                class="ignored codicon codicon-sync-ignored"
                aria-label="Updates ignored"
                use:hover={{ text: 'Updates ignored' }}
              ></span>
            {:else if updates[d.key]?.update.kind === 'available'}
              <button class="install" tabindex="-1" onclick={() => onupdate?.(d)}>
                Update to {updates[d.key]?.file?.version ?? 'the newest file'}
              </button>
            {/if}
            {#if d.installed.length}
              <button
                class="icon-button manage"
                tabindex="-1"
                aria-label="Manage"
                use:hover={{ text: 'Manage' }}
                onclick={(e) => {
                  const r = e.currentTarget.getBoundingClientRect();
                  onmanage(d, { x: r.right, y: r.bottom, keyboard: e.detail === 0 });
                }}
              >
                <span class="codicon codicon-gear"></span>
              </button>
            {:else if d.archives.length}
              <button class="install" tabindex="-1" onclick={() => oninstall(d)}>Install</button>
            {:else if d.modId !== null}
              <button class="install" tabindex="-1" onclick={() => onget?.(d)}>{getLabel}</button>
            {/if}
          </span>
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
  /* The row (extension.css:13-20, list.css, roundedCorners.css): its colours as every list's. */
  .row {
    flex-shrink: 0;
    height: 72px;
    margin: 0 4px;
    padding-left: 16px;
    display: flex;
    overflow: hidden;
    border-radius: var(--radius-s);
  }
  .row:hover:not(.selected) {
    background: var(--list-hover);
  }
  .row.selected {
    background: var(--list-selected-inactive);
  }
  .list:focus-within .row.selected {
    background: var(--list-selected);
    color: var(--list-selected-fg);
  }
  .row:focus-visible {
    outline-offset: -1px;
  }
  :global(:root[data-theme$='-hc']) .row:hover:not(.selected) {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
  }
  :global(:root[data-theme$='-hc']) .row.selected {
    outline: 1px dotted var(--contrast-active-border);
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
  /* (an ignored mod's updates: the icon VS Code marks ignored things with, dimmed as the footer's text) */
  .ignored {
    margin: 2px 4px 0 6px;
    color: var(--fg-description);
  }
  /* Install (extensionActions.css: .extension-action.label, prominent): 11 px on the button colours, 6 px after
     what is before it, 2 px down. */
  .install {
    margin: 2px 0 0 6px;
    padding: 0 5px;
    line-height: 16px;
    font-size: 11px;
    border: 1px solid var(--button-border, transparent);
    border-radius: var(--radius-s);
    background: var(--button-bg);
    color: var(--button-fg);
    white-space: nowrap;
  }
  .install:hover {
    background: var(--button-hover);
  }
  .manage {
    margin: 2px 0 0 6px;
    color: var(--fg-icon);
  }
</style>
