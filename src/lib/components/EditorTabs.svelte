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
      <span>{t.label}</span>
      <button class="x" aria-label="Close {t.label}" onclick={(e) => close(t.id, e)}
        ><span class="codicon codicon-close"></span></button
      >
    </div>
  {/each}
</div>

<style>
  .strip {
    height: 38px;
    display: flex;
    align-items: flex-end;
    gap: 4px;
    padding: 0 8px;
    background: var(--bg-tab-strip);
    flex-shrink: 0;
  }
  .tab {
    height: 28px;
    margin-bottom: 2px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 6px 0 14px;
    border-radius: var(--radius-row);
    color: var(--fg-tab-inactive);
    outline: none;
  }
  .tab:hover {
    background: rgba(255, 255, 255, 0.06); /* the strip is lighter than the lists, so a lift instead of --bg-hover */
  }
  .tab.active {
    height: 32px;
    margin-bottom: 0;
    border-radius: 8px 8px 0 0;
    background: var(--bg-editor);
    color: var(--fg-strong);
  }
  .tab.preview span:first-child {
    font-style: italic;
  }
  .x {
    width: 20px;
    height: 20px;
    display: grid;
    place-items: center;
    border-radius: 4px;
    visibility: hidden;
  }
  .tab.active .x,
  .tab:hover .x {
    visibility: visible;
  }
  .x:hover {
    background: rgba(90, 93, 94, 0.31);
  }
  .x .codicon {
    font-size: 14px;
  }
</style>
