<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';

  let { title }: { title: string } = $props();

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

<header class="titlebar" data-tauri-drag-region>
  <div class="logo" data-tauri-drag-region><span class="codicon codicon-layers"></span></div>
  <nav class="menus" aria-label="Menu">
    {#each menus as m}
      <button class="menu">{m}</button>
    {/each}
  </nav>
  <div class="center" data-tauri-drag-region>
    <button class="command-center">
      <span class="codicon codicon-search"></span>
      {title}
    </button>
  </div>
  <div class="controls">
    <button aria-label="Minimise" onclick={() => win.minimize()}
      ><span class="codicon codicon-chrome-minimize"></span></button
    >
    <button aria-label={maximized ? 'Restore' : 'Maximise'} onclick={() => win.toggleMaximize()}>
      <span class="codicon {maximized ? 'codicon-chrome-restore' : 'codicon-chrome-maximize'}"></span>
    </button>
    <button aria-label="Close" class="close" onclick={() => win.close()}
      ><span class="codicon codicon-chrome-close"></span></button
    >
  </div>
</header>

<style>
  .titlebar {
    height: 35px;
    display: flex;
    align-items: center;
    background: var(--bg-title);
    flex-shrink: 0;
  }
  .logo {
    width: 48px;
    display: grid;
    place-items: center;
    color: var(--fg);
  }
  .menus {
    display: flex;
  }
  .menu {
    height: 24px;
    padding: 0 8px;
    border-radius: 5px;
  }
  .menu:hover {
    background: rgba(255, 255, 255, 0.1);
  }
  .center {
    flex: 1;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .command-center {
    width: min(480px, 60%);
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    background: var(--bg-input);
    border: 1px solid var(--border-input);
    border-radius: var(--radius-control);
    color: #9d9d9d;
  }
  .command-center:hover {
    background: #333333;
  }
  .controls {
    display: flex;
    height: 100%;
  }
  .controls button {
    width: 46px;
    height: 100%;
    display: grid;
    place-items: center;
  }
  .controls button:hover {
    background: rgba(255, 255, 255, 0.1);
  }
  .controls .close:hover {
    background: #e81123;
    color: #fff;
  }
</style>
