<script lang="ts">
  /*
   * VS Code's menu bar in the title bar (workbench/browser/parts/titlebar/menubarControl.ts, base/browser/ui/menu/
   * menubar.ts + menubar.css; checked live). A menu opens on the title's press (Menu.svelte, below its title) and a
   * press on its open title closes it; while one is open, pointing at another title opens that one. Alt alone
   * focuses the menu bar and underlines each menu's access letter; Alt+letter opens that menu at once. With the focus
   * on a title: Left / Right move, Down / Enter / Space open (the first item highlighted), Escape leaves. Escape in a
   * menu closes it and leaves its title focused; Left / Right open the next menu with its first item highlighted.
   * Leaving the menu bar gives the focus back to what had it before (checked live with the parity tool).
   */
  import type { MenuBarMenu } from '#lib/types.ts';
  import { rove } from '#lib/keys.ts';
  import Menu from './Menu.svelte';

  let { menus, hidden = false }: { menus: MenuBarMenu[]; hidden?: boolean } = $props();

  /** The open menu's index, or -1. */
  let openMenu = $state(-1);
  /** The open menu was opened from the keyboard: its first item starts highlighted. */
  let byKeyboard = $state(false);
  /** The press that opened a menu: its release on the same title must not close it again. */
  let ignoreNextUp = false;
  let menuAt = $state({ x: 0, y: 0 });
  /** The access letters are underlined (after Alt, until the menu bar loses focus). */
  let mnemonics = $state(false);
  let bar = $state<HTMLElement>();
  /** What had the focus before the menu bar took it: it gets it back when the menu bar is left (menubar.ts). */
  let previousFocus: HTMLElement | null = null;

  const TITLES = '.menu';
  const titles = () => [...(bar?.querySelectorAll<HTMLButtonElement>(TITLES) ?? [])];
  const mnemonicOf = (m: MenuBarMenu) => m.mnemonic ?? 0;

  function openAt(i: number, keyboard = byKeyboard) {
    const button = titles()[i];
    if (!button) return;
    const r = button.getBoundingClientRect();
    menuAt = { x: r.left, y: r.bottom };
    byKeyboard = keyboard;
    openMenu = i;
    focusTitle(button);
  }

  /** Focuses a title, remembering what had the focus when it comes from outside the menu bar and its menus. */
  function focusTitle(button: HTMLButtonElement | undefined) {
    const was = document.activeElement;
    const outside = was instanceof HTMLElement && was !== document.body && !bar?.contains(was);
    if (outside && !was.closest('.monaco-menu-container')) previousFocus = was;
    button?.focus();
  }

  /** Closes the open menu; `keepFocus` (Escape) leaves its title focused, as VS Code's FOCUSED state. */
  function closeMenu(keepFocus = false) {
    const i = openMenu;
    openMenu = -1;
    if (keepFocus) titles()[i]?.focus();
    else leave();
  }

  /** The menu bar gives the focus back (and the access letters go). */
  function leave() {
    mnemonics = false;
    const back = previousFocus?.isConnected ? previousFocus : null;
    previousFocus = null;
    if (back) back.focus();
    else if (document.activeElement instanceof HTMLElement && bar?.contains(document.activeElement)) {
      document.activeElement.blur();
    }
  }

  function titleDown(e: PointerEvent, i: number) {
    if (e.button !== 0) return;
    e.preventDefault();
    ignoreNextUp = openMenu < 0;
    if (openMenu < 0) openAt(i, false);
  }
  function titleUp(e: PointerEvent, i: number) {
    if (e.button !== 0) return;
    if (ignoreNextUp) ignoreNextUp = false;
    else if (openMenu === i) closeMenu();
  }
  function titleEnter(i: number) {
    if (openMenu >= 0 && openMenu !== i) openAt(i);
    else if (openMenu < 0 && bar?.contains(document.activeElement)) titles()[i]?.focus();
  }

  function titleKey(e: KeyboardEvent) {
    if (rove(e, bar, TITLES, { orientation: 'horizontal', homeEnd: false })) return;
    const at = titles().findIndex((t) => t === document.activeElement);
    if ((e.key === 'ArrowDown' || e.key === 'Enter' || e.key === ' ') && at >= 0 && openMenu < 0) {
      e.preventDefault();
      openAt(at, true);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      leave();
    }
  }

  function focusOut(e: FocusEvent) {
    const next = e.relatedTarget;
    if (openMenu < 0 && !(next instanceof Node && bar?.contains(next))) mnemonics = false;
  }

  // Alt pressed and released alone focuses the menu bar (menubar.ts); pressed again, or Escape, gives the focus back.
  // Alt+letter opens the menu with that access letter.
  let altAlone = false;
  function windowKeydown(e: KeyboardEvent) {
    altAlone = e.key === 'Alt' && !e.repeat;
    if (hidden || !e.altKey || e.ctrlKey || e.defaultPrevented || e.key.length !== 1) return;
    const i = menus.findIndex((m) => m.label[mnemonicOf(m)]?.toLowerCase() === e.key.toLowerCase());
    if (i < 0) return;
    e.preventDefault();
    mnemonics = true;
    openAt(i, true);
  }
  function windowKeyup(e: KeyboardEvent) {
    if (e.key !== 'Alt' || !altAlone || hidden) return;
    e.preventDefault();
    if (bar?.contains(document.activeElement)) leave();
    else {
      mnemonics = true;
      focusTitle(titles()[0]);
    }
  }
</script>

<svelte:window onkeydowncapture={windowKeydown} onkeyupcapture={windowKeyup} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<nav class={['menubar', { hidden }]} aria-label="Menu" bind:this={bar} onkeydown={titleKey} onfocusout={focusOut}>
  {#each menus as m, i}
    {const k = $derived(mnemonicOf(m))}
    <button
      class={['menu', { open: openMenu === i }]}
      tabindex="-1"
      aria-haspopup="menu"
      aria-expanded={openMenu === i}
      onpointerdown={(e) => titleDown(e, i)}
      onpointerup={(e) => titleUp(e, i)}
      onpointerenter={() => titleEnter(i)}
    >
      {#if mnemonics}{m.label.slice(0, k)}<u>{m.label[k]}</u>{m.label.slice(k + 1)}{:else}{m.label}{/if}
    </button>
  {/each}
</nav>

{#if openMenu >= 0 && menus[openMenu]}
  <Menu
    entries={menus[openMenu].entries}
    x={menuAt.x}
    y={menuAt.y}
    selectFirst={byKeyboard}
    keep={bar}
    menubar
    onclose={() => closeMenu()}
    oncancel={() => closeMenu(true)}
    onside={(d) => openAt((openMenu + d + menus.length) % menus.length, true)}
  />
{/if}

<style>
  /* The menu bar (menubar.css:25-57, menubarControl.css:44-57). */
  .menubar {
    display: flex;
    height: 100%;
    align-items: center;
  }
  .menubar.hidden {
    display: none;
  }
  .menu {
    cursor: default;
    height: 22px;
    padding: 0 8px;
    border-radius: 5px;
  }
  .menubar:not(:focus-within) .menu:hover,
  .menu.open,
  .menu:focus {
    background: var(--toolbar-hover);
    color: var(--fg);
  }
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) .menu:focus {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
  }
  .menu u {
    text-decoration: underline;
  }
</style>
