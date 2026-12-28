<script lang="ts">
  /*
   * VS Code's menu (base/browser/ui/menu/menu.ts getMenuWidgetCSS, menu colours from dark_vs.json, Modern UI's frosted
   * glass; checked against VS Code 1.146's File menu): frosted glass with a 1 px border and 8 px corners, 4 px above
   * and below the items; items 24 px, 4 px in from the sides with 6 px corners, the label 2 em in, the shortcut on the
   * right at 70 % (its column there, empty, in every row: the menu's width counts it); the hovered or keyboard-focused item in the list's hover colour; separators 1 px with 5 px around
   * them. It opens with VS Code's scale-in (250 ms).
   * Behaviour (menu.ts, checked live): items show the hand and disabled ones the arrow (menu.ts:1187-1196; the menu
   * bar's titles keep the arrow); the pointer highlights an item and leaving the menu removes the highlight; an
   * item runs when the button is released over it (press on a menu title, move, release: as in any Windows menu);
   * Up / Down move (from nothing highlighted, Down starts at the first item and Up at the last), Home / End, Enter /
   * Space run, Escape cancels (`oncancel`: the menu bar keeps the focus on its title; `passEscape`: it goes on to the
   * modal), Left / Right go to the menu beside it. A press outside it (except on what `keep` names: the menu bar's
   * titles) or the window losing focus closes it. Opened by keyboard, the first item starts highlighted (`selectFirst`).
   * Submenus (menu.ts SubmenuMenuActionViewItem): the arrow at the right; hovering opens one after 250 ms, a click,
   * Right or Enter at once (Right / Enter with its first item highlighted); Left or Escape closes it back to its item,
   * and the focus staying out of it for 750 ms closes it too. It opens beside its row (the item and its 4 px margins:
   * at the menu's inner edge), its top 4 px above the item's (the menu's padding), on the left and bottom-aligned when
   * it doesn't fit (calculateSubmenuMenuLayout; measured live).
   */
  import { untrack } from 'svelte';
  import Self from './Menu.svelte';
  import { holdFocus } from '#lib/focus.ts';
  import { rove } from '#lib/keys.ts';
  import type { MenuEntry } from '#lib/types.ts';

  let {
    entries,
    x,
    y,
    onclose,
    oncancel,
    onside,
    selectFirst = false,
    atPointer = false,
    alignRight = false,
    alignBottom = false,
    above,
    keep,
    menubar = false,
    passEscape = false,
    beside,
    leftward = false,
    element = $bindable(),
    tree = `menu-${Math.random().toString(36).slice(2)}`,
  }: {
    entries: MenuEntry[];
    /** Where its top left corner goes. */
    x: number;
    y: number;
    onclose: () => void;
    /** Escape pressed (closes it too); defaults to `onclose`. */
    oncancel?: () => void;
    /** Left / Right pressed: open the menu beside this one. */
    onside?: (direction: -1 | 1) => void;
    /** Highlight the first item when it opens (opened from the keyboard). */
    selectFirst?: boolean;
    /** Opened by a right-click at (x, y): as VS Code's context menus, anchored to a 2 px box at the pointer, below and
     *  right of it, flipping above / left of it when it doesn't fit (contextview.ts layout2d; measured live). */
    atPointer?: boolean;
    /** `x` is its right edge, not its left (a drop-down under a button at the right end: the Settings editor's
     *  filter, measured live). */
    alignRight?: boolean;
    /** `y` is its bottom edge, not its top (the activity bar's Manage menu, beside the gear: measured live). */
    alignBottom?: boolean;
    /** A drop-down under a button: the button's top edge. When the menu doesn't fit under `y`, it goes above this
     *  instead (contextview.ts: below the anchor, else above it). */
    above?: number;
    /** A press inside this element doesn't close it (the menu bar handles its own titles). */
    keep?: HTMLElement;
    /** The menu and its open submenus, at any depth, share it: a press in any of them is inside. */
    tree?: string;
    /** A menu bar's drop-down: no shadow (VS Code builds those outside a context view, menubar.ts:1021; only context
     *  menus get one, menu.ts:1376-1381). */
    menubar?: boolean;
    /** Escape closes it and goes on to what's under it: in VS Code's modal editor a menu's Escape closes the modal
     *  too (the Settings editor's gear and filter menus, checked live in 1.150). */
    passEscape?: boolean;
    /** A submenu: the item it opens from (its box, widened by the menu's padding); `x` and `y` aren't used. */
    beside?: { left: number; right: number; top: number; bottom: number };
    /** The submenu it opens from went to the left: it goes on that way where it fits, and doesn't cover the menus before
     *  it (Windows' menus; VS Code's cover them). */
    leftward?: boolean;
    /** Its element (a parent menu keeps presses in its submenu from closing it). */
    element?: HTMLElement;
  } = $props();

  /** Gives the focus back to what had it, however the menu closes (contextMenuHandler.ts focusToReturn). A submenu's goes
   *  to its item, and the menu bar gives back its own. */
  const giveBack = untrack(() => beside || menubar) ? null : holdFocus();
  function close(by = onclose) {
    const own = document.activeElement?.closest(`[data-menu-tree="${tree}"]`); // (or its submenu)
    by();
    giveBack?.(own);
  }

  /** VS Code's submenu timings: hovering opens one after this long, the focus leaving closes it after that long. */
  const SUBMENU_SHOW_MS = 250;
  const SUBMENU_HIDE_MS = 750;
  /** The menu's padding above its first item (`.monaco-menu`): a submenu's top goes this far above its item's. Also
   *  the items' side margins: a submenu's row (VS Code's action item) is this much wider than the item on each side. */
  const PADDING = 4;

  /** The open submenu: its entry, its item and whether its first item starts highlighted. */
  let sub = $state<{ index: number; entries: MenuEntry[]; item: HTMLElement; keyboard: boolean } | null>(null);
  let subElement = $state<HTMLElement>();
  let showTimer: ReturnType<typeof setTimeout> | undefined;
  let hideTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => () => {
    clearTimeout(showTimer);
    clearTimeout(hideTimer);
  });

  function openSubmenu(index: number, entries: MenuEntry[], item: HTMLElement, keyboard: boolean) {
    clearTimeout(showTimer);
    clearTimeout(hideTimer);
    if (sub?.index !== index) sub = { index, entries, item, keyboard };
  }
  /** Closes the submenu, the focus going back to its item. */
  function closeSubmenu() {
    sub?.item.focus();
    sub = null;
  }
  /** The pointer reached an item: a submenu's opens soon; another item closes an open submenu unless the focus goes
   *  back into it. */
  function enter(index: number, entry: Exclude<MenuEntry, 'separator'>, item: HTMLElement) {
    item.focus();
    clearTimeout(showTimer);
    if (entry.submenu && !entry.disabled) {
      const entries = entry.submenu;
      showTimer = setTimeout(() => openSubmenu(index, entries, item, false), SUBMENU_SHOW_MS);
    }
    if (sub && sub.index !== index) {
      clearTimeout(hideTimer);
      hideTimer = setTimeout(() => {
        if (sub && !subElement?.contains(document.activeElement) && document.activeElement !== sub.item) sub = null;
      }, SUBMENU_HIDE_MS);
    }
  }

  let menu = $state<HTMLDivElement>();
  let left = $state(0);
  let top = $state(0);
  /** Where the open animation grows from: the corner at its anchor (contextview.ts's `left` / `right`, `top` /
   *  `bottom` classes: a menu placed above grows up from its bottom edge, one placed left of its anchor from its right
   *  edge; measured live 1.150). */
  let origin = $state('left top');
  /** This submenu opened to the left. */
  let wentLeft = $state(false);

  /** The items the keyboard moves through. */
  const ITEMS = '.action-menu-item:not(:disabled)';

  // Kept inside the window, then the focus goes in: onto the menu (nothing highlighted) or its first item. (Effects
  // run once the DOM is updated, so the menu has its size for these entries.)
  $effect(() => {
    element = menu;
  });
  $effect(() => {
    void entries;
    if (!menu) return;
    // (its layout size: the open animation's scale doesn't count)
    const [w, h] = [menu.offsetWidth, menu.offsetHeight];
    const pad = atPointer ? 2 : 0; // (the pointer's anchor box)
    // (worked out apart and set once: the effect would follow its own steps, and never end between two pixels)
    let [toLeft, toTop] = [x, y];
    if (beside) {
      const [right, before] = [beside.right + w <= window.innerWidth, beside.left - w >= 0];
      wentLeft = leftward ? before || !right : !right;
      toLeft = wentLeft ? beside.left - w : beside.right;
      toTop = beside.top + h <= window.innerHeight ? beside.top : beside.bottom - h;
    } else if (alignRight) toLeft = x - w;
    else toLeft = x + pad + w <= window.innerWidth || !atPointer ? Math.min(x, window.innerWidth - w) : x + pad - w;
    if (beside) {
      // (placed above)
    } else if (alignBottom) toTop = y - h;
    else if (above !== undefined && y + h > window.innerHeight) toTop = above - h;
    else toTop = y + pad + h <= window.innerHeight || !atPointer ? Math.min(y + pad, window.innerHeight - h) : y - h;
    origin = `${alignRight || toLeft + w <= x + pad ? 'right' : 'left'} ${toTop + h <= y ? 'bottom' : 'top'}`;
    // (on whole pixels: a button's edge can lie between two, where the text is drawn a pixel off while the menu scales
    // in and jumps to its place as that ends)
    const whole = (v: number) => Math.round(v * window.devicePixelRatio) / window.devicePixelRatio;
    left = Math.max(0, whole(toLeft));
    top = Math.max(0, whole(toTop));
    if (selectFirst) menu?.querySelector<HTMLElement>(ITEMS)?.focus();
    else menu?.focus();
  });

  /** When it opened: the press that opened it (a menu button's: lib/menubutton.ts) isn't a press outside it. */
  const openedAt = performance.now();
  /** A press outside closes it (except on `keep`). */
  function pressOutside(e: PointerEvent) {
    if (e.timeStamp <= openedAt) return;
    const target = e.target;
    const inTree = target instanceof Element && target.closest(`[data-menu-tree="${tree}"]`) !== null;
    if (target instanceof Node && !inTree && !keep?.contains(target)) close();
  }

  /** The focus went elsewhere (a shortcut opened something): it closes, as VS Code's (contextMenuHandler.ts, the menu's
   *  onDidBlur). Escape wouldn't reach it any more. */
  function focusOutside(e: FocusEvent) {
    const [from, to] = [e.relatedTarget, e.target];
    const inTree = (el: EventTarget | null) =>
      el instanceof Element && el.closest(`[data-menu-tree="${tree}"]`) !== null;
    if (inTree(from) && !inTree(to) && !(to instanceof Node && keep?.contains(to))) close();
  }

  function keydown(e: KeyboardEvent) {
    if (rove(e, menu, ITEMS, { orientation: 'vertical' })) {
      e.stopPropagation();
      return;
    }
    const focused = document.activeElement;
    if (e.key === 'ArrowRight' && focused instanceof HTMLButtonElement && focused.dataset.submenu !== undefined) {
      focused.click();
    } else if (
      (e.key === 'Enter' || e.key === ' ') &&
      focused instanceof HTMLButtonElement &&
      menu?.contains(focused)
    ) {
      focused.click();
    } else if (e.key === 'Escape') {
      close(oncancel);
      if (passEscape) return;
    } else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') onside?.(e.key === 'ArrowLeft' ? -1 : 1);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function run(entry: Exclude<MenuEntry, 'separator'>, index: number, item: HTMLElement, keyboard: boolean) {
    if (entry.disabled) return;
    if (entry.submenu) return openSubmenu(index, entry.submenu, item, keyboard);
    close();
    entry.run();
  }
