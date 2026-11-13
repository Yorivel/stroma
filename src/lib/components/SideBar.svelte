<script lang="ts">
  import type { Category, Profile } from '$lib/types';
  import SideSection from './SideSection.svelte';

  let {
    profiles,
    categories,
    activeProfile = $bindable(),
  }: { profiles: Profile[]; categories: Category[]; activeProfile: string } = $props();
</script>

<aside class="sidebar" aria-label="Mods">
  <div class="title">
    <span>Mods</span>
    <div class="actions">
      <button aria-label="Install from archive" title="Install from archive"
        ><span class="codicon codicon-add"></span></button
      >
      <button aria-label="Refresh" title="Refresh"><span class="codicon codicon-refresh"></span></button>
      <button aria-label="More actions" title="More actions"><span class="codicon codicon-ellipsis"></span></button>
    </div>
  </div>

  <SideSection title="Profiles">
    {#each profiles as p}
      <button class="row" class:selected={p.name === activeProfile} onclick={() => (activeProfile = p.name)}>
        <span class="name">{p.name}</span>
        <span class="count">{p.enabledCount}</span>
      </button>
    {/each}
  </SideSection>

  <SideSection title="Categories">
    {#each categories as c}
      <button class="row">
        <span class="name">{c.name}</span>
        <span class="count">{c.count}</span>
      </button>
    {/each}
  </SideSection>

  <div class="spacer"></div>
  <SideSection title="Output" open={false} />
  <SideSection title="Saves" open={false} />
</aside>

<style>
  .sidebar {
    width: 260px;
    display: flex;
    flex-direction: column;
    background: var(--bg-sidebar);
    flex-shrink: 0;
    overflow: hidden auto;
  }
  .title {
    height: 35px;
    display: flex;
    align-items: center;
    padding: 0 8px 2px 13px; /* (2 px at the bottom: the text sits where VS Code's does) */
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-title);
  }
  .title span {
    flex: 1;
  }
  /* Shown while the pointer is over the side bar or something in it has focus, as in VS Code. */
  .actions {
    display: flex;
    gap: 2px;
    visibility: hidden;
  }
  .sidebar:hover .actions,
  .sidebar:focus-within .actions {
    visibility: visible;
  }
  .actions button {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 5px;
    color: #c5c5c5;
  }
  .actions button:hover {
    background: rgba(90, 93, 94, 0.31);
  }
  .row {
    height: var(--side-row-height);
    display: flex;
    align-items: center;
    margin: 0 8px;
    padding: 0 8px 0 14px;
    border-radius: var(--radius-row);
  }
  .row:hover {
    background: var(--bg-hover);
  }
  .row.selected {
    background: var(--bg-selected-inactive);
  }
  .name {
    flex: 1;
    text-align: left;
  }
  .count {
    color: var(--fg-muted);
  }
  .spacer {
    flex: 1;
  }
</style>
