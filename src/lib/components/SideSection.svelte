<script lang="ts">
  import type { Snippet } from 'svelte';

  let { title, open = $bindable(true), children }: { title: string; open?: boolean; children?: Snippet } = $props();
</script>

<section class:open>
  <button class="head" aria-expanded={open} onclick={() => (open = !open)}>
    <span class="codicon {open ? 'codicon-chevron-down' : 'codicon-chevron-right'}"></span>
    {title}
  </button>
  {#if open && children}
    <div class="body">{@render children()}</div>
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    border-top: 1px solid var(--border);
  }
  section:first-of-type {
    border-top: 0;
  }
  .head {
    height: 22px;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 0 4px;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
  }
  .head .codicon {
    font-size: 16px;
  }
  .body {
    display: flex;
    flex-direction: column;
    padding: 2px 0 6px;
  }
</style>