</script>

<!-- The window losing focus closes it too. -->
<!-- (the press outside on the document: a menu's button sees it first, on the window: lib/menubutton.ts) -->
<svelte:document onpointerdowncapture={pressOutside} onfocusin={focusOutside} />
<svelte:window onblur={() => close()} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class={['monaco-menu-container glass', { menubar, submenu: !!beside }]}
  style:transform-origin={origin}
  style:left="{left}px"
  style:top="{top}px"
  role="menu"
  tabindex="-1"
  data-menu-tree={tree}
  bind:this={menu}
  onkeydown={keydown}
  onpointerleave={() => menu?.contains(document.activeElement) && menu?.focus()}
>
  <div class="monaco-menu">
    {#each entries as entry, i}
      {#if entry === 'separator'}
        <div class="separator" role="separator"></div>
      {:else}
        <button
          class={['action-menu-item', { checked: entry.checked }]}
          role={entry.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
          aria-checked={entry.checked}
          aria-haspopup={entry.submenu ? 'true' : undefined}
          aria-expanded={entry.submenu ? sub?.index === i : undefined}
          data-submenu={entry.submenu ? '' : undefined}
          disabled={entry.disabled}
          onpointerenter={(e) => enter(i, entry, e.currentTarget)}
          onpointerleave={() => clearTimeout(showTimer)}
          onpointerdown={(e) => e.preventDefault()}
          onpointerup={(e) => e.button === 0 && run(entry, i, e.currentTarget, false)}
          onclick={(e) => e.detail === 0 && run(entry, i, e.currentTarget, true)}
        >
          <span class="menu-item-check codicon codicon-check"></span>
          <span class="action-label">{entry.label}</span>
          <span class="keybinding">
            {entry.keybinding ?? ''}
          </span><!-- (empty too: its 2 em padding is in every row's width, as in VS Code's, measured live 1.150) -->
          {#if entry.submenu}<span class="submenu-indicator codicon codicon-chevron-right" aria-hidden="true"
            ></span>{/if}
        </button>
      {/if}
    {/each}
  </div>
</div>

{#if sub}
  {const box = $derived(sub.item.getBoundingClientRect())}
  <Self
    entries={sub.entries}
    x={0}
    y={0}
    beside={{
      left: box.left - PADDING,
      right: box.right + PADDING,
      top: box.top - PADDING,
      bottom: box.bottom + PADDING,
    }}
    leftward={wentLeft}
    selectFirst={sub.keyboard}
    keep={menu}
    {tree}
    bind:element={subElement}
    onclose={() => {
      sub = null;
      close();
    }}
    oncancel={closeSubmenu}
    onside={(direction) => direction === -1 && closeSubmenu()}
  />
{/if}

<style>
  /* The container (contextview / menu.ts): frosted glass and 8 px corners; it stays still while its glass layer
     (`::before`, app.css .glass) and its content (`.monaco-menu`, which has the border and shadow-lg) scale in from the
     corner at its anchor, each on its own, as VS Code's (menu.ts 1749-1785: the container has no animation, its
     `::before` and its `.monaco-scrollable-element` have; scaling the whole card blurred its border until the end).
     A submenu shows at once (`.monaco-submenu` has no motion). */
  .monaco-menu-container {
    --glass-color: var(--menu-bg);
    position: fixed;
    z-index: 2580; /* (over a dialog) */
    min-width: 160px;
    border-radius: var(--radius-l);
    font-size: 13px;
    color: var(--fg);
  }
  .monaco-menu-container::before,
  .monaco-menu {
    transform-origin: inherit;
    animation: menu-open 250ms cubic-bezier(0.22, 1, 0.36, 1) backwards;
  }
  .monaco-menu-container.submenu::before,
  .submenu > .monaco-menu {
    animation: none;
  }
  .monaco-menu-container.menubar > .monaco-menu {
    box-shadow: none;
  }
  .monaco-menu-container:focus {
    outline: none;
  }
  @keyframes menu-open {
    from {
      transform: scale(0.97);
    }
    to {
      transform: scale(1);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .monaco-menu-container::before,
    .monaco-menu {
      animation: none;
    }
  }
  .monaco-menu {
    display: flex;
    flex-direction: column;
    padding: 4px 0;
    border: 1px solid var(--menu-border);
    border-radius: inherit;
    box-shadow: var(--shadow-lg);
  }
  /* Items. */
  .action-menu-item {
    position: relative;
    height: 24px;
    margin: 0 4px;
    display: flex;
    align-items: center;
    border-radius: var(--radius-m);
    text-align: left;
    white-space: nowrap;
  }
  /* (an item whose submenu is open stays highlighted while the focus is in the submenu: checked live) */
  .action-menu-item:focus,
  .action-menu-item[aria-expanded='true'] {
    background: var(--list-hover);
    outline: none;
  }
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) .action-menu-item:focus,
  :global(:root[data-theme$='-hc']) .action-menu-item[aria-expanded='true'] {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
  }
  .action-menu-item:focus-visible {
    outline: none;
  }
  .action-menu-item:disabled {
    color: var(--fg-disabled);
    cursor: default;
  }
  .menu-item-check {
    position: absolute;
    left: 0;
    width: 2em;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    visibility: hidden;
    font-size: inherit;
  }
  .action-menu-item.checked .menu-item-check {
    visibility: visible;
  }
  .action-label {
    flex: 1 1 auto;
    padding: 0 2em;
  }
  .keybinding {
    flex: 2 1 auto;
    padding: 0 2em;
    text-align: right;
    opacity: 0.7; /* (the menu's 13 px: measured live 1.150) */
  }
  /* A submenu's arrow (menu.ts getMenuWidgetCSS: 16 px, `padding 0 1.8em`, the glyph pulled 20 px right, at 70 %;
     40 % when disabled; measured live against the menu bar's Open Recent). */
  .submenu-indicator {
    flex: 2 1 auto;
    height: 100%;
    padding: 0 1.8em;
    display: flex;
    align-items: center;
    font-size: 16px;
    opacity: 0.7;
  }
  .submenu-indicator::before {
    margin-left: auto;
    margin-right: -20px;
  }
  .action-menu-item:disabled .submenu-indicator {
    opacity: 0.4;
  }
  .action-menu-item:disabled .keybinding {
    opacity: 0.4;
  }
  .separator {
    margin: 5px 0;
    border-bottom: 1px solid var(--menu-separator);
  }
</style>
