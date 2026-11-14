<script lang="ts" module>
  /** One entry of a menu: an action, or a separator line. */
  export type MenuEntry =
    | {
        label: string;
        /** The shortcut shown on the right. */
        keybinding?: string;
        disabled?: boolean;
        /** A tick in the check column (VS Code's toggles). */
        checked?: boolean;
        run: () => void;
      }
    | 'separator';
</script>

<script lang="ts">
  /*
   * VS Code's menu (base/browser/ui/menu/menu.ts getMenuWidgetCSS, menu colours from dark_vs.json, Modern UI's frosted
   * glass; checked against VS Code 1.146's File menu): frosted glass with a 1 px border and 8 px corners, 4 px above
   * and below the items; items 24 px, 4 px in from the sides with 6 px corners, the label 2 em in, the shortcut on the
   * right at 70 %; the hovered or keyboard-focused item in the list's hover colour; separators 1 px with 5 px around
   * them. It opens with VS Code's scale-in (250 ms). Up / Down move (skipping disabled items), Enter / Space run,
   * Escape closes, Left / Right go to the menu beside it (`onside`); a press outside closes it.
   */
  import { tick } from 'svelte';

  let {
    entries,
    x,
    y,
    onclose,
    onside,
  }: {
    entries: MenuEntry[];
    /** Where its top left corner goes. */
    x: number;
    y: number;
    onclose: () => void;
    /** Left / Right pressed: open the menu beside this one. */
    onside?: (direction: -1 | 1) => void;
  } = $props();

  let menu = $state<HTMLDivElement>();
  let left = $state(0);
  let top = $state(0);

  // Kept inside the window, then the focus goes in (the first item waits for an arrow key, as in VS Code).
  $effect(() => {
    void entries;
    tick().then(() => {
      const r = menu?.getBoundingClientRect();
      if (!r) return;
      left = Math.max(0, Math.min(x, window.innerWidth - r.width));
      top = Math.max(0, Math.min(y, window.innerHeight - r.height));
      menu?.focus();
    });
  });

  function items(): HTMLButtonElement[] {
    return [...(menu?.querySelectorAll<HTMLButtonElement>('.action-menu-item:not(:disabled)') ?? [])];
  }

  function keydown(e: KeyboardEvent) {
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === 'ArrowDown') all[(at + 1) % all.length]?.focus();
    else if (e.key === 'ArrowUp') all[(at - 1 + all.length) % all.length]?.focus();
    else if (e.key === 'Home') all[0]?.focus();
    else if (e.key === 'End') all[all.length - 1]?.focus();
    else if (e.key === 'Escape') onclose();
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') onside?.(e.key === 'ArrowLeft' ? -1 : 1);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function run(entry: Exclude<MenuEntry, 'separator'>) {
    onclose();
    entry.run();
  }
</script>

<div class="menu-backdrop" role="presentation" onpointerdown={onclose}></div>
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="monaco-menu-container glass"
  style:left="{left}px"
  style:top="{top}px"
  role="menu"
  tabindex="-1"
  bind:this={menu}
  onkeydown={keydown}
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
          onpointerenter={(e) => (e.currentTarget as HTMLElement).focus()}
          onclick={() => run(entry)}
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
  .menu-backdrop {
    position: fixed;
    inset: 0;
    z-index: 970;
  }
  /* The container (contextview / menu.ts): frosted glass, the menu border, 8 px corners, shadow-lg, the scale-in. */
  .monaco-menu-container {
    --glass-color: #252526; /* (menu.background) */
    position: fixed;
    z-index: 980;
    min-width: 160px;
    border: 1px solid #454545; /* menu.border */
    border-radius: var(--radius-l);
    box-shadow: var(--shadow-lg);
    font-size: 13px;
    color: var(--fg);
    transform-origin: top left;
    animation: menu-open 250ms cubic-bezier(0.22, 1, 0.36, 1) backwards;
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
    cursor: default;
    text-align: left;
    white-space: nowrap;
  }
  .action-menu-item:focus {
    background: var(--list-hover);
    outline: none;
  }
  .action-menu-item:focus-visible {
    outline: none;
  }
  .action-menu-item:disabled {
    color: var(--fg-disabled);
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
    border-bottom: 1px solid #454545; /* menu.separatorBackground */
  }
</style>
