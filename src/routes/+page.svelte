<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import ActivityBar from '$lib/components/ActivityBar.svelte';
  import Breadcrumbs from '$lib/components/Breadcrumbs.svelte';
  import EditorTabs from '$lib/components/EditorTabs.svelte';
  import ModList from '$lib/components/ModList.svelte';
  import Notifications from '$lib/components/Notifications.svelte';
  import Sash from '$lib/components/Sash.svelte';
  import SideBar from '$lib/components/SideBar.svelte';
  import StatusBar from '$lib/components/StatusBar.svelte';
  import TitleBar from '$lib/components/TitleBar.svelte';
  import { sampleInstance } from '$lib/sample';
  import { hover } from '$lib/hover';
  import { log } from '$lib/log';
  import type { Notice, Tab, View } from '$lib/types';

  let instance = $state(structuredClone(sampleInstance));
  let notices = $state<Notice[]>([]);

  // The window lost focus: the title bar and frame dim, as VS Code's do (app.css, :root.window-inactive).
  $effect(() => {
    const off = getCurrentWindow().onFocusChanged(({ payload: focused }) =>
      document.documentElement.classList.toggle('window-inactive', !focused),
    );
    return () => {
      off.then((f) => f());
    };
  });

  // Where Stroma.exe was put: notices from the core, once per start until dismissed.
  $effect(() => {
    invoke<Notice[]>('workspace_notices')
      .then((found) => (notices = found))
      .catch((e) => log.warn(`workspace notices: ${e}`));
  });
  let view = $state<View>('mods');
  let sidebarVisible = $state(true);
  /** The side bar's width; VS Code's limits: at least 170 px, and the editor keeps room. */
  const SIDEBAR_DEFAULT = 260;
  let sidebarWidth = $state(SIDEBAR_DEFAULT);
  let windowWidth = $state(window.innerWidth);
  let tabs = $state<Tab[]>([{ id: 'modlist', label: 'Mod List', icon: 'layers' }]);
  let activeTab = $state('modlist');

  // Back/forward through the tabs shown, like VS Code's editor history. Closed tabs are skipped.
  let history = $state<string[]>(['modlist']);
  let historyPos = $state(0);

  $effect(() => {
    if (activeTab !== history[historyPos]) {
      history = [...history.slice(0, historyPos + 1), activeTab];
      historyPos = history.length - 1;
    }
  });

  function step(direction: -1 | 1) {
    for (let i = historyPos + direction; i >= 0 && i < history.length; i += direction) {
      if (tabs.some((t) => t.id === history[i])) {
        historyPos = i;
        activeTab = history[i];
        return;
      }
    }
  }

  const isOpen = (id: string) => tabs.some((t) => t.id === id);
  const canGoBack = $derived(history.slice(0, historyPos).some(isOpen));
  const canGoForward = $derived(history.slice(historyPos + 1).some(isOpen));

  /** App shortcuts. The browser's own (F5, Ctrl+F, ...) are off in the core (desktop.rs). */
  function onKeydown(e: KeyboardEvent) {
    const key = e.key.toLowerCase();
    if (e.ctrlKey && !e.shiftKey && !e.altKey && key === 'b') {
      e.preventDefault();
      sidebarVisible = !sidebarVisible;
    } else if (import.meta.env.DEV && (e.key === 'F12' || (e.ctrlKey && e.shiftKey && key === 'i'))) {
      e.preventDefault();
      invoke('open_devtools');
    }
  }

  const conflicts = $derived(instance.mods.filter((m) => m.note?.kind === 'conflict').length);
  const updates = $derived(instance.mods.filter((m) => m.note?.kind === 'update').length);
  const enabled = $derived(instance.mods.filter((m) => !m.isSeparator && m.enabled).length);
  const total = $derived(instance.mods.filter((m) => !m.isSeparator).length);
  const tabLabel = $derived(tabs.find((t) => t.id === activeTab)?.label ?? '');
</script>

<svelte:window onkeydown={onKeydown} bind:innerWidth={windowWidth} />

<Notifications bind:notices />

<div class="app">
  <TitleBar bind:sidebarVisible {canGoBack} {canGoForward} onback={() => step(-1)} onforward={() => step(1)} />
  <div class="body">
    <div class="card">
      <ActivityBar bind:active={view} bind:sidebarVisible />
      {#if sidebarVisible}
        <SideBar
          profiles={instance.profiles}
          categories={instance.categories}
          bind:activeProfile={instance.activeProfile}
          width={sidebarWidth}
        />
      {/if}
    </div>
    {#if sidebarVisible}
      <Sash
        bind:size={sidebarWidth}
        min={170}
        max={Math.max(170, windowWidth - 600)}
        defaultSize={SIDEBAR_DEFAULT}
        label="side bar"
      />
    {:else}
      <div class="gap"></div>
    {/if}
    <main class="card editor">
      <EditorTabs bind:tabs bind:active={activeTab}>
        {#snippet actions()}
          <!-- VS Code puts Run here; launching comes with the game support (milestone 2). -->
          <button
            aria-label="Launch {instance.gameName}"
            use:hover={{ text: `Launch ${instance.gameName}` }}
            onclick={() => log.info(`launch requested: ${instance.gameName} (not wired yet)`)}
          >
            <span class="codicon codicon-play"></span>
          </button>
        {/snippet}
      </EditorTabs>
      {#if activeTab === 'modlist'}
        <Breadcrumbs
          items={[{ label: instance.gameName }, { label: instance.activeProfile }, { label: tabLabel, icon: 'layers' }]}
        />
        <ModList bind:mods={instance.mods} />
      {/if}
    </main>
  </div>
  <StatusBar
    profile={instance.activeProfile}
    game="{instance.gameName} {instance.gameVersion}"
    {enabled}
    {total}
    {conflicts}
    {updates}
  />
</div>

<style>
  /* The window frame shows between the parts: each part is a rounded card on it, the way VS Code draws them.
     The cards start right under the title bar; the frame shows at the sides and above the status bar. */
  .app {
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--bg-frame);
  }
  .body {
    flex: 1;
    display: flex;
    min-height: 0;
    padding: 0 var(--gap-frame) var(--gap-frame);
  }
  /* The card's line is an outline drawn over its content (as VS Code does), so the content starts at the card's
     outer edge instead of 1 px inside it. */
  .card {
    display: flex;
    min-height: 0;
    outline: 1px solid var(--border-card);
    outline-offset: -1px;
    border-radius: var(--radius-card);
    overflow: hidden;
  }
  .gap {
    width: var(--gap-frame);
    flex-shrink: 0;
  }
  .editor {
    flex: 1;
    min-width: 0;
    flex-direction: column;
    background: var(--bg-editor);
  }
</style>
