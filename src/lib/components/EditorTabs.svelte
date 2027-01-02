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
   * the wheel scrolls the strip sideways; the open tab alone is a Tab stop (1930). Closing the open tab opens the one used before it;
   * closing the last leaves `active` empty (VS Code's empty editor group). A tab's context menu (right-click,
   * Shift+F10) has VS Code's Close, Close Others, Close to the Right and Close All, and Keep Open on a preview
   * (editorCommands.ts; Pin and the window moves have no counterpart), and the group's Split entries (`splitMenu`), which
   * the strip's empty part has too. A preview tab's label is italic (the only mark this VS Code gives it); a double-click keeps it.
   * `pane`: a pane's view tabs (the panel's), as Modern UI's connected pane tabs draw them (connectedPaneTabs.css):
   * the same strip and cut-out, 16 px each side, inactive labels in panelTitle.inactiveForeground, no close buttons.
   */
  import Logo from './Logo.svelte';
  import Menu from './Menu.svelte';
  import { focusContent } from '#lib/focus.ts';
  import { hover } from '#lib/hover.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { navigate, toolbar } from '#lib/keys.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { tick, type Snippet } from 'svelte';
  import type { MenuEntry, Tab } from '#lib/types.ts';
  import { takesDrops, type Reaction } from '#lib/drag.svelte.ts';
  import { fitTabs, viewDrag, type ViewPart } from '#lib/viewdrag.svelte.ts';

  let {
    tabs = $bindable(),
    active = $bindable(),
    used = $bindable([]),
    actions,
    pane = false,
    keyOf = () => undefined,
    dropPart,
    group,
    dropping = false,
    tabActions,
    onnew,
    splitMenu,
    canClose,
    onclosed,
    onempty,
  }: {
    tabs: Tab[];
    active: string;
    /** Most recently used first, for which tab opens when the open one closes. */
    used?: string[];
    /** Buttons at the strip's right end (VS Code's editor actions). */
    actions?: Snippet;
    /** A pane's view tabs (the panel's): no close buttons, VS Code's pane tab padding and colours. */
    pane?: boolean;
    /** A command's keys in force, for the context menu (lib/commands.ts shownKey). */
    keyOf?: (command: string) => string | undefined;
    /** Its tabs drag (lib/viewdrag): a pane's views to the other pane or along the strip ('panel', 'secondary'), the
     *  editor's along the strip ('editor'). */
    dropPart?: ViewPart;
    /** The group of tabs they are, which its strip's empty end drags whole. */
    group?: number;
    /** A view is dragged over the part while it has none: the strip takes the drop background. */
    dropping?: boolean;
    /** What a tab's content offers in its menu, after the Close group (where VS Code puts a file's Copy Path and
     *  Reveal in File Explorer): a profile tab's game. */
    tabActions?: (id: string) => MenuEntry[];
    /** Splitting the group with a tab, at the end of its menu; with the one shown, where no tab is (null). */
    splitMenu?: (id: string | null) => MenuEntry[];
    /** Before tabs close: whether they may (a tab with unsaved changes asks first, as VS Code's editors do). */
    canClose?: (ids: string[]) => Promise<boolean>;
    /** Tabs were closed, each with its place (for Reopen Closed Editor). */
    onclosed?: (closed: { tab: Tab; at: number }[]) => void;
    /** The last one was closed. */
    onempty?: () => void;
    /** The + after the tabs: a new tab (Stroma's own; VS Code opens one on a double-click there). None while there
     *  is one. */
    onnew?: () => void;
  } = $props();

  /** Where a dragged view would land on this strip (compositeBarActions.ts: the line on a tab's near edge). */
  const over = $derived.by(() => {
    const { view, over } = viewDrag;
    return dropPart && view !== null && over?.part === dropPart && over.group === group && !viewDrag.overlay
      ? over
      : null;
  });
  /** A press on the strip itself drags the group (multiEditorTabsControl.ts: "{0} (+{1})"). */
  function pressStrip(e: PointerEvent) {
    const open = tabs.find((t) => t.id === active);
    const on = e.target instanceof Element && !e.target.closest('.tab, .overlay-scrollbar');
    if (!open || group === undefined || !on) return;
    const more = tabs.length > 1 ? ` (+${tabs.length - 1})` : '';
    viewDrag.press(e, { kind: 'group', id: '', group }, open.label + more, 'editor');
  }
  function dropEdge(id: string, i: number): 'before' | 'after' | null {
    if (!over) return null;
    if (!over.target) return i === shown.length - 1 ? 'after' : null;
    return over.target === id ? (over.before ? 'before' : 'after') : null;
  }

  $effect(() => {
    if (active && used[0] !== active) used = [active, ...used.filter((id) => id !== active)];
  });

  /** Opens a tab and, unless `keepFocus`, moves the focus into what it shows (lib/focus.ts; a pane's view: its first
   *  focusable part). */
  async function open(id: string, keepFocus = false) {
    active = id;
    if (keepFocus) return;
    await tick();
    if (pane) strip?.parentElement?.querySelector<HTMLElement>(':scope > :not(.title) [tabindex="0"]')?.focus();
    else focusContent();
  }

  /** Closes these tabs; if the open one goes, `next` opens (else the one used before it). */
  async function closeTabs(ids: string[], next?: string) {
    if (canClose && !(await canClose(ids))) return;
    onclosed?.(tabs.flatMap((tab, at) => (ids.includes(tab.id) ? [{ tab, at }] : [])));
    tabs = tabs.filter((t) => !ids.includes(t.id));
    used = used.filter((u) => !ids.includes(u));
    if (ids.includes(active)) active = next ?? used.find((u) => tabs.some((t) => t.id === u)) ?? tabs[0]?.id ?? '';
    if (!tabs.length) onempty?.();
  }
  const close = (id: string) => void closeTabs([id]);

  /** Keeps a preview tab open: it is no longer replaced by the next preview (workbench.action.keepEditor). */
  function keep(id: string) {
    if (tabs.some((t) => t.id === id && t.preview))
      tabs = tabs.map((t) => (t.id === id ? { ...t, preview: false } : t));
  }

  /** Close Editor (Ctrl+F4), the window's command. */
  export const closeActive = () => active && close(active);
  const closeAll = () => void closeTabs(tabs.map((t) => t.id));

  /** The tabs, the one shown last first, those not shown yet at the end (Ctrl+Tab). */
  export const recent = (): Tab[] => {
    const shown = used.flatMap((id) => tabs.find((t) => t.id === id) ?? []);
    return [...shown, ...tabs.filter((t) => !shown.includes(t))];
  };
  /** Opens the tab at place `i`. */
  export const openAt = (i: number) => tabs[i] && void open(tabs[i].id);

  /** A tab's context menu (VS Code's: the group's tab menu, editorCommands.ts). */
  function tabMenu(target: Element): MenuEntry[] | null {
    if (pane) return null;
    const id = (target.closest('.tab') as HTMLElement | null)?.dataset.id;
    const at = tabs.findIndex((t) => t.id === id);
    if (!id || at < 0) return splitMenu?.(null) ?? null;
    const others = tabs.filter((t) => t.id !== id).map((t) => t.id);
    const right = tabs.slice(at + 1).map((t) => t.id);
    const entries: MenuEntry[] = [
      { label: 'Close', keybinding: keyOf('close-editor'), run: () => close(id) },
      { label: 'Close Others', disabled: !others.length, run: () => void closeTabs(others, id) },
      { label: 'Close to the Right', disabled: !right.length, run: () => void closeTabs(right, id) },
      { label: 'Close All', keybinding: keyOf('close-group-editors'), run: closeAll },
    ];
    const own = tabActions?.(id) ?? [];
    if (own.length) entries.push('separator', ...own);
    // (VS Code's next group: Keep Open on a preview, then Pin, which has no counterpart)
    if (tabs[at].preview)
      entries.push('separator', { label: 'Keep Open', keybinding: keyOf('keep-editor'), run: () => keep(id) });
    const splits = splitMenu?.(id) ?? [];
    if (splits.length) entries.push('separator', ...splits);
    return entries;
  }

  /** What a tab's tooltip says; a pane's says only what has more to say than its label. */
  const tabTip = (t: Tab) => t.title ?? (pane ? '' : [t.label, t.description, t.locked].filter(Boolean).join(' · '));
  const closeTip = $derived.by(() => {
    const key = keyOf('close-editor');
    return key ? `Close (${key})` : 'Close';
  });

  function mousedown(e: MouseEvent, id: string) {
    if (e.button === 1) e.preventDefault(); // (no autoscroll from the middle button)
    if (e.button !== 0 || (e.target instanceof Element && e.target.closest('.tab-actions'))) return;
    e.preventDefault(); // (the tab never takes focus from the pointer)
    pressed = id !== active;
    open(id);
  }

  function keydown(e: KeyboardEvent, i: number) {
    const opens = e.key === 'Enter' || e.key === ' ';
    const to = opens ? i : navigate(e.key, i, shown.length, { orientation: 'both', wrap: false });
    if (to === null) return;
    e.preventDefault();
    open(shown[to].id, !opens);
    if (!opens) scroller?.querySelectorAll<HTMLElement>('.tab')[to]?.focus();
  }

  /* A pane's tabs that don't fit fold into "Additional Views" (compositeBar.ts updateCompositeSwitcher): the room is
     the title less 16 px, the secondary side bar's 1 px border and the toolbars - each item and 4 px, then 8 - and at
     least 50 (paneCompositePart.ts layoutCompositeBar, getToolbarWidth); the "..." item takes 44 in the panel, 40 in
     the secondary side bar. A tab's width is kept from when it last showed, as VS Code's compositeSizeInBar. */
  const sizes = new Map<string, number>();
  let folded = $state<string[]>([]);
  const shown = $derived(folded.length ? tabs.filter((t) => !folded.includes(t.id)) : tabs);
  let actionsBox = $state<HTMLElement>();
  /** The toolbars' items, through `display: contents` wrappers; one that shrinks counts at its full width. */
  function toolbarWidth(box: Element): number {
    return [...box.children].reduce((w, el) => {
      if (!(el instanceof HTMLElement)) return w;
      const cs = getComputedStyle(el);
      if (cs.display === 'contents') return w + toolbarWidth(el) - 8;
      const width = el.classList.contains('shrinks') ? parseFloat(cs.flexBasis) || el.offsetWidth : el.offsetWidth;
      return width ? w + width + 4 : w;
    }, 8);
  }
  function fit() {
    if (!pane || !dropPart || !strip || !scroller) return;
    for (const el of scroller.querySelectorAll<HTMLElement>('.tab[data-id]')) sizes.set(el.dataset.id!, el.offsetWidth);
    const border = dropPart === 'secondary' ? 1 : 0;
    const limit = Math.max(50, strip.clientWidth - 16 - border - (actionsBox ? toolbarWidth(actionsBox) : 0));
    const ids = tabs.map((t) => t.id);
    const show = fitTabs(ids, active, (id) => sizes.get(id) ?? 0, limit, dropPart === 'secondary' ? 40 : 44);
    const next = ids.filter((id) => !show.includes(id));
    if (next.join('\n') !== folded.join('\n')) folded = next;
  }
  $effect(() => {
    if (!pane || !dropPart || !strip) return;
    void [tabs, active];
    const watch = new ResizeObserver(() => fit());
    watch.observe(strip);
    tick().then(fit);
    return () => watch.disconnect();
  });
  /** The "..." item's menu: the folded views, the open one checked (CompositeOverflowActivityActionViewItem). */
  let moreMenu = $state<{ x: number; y: number; keyboard: boolean } | null>(null);
  function openMore(e: MouseEvent) {
    if (moreMenu) {
      moreMenu = null;
      return;
    }
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    moreMenu = { x: r.left, y: r.bottom, keyboard: e.detail === 0 };
  }

  // The open tab is brought into view, the strip moving as little as needed, when another opens or the strip's width
  // changes; not for a click on a half visible one, which would move from under the pointer
  // (multiEditorTabsControl.ts:2590-2660, blockRevealActiveTabOnce).
  let pressed = false;
  $effect(() => {
    if (pane || !scroller) return;
    void tabs.length;
    const id = active;
    const byPress = pressed;
    pressed = false;
    const show = () =>
      scroller
        ?.querySelector(`.tab[data-id="${CSS.escape(id)}"]`)
        ?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    if (!byPress) void tick().then(show);
    let width = scroller.clientWidth;
    const watch = new ResizeObserver(() => {
      if (scroller && scroller.clientWidth !== width) {
        width = scroller.clientWidth;
        show();
      }
    });
    watch.observe(scroller);
    return () => watch.disconnect();
  });

  // The wheel scrolls the strip sideways (scrollYToX).
  let scroller = $state<HTMLElement>();
  let strip = $state<HTMLElement>();
  function wheel(e: WheelEvent) {
    if (!scroller || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
    scroller.scrollLeft += e.deltaY;
    e.preventDefault();
  }

  /** A tab opens when something dragged rests on it (multiEditorTabsControl.ts DRAG_OVER_OPEN_TAB_THRESHOLD). */
  const opensRested = (id: string): Reaction | null =>
    id === active ? null : { accept: false, open: { key: id, after: 1500, run: () => (active = id) } };
</script>

<div class={['title', { pane, dropping }]} bind:this={strip}>
  <div
    data-view-part={dropPart}
    class="tabs-scroller"
    role="presentation"
    bind:this={scroller}
    onwheel={wheel}
    onpointerdown={pressStrip}
    {@attach scrollbar({ horizontal: true, size: 3, top: true, shadow: false })}
    {@attach contextmenu(tabMenu)}
  >
    <div class="tabs-container">
      <!-- (New Tab, beside them in the strip, is a button and no tab) -->
      <div class="tablist" role="tablist" aria-label={pane ? 'Active View Switcher' : 'Open editors'}>
        {#each shown as t, i (t.id)}
          <div
            class={['tab', { active: t.id === active, 'has-icon': !!t.icon || t.logo, pane, dirty: t.dirty }]}
            role="tab"
            data-id={t.id}
            data-view-id={dropPart ? t.id : undefined}
            onpointerdown={(e) =>
              dropPart && viewDrag.press(e, { kind: 'container', id: t.id, group }, e.currentTarget, dropPart)}
            tabindex={t.id === active || (!active && i === 0) ? 0 : -1}
            aria-selected={t.id === active}
            aria-label={[t.label, t.description, t.locked].filter(Boolean).join(', ')}
            onmousedown={(e) => mousedown(e, t.id)}
            onauxclick={(e) => e.button === 1 && !pane && close(t.id)}
            ondblclick={(e) =>
              !pane && !(e.target instanceof Element && e.target.closest('.tab-actions')) && keep(t.id)}
            onkeydown={(e) => keydown(e, i)}
            {@attach takesDrops({ over: () => opensRested(t.id), drop: () => {} })}
            {@attach hover({ text: tabTip(t) })}
          >
            {#if dropEdge(t.id, i)}<span class={[`drop-line ${dropEdge(t.id, i)}`, { first: i === 0 }]} data-drop-line
              ></span>{/if}
            <span class="tab-fill"></span>
            <span class="tab-connected-edge"></span>
            <span class="tab-divider"></span>
            {#if t.logo}<span class="icon logo"><Logo /></span>
            {:else if t.icon}<span class="icon codicon codicon-{t.icon}"></span>{/if}
            <span class={['label', { preview: t.preview }]}>{t.label}</span>
            {#if t.description}<span class="label-description">{t.description}</span>{/if}
            {#if t.locked}<span class="codicon codicon-lock-small lock" aria-hidden="true"></span>{/if}
            {#if !pane}
              <span class="tab-actions">
                <button
                  class="icon-button small"
                  tabindex="-1"
                  aria-label="Close {t.label}"
                  {@attach hover({ text: closeTip })}
                  onclick={() => close(t.id)}
                >
                  <span class="codicon codicon-close-small"></span><!-- (CloseEditorTabAction uses closeSmall) -->
                  {#if t.dirty}<span class="codicon codicon-circle-filled"></span>{/if}
                </button>
              </span>
            {/if}
          </div>
        {/each}
        {#if folded.length}
          <div
            class="tab pane more"
            role="tab"
            tabindex="-1"
            aria-selected="false"
            aria-label="Additional Views"
            aria-haspopup="menu"
            {@attach hover({ text: 'Additional Views' })}
            onclick={openMore}
            onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), openMore(e as never))}
          >
            <span class="tab-fill"></span>
            <span class="icon codicon codicon-more"></span>
          </div>
        {/if}
      </div>
      {#if onnew}
        {const keys = $derived(keyOf('new-tab'))}
        <button
          class="tab new has-icon"
          aria-label="New Tab"
          {@attach hover({ text: `New Tab${keys ? ` (${keys})` : ''}` })}
          onmousedown={(e) => e.preventDefault()}
          onclick={onnew}
        >
          <span class="tab-fill"></span><span class="tab-divider"></span><span class="icon codicon codicon-add"
          ></span><span class="label">New Tab</span>
        </button>
      {/if}
    </div>
  </div>
  <!-- (the editor's actions are one toolbar; the panel's strip holds its views' and its own toolbars) -->
  {#if actions && pane}<div class="editor-actions" bind:this={actionsBox}>{@render actions()}</div>
  {:else if actions}<div class="editor-actions" {@attach toolbar({ label: 'Editor actions' })}>
      {@render actions()}
    </div>{/if}
</div>

{#if moreMenu}
  <Menu
    entries={folded.map((id) => ({
      label: tabs.find((t) => t.id === id)?.label ?? id,
      checked: id === active,
      run: () => open(id),
    }))}
    x={moreMenu.x}
    y={moreMenu.y}
    selectFirst={moreMenu.keyboard}
    onclose={() => (moreMenu = null)}
  />
{/if}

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
  .tablist {
    display: contents;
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
  .tablist:last-child > .tab:last-child > .drop-line.after {
    right: 0;
  }
  /* An editor tab's (multieditortabscontrol.css:600-625, Modern UI tabs.css:837-845; measured live): the tab's full
     height in tab.dragAndDropBorder; between two tabs 3 px left of the next one's edge, inside the first, past the
     last. */
  .tab:not(.pane) > .drop-line {
    top: 0;
    height: 100%;
    transform: none;
    background: var(--tab-drop-border);
  }
  .tab:not(.pane) > .drop-line.before {
    left: -3px;
  }
  .tab:not(.pane) > .drop-line.before.first {
    left: 0;
  }
  .tab:not(.pane) > .drop-line.after {
    right: 1px;
  }
  .tablist:last-child > .tab:not(.pane):last-child > .drop-line.after {
    right: -2px;
  }
  .title.dropping {
    background: var(--editor-drop);
  }
  /* A pane's view tab (connectedPaneTabs.css: padding-inline spacing-size160; measured live 1.150) */
  .tab.pane {
    padding: 0 16px;
    color: var(--pane-tab-fg);
  }
  .tablist:last-child > .tab:last-child,
  .tab.new {
    margin-right: 8px; /* (room for the right shoulder) */
  }
  /* "Additional Views" (paneCompositePart.css .action-item.icon, measured live 1.146): 28 x 32, the 16 px glyph in
     icon.foreground, on hover the foreground and a 24 x 24 pill (activeItemIndicator in modernTab.hoverBackground). */
  .tab.more {
    padding: 0 6px;
    margin-right: 0;
    color: var(--fg-icon);
  }
  .tab.more:hover {
    color: var(--fg);
  }
  .tab.more > .icon {
    padding: 0;
    color: inherit;
  }
  .tab.more:not(.active):hover > .tab-fill {
    inset: 4px 2px auto;
    height: 24px;
    border-radius: var(--radius-s);
    background: var(--pill-hover-bg);
  }
  /* New Tab: the row's last tab, an inactive one in all it shows; without a close button it needs no room for one. */
  .tab.new {
    padding-right: 10px;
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
  .label,
  .label-description,
  .lock {
    position: relative;
    z-index: 2; /* (above the fill: the active tab's covers what isn't) */
  }
  /* (a view tab is 31 px over the seam's row; its label centres on the whole 32 px title, as VS Code's: measured
     live 1.150) */
  .tab.pane > .label {
    margin-top: 1px;
  }
  .lock {
    flex: none;
    margin-left: 4px;
  }
  .label.preview {
    font-style: italic;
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
  .tab:not(.active):not(:hover):not(:focus-within):not(.dirty) .tab-actions {
    opacity: 0;
    pointer-events: none;
  }
  /* A tab with unsaved changes: a dot where its close button is, the button while the pointer is on it
     (multieditortabscontrol.css, `.dirty > .tab-actions .action-label:not(:hover)::before`). */
  .tab.dirty .icon-button:not(:hover) .codicon-close-small,
  .tab.dirty .icon-button:hover .codicon-circle-filled {
    display: none;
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
    margin-bottom: 0; /* (centred on the whole 32 px title, as VS Code's: measured live 1.150) */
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
