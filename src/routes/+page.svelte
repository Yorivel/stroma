<script lang="ts">
  import ActivityBar from '$lib/components/ActivityBar.svelte';
  import EditorTabs from '$lib/components/EditorTabs.svelte';
  import ModList from '$lib/components/ModList.svelte';
  import SideBar from '$lib/components/SideBar.svelte';
  import StatusBar from '$lib/components/StatusBar.svelte';
  import TitleBar from '$lib/components/TitleBar.svelte';
  import { sampleInstance } from '$lib/sample';
  import type { Tab, View } from '$lib/types';

  let instance = $state(structuredClone(sampleInstance));
  let view = $state<View>('mods');
  let tabs = $state<Tab[]>([{ id: 'modlist', label: 'Mod List' }]);
  let activeTab = $state('modlist');

  const conflicts = $derived(instance.mods.filter((m) => m.note?.kind === 'conflict').length);
  const updates = $derived(instance.mods.filter((m) => m.note?.kind === 'update').length);
</script>

<div class="app">
  <TitleBar title="{instance.gameName} — {instance.activeProfile}" />
  <div class="body">
    <div class="card">
      <ActivityBar bind:active={view} />
      <SideBar
        profiles={instance.profiles}
        categories={instance.categories}
        bind:activeProfile={instance.activeProfile}
      />
    </div>
    <main class="card editor">
      <EditorTabs bind:tabs bind:active={activeTab} />
      {#if activeTab === 'modlist'}
        <ModList bind:mods={instance.mods} />
      {/if}
    </main>
  </div>
  <StatusBar profile={instance.activeProfile} game="{instance.gameName} {instance.gameVersion}" {conflicts} {updates} />
</div>

<style>
  /* The window frame shows between the parts: each part is a rounded card on it, the way VS Code draws them. */
  .app {
    height: 100vh;
    display: flex;
    flex-direction: column;
    gap: var(--gap-frame);
    background: var(--bg-frame);
  }
  .body {
    flex: 1;
    display: flex;
    gap: var(--gap-frame);
    min-height: 0;
    padding: 0 var(--gap-frame);
  }
  .card {
    display: flex;
    min-height: 0;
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
