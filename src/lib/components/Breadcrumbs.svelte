<script lang="ts">
  import type { Crumb } from '$lib/types';

  let { items }: { items: Crumb[] } = $props();
</script>

<nav class="breadcrumbs" aria-label="Location">
  {#each items as item, i}
    {#if i > 0}<span class="sep codicon codicon-chevron-right"></span>{/if}
    <button class="item">
      {#if item.icon}<span class="icon codicon codicon-{item.icon}"></span>{/if}
      {item.label}
    </button>
  {/each}
</nav>

<style>
  .breadcrumbs {
    height: var(--breadcrumb-height);
    display: flex;
    align-items: center;
    padding-left: 16px;
    color: var(--fg-breadcrumb);
    flex-shrink: 0;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 2px;
    height: 100%;
  }
  .item:hover {
    color: var(--fg);
  }
  .icon {
    width: 16px;
    margin-right: 2px;
  }
  .sep {
    width: 16px;
    margin: 0 1px;
    text-align: center;
  }
</style>
