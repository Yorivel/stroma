<script lang="ts">
  /*
   * VS Code's editor tabs in Modern UI's connected style (workbench/browser/parts/editor/multiEditorTabsControl.ts,
   * media/multieditortabscontrol.css, contrib/modernUI/.../tabs.css + connectedEditorTabs.css). The active tab is cut
   * out of the strip in the editor's colour, 1 px past the row at top and bottom, with 7 px top corners and concave
   * 7 px shoulders where it meets the editor (none at the strip's left edge, where the card's corner rounds it).
   * Inactive tabs show a 4 px pill on hover and a divider between two of them. Each tab paints on its own layers
   * (fill, edge, divider) so its box stays the full row for the pointer.
   * Behaviour (multiEditorTabsControl.ts): a tab opens on mouse-down and focus goes to the editor (1087-1130), as it
   * does on Enter / Space; middle-click closes; Left / Right / Home / End open the next tab and keep focus on the strip;
   * the wheel scrolls the strip sideways. Closing the open tab opens the one used before it;
   * closing the last leaves `active` empty (VS Code's empty editor group). A tab's context menu (right-click,
   * Shift+F10) has VS Code's Close, Close Others, Close to the Right and Close All (editorCommands.ts; Close Saved,
   * Keep Open, Pin, Split and the window moves have no counterpart: every tab is saved and the window is one).
   * `pane`: a pane's view tabs (the panel's), as Modern UI's connected pane tabs draw them (connectedPaneTabs.css):
   * the same strip and cut-out, 16 px each side, inactive labels in panelTitle.inactiveForeground, no close buttons.
   */
  import Logo from './Logo.svelte';
  import { contextmenu } from '$lib/contextmenu.svelte';
  import { navigate, toolbar } from '$lib/keys';
  import { scrollbar } from '$lib/scrollbar';
  import { tick, type Snippet } from 'svelte';
  import type { MenuEntry, Tab } from '$lib/types';
  import { viewDrag, type ViewPart } from '$lib/viewdrag.svelte';

  let {
    tabs = $bindable(),
    active = $bindable(),
    actions,
    pane = false,
    keyOf = () => undefined,
    dropPart,
    dropping = false,
  }: {
    tabs: Tab[];
    active: string;
    /** Buttons at the strip's right end (VS Code's editor actions). */
    actions?: Snippet;
    /** A pane's view tabs (the panel's): no close buttons, VS Code's pane tab padding and colours. */
    pane?: boolean;
    /** A command's keys in force, for the context menu (lib/commands.ts shownKey). */
    keyOf?: (command: string) => string | undefined;
    /** A pane's part: its tabs drag views to the other part or along the strip, which takes them (lib/viewdrag). */
    dropPart?: ViewPart;
    /** A view is dragged over the part while it has none: the strip takes the drop background. */
    dropping?: boolean;
  } = $props();

  /** Where a dragged view would land on this strip (compositeBarActions.ts: the line on a tab's near edge). */
  const over = $derived(dropPart && viewDrag.view && viewDrag.over?.part === dropPart ? viewDrag.over : null);
  function dropEdge(id: string, i: number): 'before' | 'after' | null {
    if (!over) return null;
    if (!over.target) return i === tabs.length - 1 ? 'after' : null;
    return over.target === id ? (over.before ? 'before' : 'after') : null;
  }

  /** Most recently used first, for which tab opens when the open one closes. */
  let used = $state<string[]>([]);
  $effect(() => {
    if (active && used[0] !== active) used = [active, ...used.filter((id) => id !== active)];
  });

  /** Opens a tab and, unless `keepFocus`, moves focus into the editor under the strip (its first focusable part). */
  async function open(id: string, keepFocus = false) {
    active = id;
    if (keepFocus) return;
    await tick();
    strip?.parentElement?.querySelector<HTMLElement>(':scope > :not(.title) [tabindex="0"]')?.focus();
  }

  /** Closes these tabs; if the open one goes, `next` opens (else the one used before it). */
  function closeTabs(ids: string[], next?: string) {
    tabs = tabs.filter((t) => !ids.includes(t.id));
    used = used.filter((u) => !ids.includes(u));
    if (ids.includes(active)) active = next ?? used.find((u) => tabs.some((t) => t.id === u)) ?? tabs[0]?.id ?? '';
  }
  const close = (id: string) => closeTabs([id]);

  /** Close Editor (Ctrl+F4) and Close All Editors (Ctrl+K Ctrl+W), the window's commands. */
  export const closeActive = () => active && close(active);
  export const closeAll = () => closeTabs(tabs.map((t) => t.id));

  /** A tab's context menu (VS Code's: the group's tab menu, editorCommands.ts). */
  function tabMenu(target: Element): MenuEntry[] | null {
    const id = (target.closest('.tab') as HTMLElement | null)?.dataset.id;
    const at = tabs.findIndex((t) => t.id === id);
    if (pane || !id || at < 0) return null;
    const others = tabs.filter((t) => t.id !== id).map((t) => t.id);
    const right = tabs.slice(at + 1).map((t) => t.id);
    return [
      { label: 'Close', keybinding: keyOf('close-editor'), run: () => close(id) },
      { label: 'Close Others', disabled: !others.length, run: () => closeTabs(others, id) },
      { label: 'Close to the Right', disabled: !right.length, run: () => closeTabs(right, id) },
      { label: 'Close All', keybinding: keyOf('close-all-editors'), run: closeAll },
    ];
  }

  function mousedown(e: MouseEvent, id: string) {
    if (e.button === 1) e.preventDefault(); // (no autoscroll from the middle button)
    if (e.button !== 0 || (e.target instanceof Element && e.target.closest('.tab-actions'))) return;
    e.preventDefault(); // (the tab never takes focus from the pointer)
    open(id);
  }

  function keydown(e: KeyboardEvent, i: number) {
    const opens = e.key === 'Enter' || e.key === ' ';
    const to = opens ? i : navigate(e.key, i, tabs.length, { orientation: 'both', wrap: false });
    if (to === null) return;
    e.preventDefault();
    open(tabs[to].id, !opens);
    if (!opens) scroller?.querySelectorAll<HTMLElement>('.tab')[to]?.focus();
  }

  // The wheel scrolls the strip sideways (scrollYToX).
  let scroller = $state<HTMLElement>();
  let strip = $state<HTMLElement>();
  function wheel(e: WheelEvent) {
    if (!scroller || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
    scroller.scrollLeft += e.deltaY;
    e.preventDefault();
  }
</script>

<div class="title" class:pane class:dropping bind:this={strip}>
  <div
    data-view-part={dropPart}
    class="tabs-scroller"
    bind:this={scroller}
    onwheel={wheel}
    use:scrollbar={{ horizontal: true, size: 3, top: true, shadow: false }}
  >
    <div
      class="tabs-container"
      role="tablist"
      aria-label={pane ? 'Active View Switcher' : 'Open editors'}
      use:contextmenu={tabMenu}
    >
      {#each tabs as t, i (t.id)}
        <div
          class="tab"
          class:active={t.id === active}
          class:has-icon={!!t.icon || t.logo}
          class:pane
          role="tab"
          data-id={t.id}
          data-view-id={dropPart ? t.id : undefined}
          onpointerdown={(e) => dropPart && viewDrag.press(e, t.id, e.currentTarget)}
          tabindex={!pane || t.id === active ? 0 : -1}
          aria-selected={t.id === active}
          onmousedown={(e) => mousedown(e, t.id)}
          onauxclick={(e) => e.button === 1 && !pane && close(t.id)}
          onkeydown={(e) => keydown(e, i)}
        >
          {#if dropEdge(t.id, i)}<span class="drop-line {dropEdge(t.id, i)}" class:first={i === 0} data-drop-line
            ></span>{/if}
          <span class="tab-fill"></span>
          <span class="tab-connected-edge"></span>
          <span class="tab-divider"></span>
          {#if t.logo}<span class="icon logo"><Logo /></span>
          {:else if t.icon}<span class="icon codicon codicon-{t.icon}"></span>{/if}
          <span class="label">{t.label}</span>
          {#if !pane}
            <span class="tab-actions">
              <button class="icon-button small" aria-label="Close {t.label}" onclick={() => close(t.id)}>
                <span class="codicon codicon-close-small"></span><!-- (CloseEditorTabAction uses closeSmall) -->
              </button>
            </span>
          {/if}
        </div>
      {/each}
    </div>
  </div>
  <!-- (the editor's actions are one toolbar; the panel's strip holds its views' and its own toolbars) -->
  {#if actions && pane}<div class="editor-actions">{@render actions()}</div>
  {:else if actions}<div class="editor-actions" use:toolbar={{ label: 'Editor actions' }}>{@render actions()}</div>{/if}
</div>

<style>
  /* The strip: 31 px rows over a 1 px seam (connectedEditorTabs.css:150-189, 316-319). */
  .title {
    position: relative;
    flex-shrink: 0;
    display: flex;
    background: var(--tabs-strip);
  }
  /* A pane's strip: the seam, outline and shoulders in the panel's border colour, the cut-out in its background
     (connectedPaneTabs.css: --modern-ui-connected-tab-border / -surface for .part.panel). */
  .title.pane {
    min-height: 32px; /* (the part's title height, kept with no views: measured live, 1.146) */
    --tabs-border: var(--pane-tabs-border);
    --editor-bg: var(--panel-bg);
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
    padding: 0 30.5px 0 8px; /* (the close button's room, kept on every tab so hovering never changes the width) */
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
  /* A dragged view's landing line (paneCompositePart.css:116-185, measured live): 2 x 24 in the active title's
     colour, centred down the tab, on its near edge: 1 px over the edge between tabs, inside it at the strip's ends. */
  .drop-line {
    position: absolute;
    z-index: 3;
    top: 50%;
    width: 2px;
    height: 24px;
    transform: translateY(-50%);
    background: var(--pane-tab-active-fg);
    pointer-events: none;
  }
  .drop-line.before {
    left: -1px;
  }
  .drop-line.before.first {
    left: 0;
  }
  .drop-line.after {
    right: -1px;
  }
  .tab:last-child > .drop-line.after {
    right: 0;
  }
  .title.dropping {
    background: var(--editor-drop);
  }
  /* A pane's view tab (connectedPaneTabs.css: padding-inline spacing-size160; measured live 1.150) */
  .tab.pane {
    padding: 0 16px;
    color: var(--pane-tab-fg);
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
  .icon.logo {
    display: inline-flex;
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
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) .tab:not(.active):hover > .tab-fill {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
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
  /* The close button: an overlay 4.5 px from the right, shown on the active, hovered and focused tab; its room is kept
     on every tab (connectedEditorTabs.css:521-600, 556-558; multieditortabscontrol.css:493-499). */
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
  /* Editor actions (padding.css:86-94, multieditortabscontrol.css:563-565). */
  /* A pane's strip short of room (measured live with Output in the secondary side bar): the actions give way first
     (only what can shrink, `.shrinks`: the channel picker; buttons keep their size), then the tabs, which keep their own width till then. */
  .title.pane .tabs-scroller {
    flex: 0 1 auto;
  }
  .title.pane .editor-actions {
    flex: 1 1 0; /* (what the tabs leave, but never under its buttons' width) */
    justify-content: flex-end;
  }
  .title.pane .editor-actions :global(.shrinks) {
    flex-shrink: 1;
    min-width: 31px; /* (its chevron: the compact picker's 8 + 23 px padding) */
  }
  .editor-actions {
    position: relative;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 4px;
    margin-bottom: 1px;
    color: var(--fg-icon); /* (icon.foreground: checked live) */
  }
</style>
