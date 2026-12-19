<script lang="ts">
  /*
   * A package's maker's line, first in a dialog's detail (the install dialog, the installer's questions): its author,
   * its version as a badge, then what the dialog adds.
   */
  import type { Snippet } from 'svelte';

  let {
    author,
    version,
    children,
  }: { author: string | null | undefined; version: string | null | undefined; children?: Snippet } = $props();
</script>

<div class="meta">
  {#if author}<span>{author}</span>{/if}
  {#if version}<span class="version">v{version}</span>{/if}
  {@render children?.()}
</div>

<style>
  .meta {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .version {
    padding: 0 5px;
    line-height: 18px;
    font-size: 11px;
    color: var(--badge-fg);
    background: var(--badge-bg);
    border-radius: 2px;
  }
</style>
