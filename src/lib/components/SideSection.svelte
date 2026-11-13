<script lang="ts">
  import type { Snippet } from 'svelte';

  let { title, open = $bindable(true), children }: { title: string; open?: boolean; children?: Snippet } = $props();
</script>

<section class:open>
  <button class="head" aria-expanded={open} onclick={() => (open = !open)}>
    <span class="chevron codicon {open ? 'codicon-chevron-down' : 'codicon-chevron-right'}"></span>
    <span class="title">{title}</span>
  </button>
  {#if open && children}
    <div class="body">{@render children()}</div>
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    border-top: 1px solid var(--border-section);
  }
  section:first-of-type {
    border-top: 0;
  }
  .head {
    height: 22px;
    display: flex;
    align-items: center;
    gap: 4px;
    padding-left: 10px;
    color: var(--fg-section);
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
  }
  .chevron {
    width: 16px;
    font-size: 11px;
    text-align: center;
  }
  .body {
    display: flex;
    flex-direction: column;
    padding: 2px 0 6px;
  }
</style>
