<script lang="ts">
  /*
   * VS Code's editor tabs in Modern UI's connected style (workbench/browser/parts/editor/multiEditorTabsControl.ts,
   * media/multieditortabscontrol.css, contrib/modernUI/.../tabs.css + connectedEditorTabs.css). The active tab is cut
   * out of the strip in the editor's colour, 1 px past the row at top and bottom, with 7 px top corners and concave
   * 7 px shoulders where it meets the editor (none at the strip's left edge, where the card's corner rounds it).
   * Inactive tabs show a 4 px pill on hover and a divider between two of them. Each tab paints on its own layers
   * (fill, edge, divider) so its box stays the full row for the pointer.
   * Behaviour (multiEditorTabsControl.ts): a tab opens on mouse-down; middle-click closes; a double-click keeps a
   * preview tab; Left / Right / Home / End move between tabs; the wheel scrolls the strip sideways. Closing the open
   * tab opens the one used before it.
   */
  import { scrollbar } from '$lib/scrollbar';
  import type { Snippet } from 'svelte';
  import type { Tab } from '$lib/types';

  let {
    tabs = $bindable(),
    active = $bindable(),
    actions,
  }: {
    tabs: Tab[];
    active: string;
    /** Buttons at the strip's right end (VS Code's editor actions). */ actions?: Snippet;
  } = $props();

  /** Most recently used first, for which tab opens when the open one closes. */
  let used = $state<string[]>([]);
  $effect(() => {
    if (active && used[0] !== active) used = [active, ...used.filter((id) => id !== active)];
  });

  function open(id: string) {
    active = id;
  }

  function close(id: string) {
    tabs = tabs.filter((t) => t.id !== id);
    used = used.filter((u) => u !== id);
    if (active === id && tabs.length) active = used.find((u) => tabs.some((t) => t.id === u)) ?? tabs[0].id;
  }

  function mousedown(e: MouseEvent, id: string) {
    if (e.button === 1) e.preventDefault(); // (no autoscroll from the middle button)
    if (e.button !== 0 || (e.target as HTMLElement).closest('.tab-actions')) return;
    open(id);
  }

  function keydown(e: KeyboardEvent, i: number) {
    const to =
      e.key === 'ArrowLeft' || e.key === 'ArrowUp'
        ? i - 1
        : e.key === 'ArrowRight' || e.key === 'ArrowDown'
          ? i + 1
          : e.key === 'Home'
            ? 0
            : e.key === 'End'
              ? tabs.length - 1
              : e.key === 'Enter' || e.key === ' '
                ? i
                : -1;
    if (to < 0 || to >= tabs.length) return;
    e.preventDefault();
    open(tabs[to].id);
    scroller?.querySelectorAll<HTMLElement>('.tab')[to]?.focus();
  }

  function keep(t: Tab) {
    if (t.preview) tabs = tabs.map((x) => (x.id === t.id ? { ...x, preview: false } : x));
  }

  // The wheel scrolls the strip sideways (scrollYToX).
  let scroller = $state<HTMLElement>();
  function wheel(e: WheelEvent) {
    if (!scroller || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
    scroller.scrollLeft += e.deltaY;
    e.preventDefault();
  }
</script>

<div class="title">
  <div
    class="tabs-scroller"
    bind:this={scroller}
    onwheel={wheel}
    use:scrollbar={{ horizontal: true, size: 3, top: true }}
  >
    <div class="tabs-container" role="tablist" aria-label="Open editors">
      {#each tabs as t, i (t.id)}
        <div
          class="tab"
          class:active={t.id === active}
          class:has-icon={!!t.icon}
          role="tab"
          tabindex="0"
          aria-selected={t.id === active}
          onmousedown={(e) => mousedown(e, t.id)}
          onauxclick={(e) => e.button === 1 && close(t.id)}
          ondblclick={() => keep(t)}
          onkeydown={(e) => keydown(e, i)}
        >
          <span class="tab-fill"></span>
          <span class="tab-connected-edge"></span>
          <span class="tab-divider"></span>
          {#if t.icon}<span class="icon codicon codicon-{t.icon}"></span>{/if}
          <span class="label" class:italic={t.preview}>{t.label}</span>
          <span class="tab-actions">
            <button class="x" tabindex="-1" aria-label="Close {t.label}" onclick={() => close(t.id)}>
              <span class="codicon codicon-close-small"></span><!-- (CloseEditorTabAction uses closeSmall) -->
            </button>
          </span>
        </div>
      {/each}
    </div>
  </div>
  {#if actions}<div class="editor-actions">{@render actions()}</div>{/if}
</div>

<style>
  /* The strip: 31 px rows over a 1 px seam (connectedEditorTabs.css:150-189, 316-319). */
  .title {
    position: relative;
    flex-shrink: 0;
    display: flex;
    background: var(--tabs-strip);
  }
  /* (the seam is under the tabs: the active tab covers it) */
  .title::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 1px;
    background: var(--tabs-border);
    pointer-events: none;
    z-index: 0;
  }
  .tabs-scroller {
    position: relative;
    z-index: 1;
    padding-bottom: 1px; /* (the seam's row: inside the scroller, so the active tab's fill reaches it unclipped) */
    flex: 1;
    min-width: 0;
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none; /* (VS Code's 3 px overlay scrollbar comes with the scrollbar part) */
  }
  .tabs-container {
    display: flex;
    width: max-content;
  }
  /* A tab (tabs.css:78-97, multieditortabscontrol.css:370). */
  .tab {
    position: relative;
    flex: 0 0 auto;
    min-height: 31px;
    display: flex;
    align-items: center;
    padding: 0 8px;
    line-height: 24px;
    font-size: 13px;
    font-weight: 400;
    color: var(--tab-fg);
    cursor: pointer;
    white-space: nowrap;
  }
  .tab.has-icon {
    padding-left: 6px;
  }
  .tab:last-child {
    margin-right: 8px; /* (room for the right shoulder) */
  }
  .tab.active,
  .tab:hover {
    color: var(--tab-active-fg);
  }
  .tab:focus-visible {
    outline: none;
  }
  .tab:focus-visible > .tab-fill {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .icon,
  .label {
    position: relative;
    z-index: 2; /* (above the fill) */
  }
  .icon {
    font-size: 16px;
    padding-right: 6px;
    color: var(--fg-icon);
  }
  .label.italic {
    font-style: italic;
    padding-right: 1px;
  }
  /* The fill: a 24 px pill inset in the row, the strip's colour at rest (connectedEditorTabs.css:238-259). */
  .tab-fill {
    position: absolute;
    inset: 3.5px 2px;
    border-radius: var(--radius-s);
    background: var(--tabs-strip);
    pointer-events: none;
  }
  .tab:not(.active):hover > .tab-fill {
    inset: 0 2px -1px;
    background: var(--tab-hover-bg);
  }
  /* The active tab: the editor's colour from 1 px above to 1 px below the row, 7 px top corners
     (connectedEditorTabs.css:357-370), its outline (437-452) and shoulders (404-435). */
  .tab.active > .tab-fill {
    z-index: 1;
    inset: -1px 0 -1px 0; /* (from 1 px above the row, as VS Code: the strip clips that row, so the outline's top line never shows and the tab starts right under the card's edge) */
    background: var(--editor-bg);
    border: 1px solid transparent;
    border-bottom-width: 0;
    border-radius: 7px 7px 0 0;
  }
  .tab-connected-edge {
    display: none;
  }
  .tab.active > .tab-connected-edge {
    display: block;
    position: absolute;
    z-index: 1;
    inset: -1px 0 -1px 0;
    border: 1px solid var(--tabs-border);
    border-bottom: 0;
    border-radius: 7px 7px 0 0;
    clip-path: inset(0 0 7px);
    pointer-events: none;
  }
  .tab.active > .tab-fill::before,
  .tab.active > .tab-fill::after {
    content: '';
    position: absolute;
    bottom: 0;
    width: 7px;
    height: 7px;
    border-bottom: 1px solid var(--tabs-border);
    clip-path: inset(0);
    pointer-events: none;
  }
  .tab.active > .tab-fill::before {
    right: 100%;
    border-right: 1px solid var(--tabs-border);
    border-bottom-right-radius: 7px;
    box-shadow: 3.5px 3.5px 0 3.5px var(--editor-bg);
  }
  .tab.active > .tab-fill::after {
    left: 100%;
    border-left: 1px solid var(--tabs-border);
    border-bottom-left-radius: 7px;
    box-shadow: -3.5px 3.5px 0 3.5px var(--editor-bg);
  }
  .tab.active:first-child > .tab-fill::before {
    content: none;
  }
  .tab.active:first-child > .tab-fill,
  .tab.active:first-child > .tab-connected-edge {
    border-top-left-radius: 0;
    border-left-width: 0;
  }
  /* Dividers between two inactive tabs (multieditortabscontrol.css:130-141). */
  .tab-divider {
    display: none;
    position: absolute;
    top: 50%;
    left: 0;
    width: 1px;
    height: 16px;
    transform: translateY(-50%);
    background: var(--tab-divider);
  }
  .tab:not(.active) + .tab:not(.active) > .tab-divider {
    display: block;
  }
  .tab:not(.active) + .tab:not(.active):hover > .tab-divider,
  .tab:not(.active):hover + .tab:not(.active) > .tab-divider {
    display: none;
  }
  /* The close button: an overlay 4.5 px from the right; room is kept for it on the active, hovered and focused tab
     (connectedEditorTabs.css:521-600, multieditortabscontrol.css:493-499). */
  .tab.active,
  .tab:hover,
  .tab:focus-within {
    padding-right: 30.5px;
  }
  .tab-actions {
    position: absolute;
    z-index: 2;
    right: 4.5px;
    top: 0;
    bottom: 0;
    width: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .tab:not(.active):not(:hover):not(:focus-within) .tab-actions {
    opacity: 0;
    pointer-events: none;
  }
  .x {
    width: 20px;
    height: 20px;
    padding: 2px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--radius-m);
  }
  .x:hover {
    background: var(--toolbar-hover);
  }
  /* Editor actions (padding.css:86-94, multieditortabscontrol.css:563-565). */
  .editor-actions {
    position: relative;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 4px;
    margin-bottom: 1px;
  }
  .editor-actions :global(button) {
    width: 22px;
    height: 22px;
    padding: 3px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--radius-m);
  }
  .editor-actions :global(button:hover) {
    background: var(--toolbar-hover);
  }
</style>
