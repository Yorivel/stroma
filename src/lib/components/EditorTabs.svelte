<script lang="ts">
  import type { Tab } from '$lib/types';

  let { tabs = $bindable(), active = $bindable() }: { tabs: Tab[]; active: string } = $props();

  function close(id: string, e: MouseEvent) {
    e.stopPropagation();
    const i = tabs.findIndex((t) => t.id === id);
    tabs = tabs.filter((t) => t.id !== id);
    if (active === id && tabs.length) active = tabs[Math.max(0, i - 1)].id;
  }
</script>

<div class="strip" role="tablist" aria-label="Open editors">
  {#each tabs as t (t.id)}
    <div
      class="tab"
      class:active={t.id === active}
      class:preview={t.preview}
      role="tab"
      tabindex="0"
      aria-selected={t.id === active}
      onclick={() => (active = t.id)}
      onkeydown={(e) => e.key === 'Enter' && (active = t.id)}
    >
      {#if t.icon}<span class="icon codicon codicon-{t.icon}"></span>{/if}
      <span class="label">{t.label}</span>
      <span class="actions">
        <button class="x" aria-label="Close {t.label}" onclick={(e) => close(t.id, e)}>
          <span class="codicon codicon-close"></span>
        </button>
      </span>
    </div>
  {/each}
</div>

<style>
  /* VS Code's tabs: the first tab starts at the card's edge (its corner rounds the tab), the active tab is the
     editor's colour with rounded top corners, inactive tabs are flat on the strip. */
  .strip {
    height: var(--tab-height);
    display: flex;
    background: var(--bg-tab-strip);
    flex-shrink: 0;
  }
  .tab {
    height: 100%;
    display: flex;
    align-items: center;
    padding-left: 10px;
    border-radius: var(--radius-tab) var(--radius-tab) 0 0;
    color: var(--fg-tab-inactive);
    outline: none;
  }
  .tab.active {
    background: var(--bg-editor);
    color: var(--fg-strong);
  }
  .icon {
    width: 16px;
    margin-right: 2px;
    color: #c5c5c5;
  }
  .tab.preview .label {
    font-style: italic;
  }
  .actions {
    width: 28px;
    display: grid;
    place-items: center;
  }
  .x {
    width: 20px;
    height: 20px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-item);
    visibility: hidden;
  }
  .tab.active .x,
  .tab:hover .x {
    visibility: visible;
  }
  .x:hover {
    background: rgba(90, 93, 94, 0.31);
  }
</style>
