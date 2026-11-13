<script lang="ts">
  import ActivityBar from '$lib/components/ActivityBar.svelte';
  import Breadcrumbs from '$lib/components/Breadcrumbs.svelte';
  import EditorTabs from '$lib/components/EditorTabs.svelte';
  import ModList from '$lib/components/ModList.svelte';
  import SideBar from '$lib/components/SideBar.svelte';
  import StatusBar from '$lib/components/StatusBar.svelte';
  import TitleBar from '$lib/components/TitleBar.svelte';
  import { sampleInstance } from '$lib/sample';
  import type { Tab, View } from '$lib/types';

  let instance = $state(structuredClone(sampleInstance));
  let view = $state<View>('mods');
  let sidebarVisible = $state(true);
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

  const conflicts = $derived(instance.mods.filter((m) => m.note?.kind === 'conflict').length);
  const updates = $derived(instance.mods.filter((m) => m.note?.kind === 'update').length);
  const tabLabel = $derived(tabs.find((t) => t.id === activeTab)?.label ?? '');
</script>

<div class="app">
  <TitleBar bind:sidebarVisible {canGoBack} {canGoForward} onback={() => step(-1)} onforward={() => step(1)} />
  <div class="body">
    <div class="card">
      <ActivityBar bind:active={view} />
      {#if sidebarVisible}
        <SideBar
          profiles={instance.profiles}
          categories={instance.categories}
          bind:activeProfile={instance.activeProfile}
        />
      {/if}
    </div>
    <main class="card editor">
      <EditorTabs bind:tabs bind:active={activeTab} />
      {#if activeTab === 'modlist'}
        <Breadcrumbs
          items={[{ label: instance.gameName }, { label: instance.activeProfile }, { label: tabLabel, icon: 'layers' }]}
        />
        <ModList bind:mods={instance.mods} />
      {/if}
    </main>
  </div>
  <StatusBar profile={instance.activeProfile} game="{instance.gameName} {instance.gameVersion}" {conflicts} {updates} />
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
    gap: var(--gap-frame);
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
  .editor {
    flex: 1;
    min-width: 0;
    flex-direction: column;
    background: var(--bg-editor);
  }
</style>
