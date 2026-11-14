<script lang="ts">
  /*
   * VS Code's title bar on Windows (workbench/browser/parts/titlebar/*, base/browser/ui/menu/menubar.css, the command
   * center and Modern UI's titlebar.css). Three columns: the app icon and the menu bar (20 %), the command center
   * centred on the window (60 %, as wide as it needs), the layout toggle and the window buttons (20 %). When the window
   * loses focus everything but the window buttons dims (titlebarpart.css:150).
   * The menu bar (menubar.ts, checked live): a menu opens on the button's press (Menu.svelte, below its title) and a
   * press on its open title closes it; while one is open, pointing at another title opens that one. Alt alone focuses
   * the menu bar and underlines each menu's access letter; Alt+letter opens that menu at once. With the focus on a
   * title: Left / Right move, Down / Enter / Space open (the first item highlighted), Escape leaves. Escape in a menu
   * closes it and leaves its title focused. A right-click on the title bar shows VS Code's own menu: whether the menu
   * bar, the command center and the layout controls show.
   */
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { hover } from '$lib/hover';
  import Logo from './Logo.svelte';
  import Menu, { type MenuEntry } from './Menu.svelte';

  let {
    sidebarVisible = $bindable(true),
    canGoBack = false,
    canGoForward = false,
    label = 'Search',
    menus = [],
    onback,
    onforward,
    onsearch,
  }: {
    sidebarVisible?: boolean;
    canGoBack?: boolean;
    canGoForward?: boolean;
    /** What the command center shows: VS Code shows the workspace's name, Stroma the game's. */
    label?: string;
    /** The menu bar's menus: a title, its access letter's index, and its entries. */
    menus?: { label: string; key: number; entries: MenuEntry[] }[];
    onback?: () => void;
    onforward?: () => void;
    /** The command center was clicked (VS Code opens Quick Open). */
    onsearch?: () => void;
  } = $props();

  /** The open menu bar menu's index, or -1. */
  let openMenu = $state(-1);
  /** The open menu was opened from the keyboard: its first item starts highlighted. */
  let byKeyboard = $state(false);
  /** The press that opened a menu: its release on the same title must not close it again. */
  let ignoreNextUp = false;
  let menuAt = $state({ x: 0, y: 0 });
  /** The title bar's right-click menu, where it was opened, or null. */
  let contextAt = $state<{ x: number; y: number } | null>(null);
  // What the title bar shows (its right-click menu's toggles).
  let showMenubar = $state(true);
  let showCommandCenter = $state(true);
  let showLayout = $state(true);

  const titles = () => [...(menubar?.querySelectorAll<HTMLButtonElement>('.menu') ?? [])];

  function openAt(i: number, keyboard = byKeyboard) {
    const button = titles()[i];
    if (!button) return;
    const r = button.getBoundingClientRect();
    menuAt = { x: r.left, y: r.bottom };
    byKeyboard = keyboard;
    openMenu = i;
    button.focus();
  }

  /** Closes the open menu; `keepFocus` (Escape) leaves its title focused, as VS Code's FOCUSED state. */
  function closeMenu(keepFocus = false) {
    const i = openMenu;
    openMenu = -1;
    if (keepFocus) titles()[i]?.focus();
    else leaveMenubar();
  }
  // (the access letters stay underlined while a menu opened from the keyboard is open, and go with it)

  function titleDown(e: PointerEvent, i: number) {
    if (e.button !== 0) return;
    e.preventDefault();
    if (openMenu < 0) {
      ignoreNextUp = true;
      openAt(i, false);
    } else {
      ignoreNextUp = false;
    }
  }
  function titleUp(e: PointerEvent, i: number) {
    if (e.button !== 0) return;
    if (ignoreNextUp) ignoreNextUp = false;
    else if (openMenu === i) closeMenu();
  }
  function titleEnter(i: number) {
    if (openMenu >= 0 && openMenu !== i) openAt(i);
    else if (openMenu < 0 && menubar?.contains(document.activeElement)) titles()[i]?.focus();
  }

  const contextEntries = $derived<MenuEntry[]>([
    { label: 'Menu Bar', checked: showMenubar, run: () => (showMenubar = !showMenubar) },
    { label: 'Command Center', checked: showCommandCenter, run: () => (showCommandCenter = !showCommandCenter) },
    { label: 'Layout Controls', checked: showLayout, run: () => (showLayout = !showLayout) },
  ]);

  function contextMenu(e: MouseEvent) {
    e.preventDefault();
    if ((e.target as HTMLElement).closest('.controls')) return;
    contextAt = { x: e.clientX, y: e.clientY };
  }
  const win = getCurrentWindow();
  let maximized = $state(false);
  let menubar = $state<HTMLElement>();
  let mnemonics = $state(false);

  $effect(() => {
    win.isMaximized().then((m) => (maximized = m));
    const off = win.onResized(async () => (maximized = await win.isMaximized()));
    return () => {
      off.then((f) => f());
    };
  });

  // Alt pressed and released alone focuses the menu bar (menubar.ts); pressed again, or Escape, gives focus back.
  // Alt+letter opens the menu with that access letter.
  let altAlone = false;
  $effect(() => {
    const down = (e: KeyboardEvent) => {
      altAlone = e.key === 'Alt' && !e.repeat;
      if (e.key !== 'Alt') altAlone = false;
      if (e.altKey && !e.ctrlKey && !e.defaultPrevented && e.key.length === 1 && showMenubar) {
        const i = menus.findIndex((m) => m.label[m.key].toLowerCase() === e.key.toLowerCase());
        if (i >= 0) {
          e.preventDefault();
          mnemonics = true;
          openAt(i, true);
        }
      }
    };
    const up = (e: KeyboardEvent) => {
      if (e.key !== 'Alt' || !altAlone) return;
      e.preventDefault();
      if (menubar?.contains(document.activeElement)) leaveMenubar();
      else {
        mnemonics = true;
        menubar?.querySelector<HTMLButtonElement>('.menu')?.focus();
      }
    };
    window.addEventListener('keydown', down, true);
    window.addEventListener('keyup', up, true);
    return () => {
      window.removeEventListener('keydown', down, true);
      window.removeEventListener('keyup', up, true);
    };
  });

  function leaveMenubar() {
    mnemonics = false;
    (document.activeElement as HTMLElement | null)?.blur();
  }

  function menuKey(e: KeyboardEvent) {
    const items = [...(menubar?.querySelectorAll<HTMLButtonElement>('.menu') ?? [])];
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
      e.preventDefault();
      items[(at + (e.key === 'ArrowRight' ? 1 : -1) + items.length) % items.length].focus();
    } else if ((e.key === 'ArrowDown' || e.key === 'Enter' || e.key === ' ') && at >= 0 && openMenu < 0) {
      e.preventDefault();
      openAt(at, true);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      leaveMenubar();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header class="titlebar" oncontextmenu={contextMenu}>
  <div class="drag-region" data-tauri-drag-region></div>
  <div class="left">
    <div class="app-icon" data-tauri-drag-region><Logo /></div>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <nav
      class="menubar"
      class:hidden={!showMenubar}
      aria-label="Menu"
      bind:this={menubar}
      onkeydown={menuKey}
      onfocusout={(e) => openMenu < 0 && !menubar?.contains(e.relatedTarget as Node) && (mnemonics = false)}
    >
      {#each menus as m, i}
        <button
          class="menu"
          class:open={openMenu === i}
          tabindex="-1"
          aria-haspopup="menu"
          aria-expanded={openMenu === i}
          onpointerdown={(e) => titleDown(e, i)}
          onpointerup={(e) => titleUp(e, i)}
          onpointerenter={() => titleEnter(i)}
        >
          {#if mnemonics}{m.label.slice(0, m.key)}<u>{m.label[m.key]}</u>{m.label.slice(m.key + 1)}{:else}{m.label}{/if}
        </button>
      {/each}
    </nav>
  </div>

  <div class="center">
    <div class="command-center" class:hidden={!showCommandCenter}>
      <button
        class="action"
        aria-label="Go back"
        use:hover={{ text: 'Go Back' }}
        disabled={!canGoBack}
        onclick={() => onback?.()}
      >
        <span class="codicon codicon-arrow-left"></span>
      </button>
      <button
        class="action"
        aria-label="Go forward"
        use:hover={{ text: 'Go Forward' }}
        disabled={!canGoForward}
        onclick={() => onforward?.()}
      >
        <span class="codicon codicon-arrow-right"></span>
      </button>
      <button class="command-center-center" use:hover={{ text: `Search ${label}` }} onclick={() => onsearch?.()}>
        <span class="search-label">{label}</span>
      </button>
    </div>
  </div>

  <div class="right">
    <div class="layout" class:hidden={!showLayout}>
      <button
        class="action"
        aria-label={sidebarVisible ? 'Hide the side bar' : 'Show the side bar'}
        use:hover={{ text: 'Toggle Primary Side Bar (Ctrl+B)' }}
        onclick={() => (sidebarVisible = !sidebarVisible)}
      >
        <span class="codicon {sidebarVisible ? 'codicon-layout-sidebar-left' : 'codicon-layout-sidebar-left-off'}"
        ></span>
      </button>
    </div>
    <!-- Windows' own glyphs (Segoe Fluent Icons): VS Code shows Windows' native buttons. -->
    <div class="controls">
      <button aria-label="Minimise" onclick={() => win.minimize()}>&#xE921;</button>
      <!-- (ChromeRestore / ChromeMaximize as entities, like the others: raw private-use glyphs get lost in edits) -->
      <button aria-label={maximized ? 'Restore' : 'Maximise'} onclick={() => win.toggleMaximize()}>
        {#if maximized}&#xE923;{:else}&#xE922;{/if}
      </button>
      <button aria-label="Close" class="close" onclick={() => win.close()}>&#xE8BB;</button>
    </div>
  </div>
</header>

{#if openMenu >= 0 && menus[openMenu]}
  <Menu
    entries={menus[openMenu].entries}
    x={menuAt.x}
    y={menuAt.y}
    selectFirst={byKeyboard}
    keep={menubar}
    onclose={() => closeMenu()}
    oncancel={() => closeMenu(true)}
    onside={(d) => openAt((openMenu + d + menus.length) % menus.length)}
  />
{/if}
{#if contextAt}
  <Menu entries={contextEntries} x={contextAt.x} y={contextAt.y} onclose={() => (contextAt = null)} />
{/if}

<style>
  /* titlebarpart.css:18-98: 35 px, line-height 22, the three columns. */
  .titlebar {
    position: relative;
    height: var(--title-height);
    flex-shrink: 0;
    display: flex;
    align-items: center;
    line-height: 22px;
    background: var(--shell);
    color: var(--title-fg);
  }
  .drag-region {
    position: absolute;
    inset: 0;
  }
  .left,
  .right {
    position: relative; /* (above the drag region; the empty space in them drags through) */
    width: 20%;
    flex-grow: 2;
    height: 100%;
    display: flex;
    align-items: center;
    pointer-events: none;
  }
  .right {
    justify-content: flex-end;
  }
  .center {
    position: relative;
    width: 60%;
    max-width: fit-content;
    margin: 0 10px;
    height: 100%;
    display: flex;
    align-items: center;
    pointer-events: none;
  }
  .left > *,
  .right > *,
  .center > * {
    pointer-events: auto;
  }
  /* The window lost focus: the contents dim, the window buttons don't (they take the colour only). */
  .left,
  .center,
  .layout {
    opacity: var(--title-dim);
  }
  .app-icon {
    width: 35px;
    height: 100%;
    display: grid;
    place-items: center;
  }
  .app-icon :global(svg) {
    pointer-events: none; /* (a press on the logo drags the window like the rest of the bar) */
  }
  /* The menu bar (menubar.css:25-57, menubarControl.css:44-57). */
  .menubar {
    display: flex;
    height: 100%;
    align-items: center;
  }
  .menu {
    cursor: default;
    height: 22px;
    padding: 0 8px;
    border-radius: 5px;
  }
  .hidden {
    display: none !important;
  }
  .menubar:not(:focus-within) .menu:hover,
  .menu.open,
  .menu:focus {
    background: var(--toolbar-hover);
    color: var(--fg);
  }
  .menu:focus-visible {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .menu u {
    text-decoration: underline;
  }
  /* Action buttons (actionbar.css:48-60, style.css:355-363): 16 px icon + 3 px padding, 6 px corners. */
  .action {
    width: 22px;
    height: 22px;
    padding: 3px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--radius-m);
  }
  .action:hover:enabled {
    background: var(--toolbar-hover);
  }
  .action:active:enabled {
    background: var(--toolbar-active);
  }
  .action:disabled {
    color: var(--fg-disabled);
  }
  /* The command center (titlebarpart.css:136-251). VS Code 1.146 shows it as the chat agents' status pill in compact
     mode (chat/.../agenttitlebarstatuswidget.css, modernUI/commandCenter.css): transparent at rest with the command
     center's border, the label on the left as placeholder text (60 %), the hover fill on the input area. Stroma has
     no agents, so the pill's status icons are left out. */
  .command-center {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .command-center-center {
    display: flex;
    align-items: center;
    overflow: hidden;
    margin: 0 6px;
    padding: 0 10px;
    height: 22px;
    width: 38vw;
    max-width: 600px;
    border-radius: var(--radius-m);
    color: var(--title-fg);
    background-color: transparent;
    border: 1px solid var(--cc-border);
    font-size: 12px;
  }
  .command-center-center:hover {
    background-color: var(--cc-bg-hover);
  }
  .search-label {
    flex: 1;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    opacity: 0.6;
  }
  /* The layout toolbar (titlebarpart.css:437-456). */
  .layout {
    display: flex;
    gap: 4px;
    height: 100%;
    align-items: center;
    padding-right: 4px;
  }
  /* The window buttons: Windows 11's (VS Code shows the native ones). */
  .controls {
    display: flex;
    height: 100%;
  }
  .controls button {
    cursor: default;
    width: 46px;
    height: 100%;
    font-family: var(--font-window-icons);
    font-size: 10px;
    color: var(--title-fg);
  }
  .controls button:hover {
    background: rgba(255, 255, 255, 0.1);
  }
  .controls .close:hover {
    background: var(--close-hover);
    color: #fff;
  }
</style>
