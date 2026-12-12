<script lang="ts">
  /*
   * VS Code's menu (base/browser/ui/menu/menu.ts getMenuWidgetCSS, menu colours from dark_vs.json, Modern UI's frosted
   * glass; checked against VS Code 1.146's File menu): frosted glass with a 1 px border and 8 px corners, 4 px above
   * and below the items; items 24 px, 4 px in from the sides with 6 px corners, the label 2 em in, the shortcut on the
   * right at 70 %; the hovered or keyboard-focused item in the list's hover colour; separators 1 px with 5 px around
   * them. It opens with VS Code's scale-in (250 ms).
   * Behaviour (menu.ts, checked live): items show the hand and disabled ones the arrow (menu.ts:1187-1196; the menu
   * bar's titles keep the arrow); the pointer highlights an item and leaving the menu removes the highlight; an
   * item runs when the button is released over it (press on a menu title, move, release: as in any Windows menu);
   * Up / Down move (from nothing highlighted, Down starts at the first item and Up at the last), Home / End, Enter /
   * Space run, Escape cancels (`oncancel`: the menu bar keeps the focus on its title; `passEscape`: it goes on to the
   * modal), Left / Right go to the menu beside it. A press outside it (except on what `keep` names: the menu bar's
   * titles) or the window losing focus closes it. Opened by keyboard, the first item starts highlighted (`selectFirst`).
   */
  import { rove } from '$lib/keys';
  import type { MenuEntry } from '$lib/types';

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
    /** A menu bar's drop-down: no shadow (VS Code builds those outside a context view, menubar.ts:1021; only context
     *  menus get one, menu.ts:1376-1381). */
    menubar?: boolean;
    /** Escape closes it and goes on to what's under it: in VS Code's modal editor a menu's Escape closes the modal
     *  too (the Settings editor's gear and filter menus, checked live in 1.150). */
    passEscape?: boolean;
  } = $props();

  let menu = $state<HTMLDivElement>();
  let left = $state(0);
  let top = $state(0);

  /** The items the keyboard moves through. */
  const ITEMS = '.action-menu-item:not(:disabled)';

  // Kept inside the window, then the focus goes in: onto the menu (nothing highlighted) or its first item. (Effects
  // run once the DOM is updated, so the menu has its size for these entries.)
  $effect(() => {
    void entries;
    if (!menu) return;
    // (its layout size: the open animation's scale doesn't count)
    const [w, h] = [menu.offsetWidth, menu.offsetHeight];
    const pad = atPointer ? 2 : 0; // (the pointer's anchor box)
    if (alignRight) left = x - w;
    else left = x + pad + w <= window.innerWidth || !atPointer ? Math.min(x, window.innerWidth - w) : x + pad - w;
    if (alignBottom) top = y - h;
    else if (above !== undefined && y + h > window.innerHeight) top = above - h;
    else top = y + pad + h <= window.innerHeight || !atPointer ? Math.min(y + pad, window.innerHeight - h) : y - h;
    left = Math.max(0, left);
    top = Math.max(0, top);
    if (selectFirst) menu?.querySelector<HTMLElement>(ITEMS)?.focus();
    else menu?.focus();
  });

  /** A press outside closes it (except on `keep`). */
  function pressOutside(e: PointerEvent) {
    const target = e.target;
    if (target instanceof Node && !menu?.contains(target) && !keep?.contains(target)) onclose();
  }

  function keydown(e: KeyboardEvent) {
    if (rove(e, menu, ITEMS, { orientation: 'vertical' })) {
      e.stopPropagation();
      return;
    }
    const focused = document.activeElement;
    if ((e.key === 'Enter' || e.key === ' ') && focused instanceof HTMLButtonElement && menu?.contains(focused)) {
      focused.click();
    } else if (e.key === 'Escape') {
      (oncancel ?? onclose)();
      if (passEscape) return;
    } else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') onside?.(e.key === 'ArrowLeft' ? -1 : 1);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function run(entry: Exclude<MenuEntry, 'separator'>) {
    if (entry.disabled) return;
    onclose();
    entry.run();
  }
</script>

<!-- The window losing focus closes it too. -->
<svelte:window onpointerdowncapture={pressOutside} onblur={onclose} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="monaco-menu-container glass"
  class:menubar
  style:left="{left}px"
  style:top="{top}px"
  role="menu"
  tabindex="-1"
  bind:this={menu}
  onkeydown={keydown}
  onpointerleave={() => menu?.contains(document.activeElement) && menu?.focus()}
>
  <div class="monaco-menu">
    {#each entries as entry}
      {#if entry === 'separator'}
        <div class="separator" role="separator"></div>
      {:else}
        <button
          class="action-menu-item"
          class:checked={entry.checked}
          role={entry.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
          aria-checked={entry.checked}
          disabled={entry.disabled}
          onpointerenter={(e) => e.currentTarget.focus()}
          onpointerdown={(e) => e.preventDefault()}
          onpointerup={(e) => e.button === 0 && run(entry)}
          onclick={(e) => e.detail === 0 && run(entry)}
        >
          <span class="menu-item-check codicon codicon-check"></span>
          <span class="action-label">{entry.label}</span>
          {#if entry.keybinding}<span class="keybinding">{entry.keybinding}</span>{/if}
        </button>
      {/if}
    {/each}
  </div>
</div>

<style>
  /* The container (contextview / menu.ts): frosted glass, the menu border, 8 px corners, shadow-lg, the scale-in. */
  .monaco-menu-container {
    --glass-color: var(--menu-bg);
    position: fixed;
    z-index: 980;
    min-width: 160px;
    border: 1px solid var(--menu-border);
    border-radius: var(--radius-l);
    box-shadow: var(--shadow-lg);
    font-size: 13px;
    color: var(--fg);
    transform-origin: top left;
    animation: menu-open 250ms cubic-bezier(0.22, 1, 0.36, 1) backwards;
  }
  .monaco-menu-container.menubar {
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
    .monaco-menu-container {
      animation: none;
    }
  }
  .monaco-menu {
    display: flex;
    flex-direction: column;
    padding: 4px 0;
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
  .action-menu-item:focus {
    background: var(--list-hover);
    outline: none;
  }
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) .action-menu-item:focus {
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
    font-size: 12px;
    opacity: 0.7;
  }
  .action-menu-item:disabled .keybinding {
    opacity: 0.4;
  }
  .separator {
    margin: 5px 0;
    border-bottom: 1px solid var(--menu-separator);
  }
</style>
