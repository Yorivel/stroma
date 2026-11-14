<script lang="ts">
  /*
   * VS Code's title bar on Windows (workbench/browser/parts/titlebar/*, the command center and Modern UI's
   * titlebar.css). Three columns: the app icon and the menu bar (20 %, MenuBar.svelte), the command center centred on
   * the window (60 %, as wide as it needs), the layout toggle and the window buttons (20 %). When the window loses focus
   * everything but the window buttons dims (titlebarpart.css:150). A right-click on the title bar shows VS Code's own
   * menu: whether the menu bar, the command center and the layout controls show.
   */
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { hover } from '$lib/hover';
  import { unlisten } from '$lib/tauri';
  import type { MenuBarMenu, MenuEntry } from '$lib/types';
  import Logo from './Logo.svelte';
  import Menu from './Menu.svelte';
  import MenuBar from './MenuBar.svelte';

  let {
    sidebarVisible = $bindable(true),
    canGoBack,
    canGoForward,
    label,
    menus,
    onback,
    onforward,
    onsearch,
  }: {
    sidebarVisible?: boolean;
    canGoBack: boolean;
    canGoForward: boolean;
    /** What the command center shows: VS Code shows the workspace's name, Stroma the game's. */
    label: string;
    menus: MenuBarMenu[];
    onback: () => void;
    onforward: () => void;
    /** The command center was clicked (VS Code opens Quick Open). */
    onsearch: () => void;
  } = $props();

  /** The title bar's right-click menu, where it was opened, or null. */
  let contextAt = $state<{ x: number; y: number } | null>(null);
  // What the title bar shows (its right-click menu's toggles).
  let showMenubar = $state(true);
  let showCommandCenter = $state(true);
  let showLayout = $state(true);

  const contextEntries = $derived<MenuEntry[]>([
    { label: 'Menu Bar', checked: showMenubar, run: () => (showMenubar = !showMenubar) },
    { label: 'Command Center', checked: showCommandCenter, run: () => (showCommandCenter = !showCommandCenter) },
    { label: 'Layout Controls', checked: showLayout, run: () => (showLayout = !showLayout) },
  ]);

  function contextMenu(e: MouseEvent) {
    e.preventDefault();
    if (e.target instanceof Element && e.target.closest('.controls')) return;
    contextAt = { x: e.clientX, y: e.clientY };
  }

  const win = getCurrentWindow();
  let maximized = $state(false);
  $effect(() => {
    win.isMaximized().then((m) => (maximized = m));
    return unlisten(win.onResized(async () => (maximized = await win.isMaximized())));
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header class="titlebar" oncontextmenu={contextMenu}>
  <div class="drag-region" data-tauri-drag-region></div>
  <div class="left">
    <div class="app-icon" data-tauri-drag-region><Logo /></div>
    <MenuBar {menus} hidden={!showMenubar} />
  </div>

  <div class="center">
    <div class="command-center" class:hidden={!showCommandCenter}>
      <button
        class="icon-button action"
        aria-label="Go back"
        use:hover={{ text: 'Go Back' }}
        disabled={!canGoBack}
        onclick={onback}
      >
        <span class="codicon codicon-arrow-left"></span>
      </button>
      <button
        class="icon-button action"
        aria-label="Go forward"
        use:hover={{ text: 'Go Forward' }}
        disabled={!canGoForward}
        onclick={onforward}
      >
        <span class="codicon codicon-arrow-right"></span>
      </button>
      <button class="command-center-center" use:hover={{ text: `Search ${label}` }} onclick={onsearch}>
        <span class="search-label">{label}</span>
      </button>
    </div>
  </div>

  <div class="right">
    <div class="layout" class:hidden={!showLayout}>
      <button
        class="icon-button action"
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
  /* (global: the menu bar and its menus are MenuBar's elements, which this component's scoped styles don't reach) */
  .left > :global(*),
  .right > :global(*),
  .center > :global(*) {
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
  .hidden {
    display: none !important;
  }
  /* Its action buttons (app.css .icon-button) show a pressed state too (style.css:355-363). */
  .action:active:enabled {
    background: var(--toolbar-active);
  }
  /* The command center (titlebarpart.css:136-251). VS Code 1.146 shows it as the chat agents' status pill in compact
     mode (chat/.../agenttitlebarstatuswidget.css, modernUI/commandCenter.css): transparent at rest with the command
     center's border, the label on the left as placeholder text (60 %). No hover fill: the pill's own :hover rule loses
     to Modern UI's `transparent !important` (checked live). Stroma has no agents, so the pill's status icons are left
     out. */
  .command-center {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  /* While the quick input is open docked over it (QuickInput.svelte), it hides, keeping its place
     (commandCenterControl.ts, titlebarpart.css:146). */
  :global(:root:has(.quick-input-widget.docked)) .command-center {
    visibility: hidden;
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
  /* Windows' own caption buttons as VS Code shows them (measured live): 46 x 33 px from the window's top edge; the
     hover fades in over 150 ms and goes at once; pressed is lighter still; the glyph doesn't change (white on red). */
  .controls button {
    cursor: default;
    width: 46px;
    height: 33px;
    align-self: flex-start;
    font-family: var(--font-window-icons);
    font-size: 10px;
    color: var(--title-fg);
  }
  .controls button:hover {
    background: var(--window-button-hover);
    transition: background-color 150ms ease-out;
  }
  .controls button:active {
    background: var(--window-button-pressed);
  }
  .controls .close:hover {
    background: var(--close-hover);
    color: var(--close-hover-fg);
  }
  .controls .close:active {
    background: var(--close-pressed);
  }
</style>
