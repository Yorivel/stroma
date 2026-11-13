<script lang="ts">
  import { hover } from '$lib/hover';
  import type { View } from '$lib/types';

  let {
    active = $bindable('mods'),
    sidebarVisible = $bindable(true),
    downloads = 0,
  }: { active?: View; sidebarVisible?: boolean; downloads?: number } = $props();

  /** As in VS Code: clicking the open view's icon hides or shows the side bar; another icon switches to it. */
  function pick(id: View) {
    if (id === active) {
      sidebarVisible = !sidebarVisible;
    } else {
      active = id;
      sidebarVisible = true;
    }
  }

  const items: { id: View; label: string; icon: string }[] = [
    { id: 'mods', label: 'Mods', icon: 'layers' },
    { id: 'downloads', label: 'Downloads', icon: 'cloud-download' },
    { id: 'conflicts', label: 'Conflicts', icon: 'git-compare' },
    { id: 'saves', label: 'Saves', icon: 'save' },
  ];
</script>

<nav class="activity" aria-label="Views">
  {#each items as it}
    <button
      class:active={active === it.id}
      aria-label={it.label}
      use:hover={{ text: it.label, placement: 'right' }}
      onclick={() => pick(it.id)}
    >
      <span class="codicon codicon-{it.icon}"></span>
      {#if it.id === 'downloads' && downloads > 0}
        <span class="badge">{downloads}</span>
      {/if}
    </button>
  {/each}
  <div class="spacer"></div>
  <button aria-label="Settings" use:hover={{ text: 'Settings', placement: 'right' }}
    ><span class="codicon codicon-settings-gear"></span></button
  >
</nav>

<style>
  .activity {
    width: var(--activity-width);
    display: flex;
    flex-direction: column;
    background: var(--bg-activity);
    flex-shrink: 0;
  }
  button {
    position: relative;
    width: var(--activity-width);
    height: var(--activity-item);
    display: grid;
    place-items: center;
    color: var(--fg-activity);
  }
  button:hover,
  button.active {
    color: var(--fg-activity-active);
  }
  /* The active view: a rounded square behind its icon (no side bar marker in current VS Code). */
  button.active::before {
    content: '';
    position: absolute;
    width: 32px;
    height: 32px;
    border-radius: var(--radius-item);
    background: var(--bg-activity-active);
  }
  .codicon {
    position: relative; /* above the active square */
    font-size: 24px;
  }
  .badge {
    position: absolute;
    right: 5px;
    bottom: 8px;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: 8px;
    background: var(--accent);
    color: #fff;
    font-size: 9px;
    font-weight: 600;
    line-height: 16px;
    text-align: center;
  }
  .spacer {
    flex: 1;
  }
</style>
