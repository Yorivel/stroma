<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { hover } from '$lib/hover';
  import Logo from './Logo.svelte';
  import { showWindowMenu } from '$lib/window';

  let {
    sidebarVisible = $bindable(true),
    canGoBack = false,
    canGoForward = false,
    onback,
    onforward,
  }: {
    sidebarVisible?: boolean;
    canGoBack?: boolean;
    canGoForward?: boolean;
    onback?: () => void;
    onforward?: () => void;
  } = $props();

  const menus = ['File', 'Edit', 'Mods', 'View', 'Help'];
  const win = getCurrentWindow();
  let maximized = $state(false);

  $effect(() => {
    win.isMaximized().then((m) => (maximized = m));
    const off = win.onResized(async () => (maximized = await win.isMaximized()));
    return () => {
      off.then((f) => f());
    };
  });
</script>

<!-- Right-click anywhere on the title bar: Windows' window menu, as on a window with a native frame. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<header class="titlebar" data-tauri-drag-region oncontextmenu={() => showWindowMenu()}>
  <div class="app-icon" data-tauri-drag-region><Logo /></div>
  <nav class="menus" aria-label="Menu">
    {#each menus as m}
      <button class="menu">{m}</button>
    {/each}
  </nav>
  <div class="spacer" data-tauri-drag-region></div>

  <!-- The arrows and the search box are centred together on the window (not on the free space), as in VS Code. -->
  <div class="command-group">
    <button
      class="nav"
      aria-label="Go back"
      use:hover={{ text: 'Go Back' }}
      disabled={!canGoBack}
      onclick={() => onback?.()}
    >
      <span class="codicon codicon-arrow-left"></span>
    </button>
    <button
      class="nav"
      aria-label="Go forward"
      use:hover={{ text: 'Go Forward' }}
      disabled={!canGoForward}
      onclick={() => onforward?.()}
    >
      <span class="codicon codicon-arrow-right"></span>
    </button>
    <button class="command-center"><span>Search</span></button>
  </div>

  <div class="layout">
    <button
      aria-label={sidebarVisible ? 'Hide the side bar' : 'Show the side bar'}
      use:hover={{ text: 'Toggle Side Bar (Ctrl+B)' }}
      onclick={() => (sidebarVisible = !sidebarVisible)}
    >
      <span class="codicon {sidebarVisible ? 'codicon-layout-sidebar-left' : 'codicon-layout-sidebar-left-off'}"></span>
    </button>
  </div>

  <!-- Windows' own glyphs (Segoe Fluent Icons), so the buttons look like every other window's. -->
  <div class="controls">
    <button aria-label="Minimise" onclick={() => win.minimize()}>&#xE921;</button>
    <button aria-label={maximized ? 'Restore' : 'Maximise'} onclick={() => win.toggleMaximize()}>
      {maximized ? '' : ''}
    </button>
    <button aria-label="Close" class="close" onclick={() => win.close()}>&#xE8BB;</button>
  </div>
</header>

<style>
  .titlebar {
    position: relative;
    height: var(--title-height);
    display: flex;
    align-items: center;
    background: var(--bg-title);
    color: var(--fg-title);
    flex-shrink: 0;
  }
  .app-icon {
    width: 35px;
    height: 100%;
    display: grid;
    place-items: center;
    opacity: var(--logo-opacity);
  }
  .app-icon :global(svg) {
    pointer-events: none; /* (a press on the logo drags the window like the rest of the bar) */
  }
  .menus {
    display: flex;
  }
  .menu {
    cursor: default; /* (VS Code's menu bar keeps the arrow) */
    height: 24px;
    padding: 0 8px;
    border-radius: var(--radius-item);
  }
  .menu:hover {
    background: rgba(255, 255, 255, 0.1);
  }
  .spacer {
    flex: 1;
    height: 100%;
  }
  .command-group {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .nav {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-item);
  }
  .nav:hover:enabled {
    background: rgba(255, 255, 255, 0.1);
  }
  .nav:disabled {
    opacity: 0.4;
  }
  .command-center {
    width: min(38vw, 600px);
    height: 24px;
    display: flex;
    align-items: center;
    padding: 0 9px;
    border: 1px solid var(--border-command);
    border-radius: var(--radius-control);
    color: var(--fg-placeholder);
    font-size: 12px;
  }
  .command-center:hover {
    background: rgba(255, 255, 255, 0.05);
    color: var(--fg-title);
  }
  .layout {
    display: flex;
    gap: 4px;
    margin-right: 6px;
  }
  .layout button {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-item);
  }
  .layout button:hover {
    background: rgba(255, 255, 255, 0.1);
  }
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
    color: var(--fg-window-buttons);
  }
  .controls button:hover {
    background: rgba(255, 255, 255, 0.1);
  }
  .controls .close:hover {
    background: var(--close-hover);
    color: #fff;
  }
</style>
