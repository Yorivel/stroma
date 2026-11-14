<script lang="ts">
  import type { Snippet } from 'svelte';

  let { title, open = $bindable(true), children }: { title: string; open?: boolean; children?: Snippet } = $props();
</script>

<section class:open>
  <button class="head" aria-expanded={open} onclick={() => (open = !open)}>
    <span class="chevron codicon codicon-chevron-right"></span>
    <span class="title">{title}</span>
  </button>
  {#if open && children}
    <div class="body">{@render children()}</div>
  {/if}
</section>

<style>
  /* The line between sections starts 3 px in from the side bar's left edge and stops 1 px before its right edge,
     as measured in VS Code. */
  section {
    position: relative;
    display: flex;
    flex-direction: column;
  }
  section:not(:first-of-type)::before {
    content: '';
    position: absolute;
    top: 0;
    left: 3px;
    right: 1px; /* (stops at the card's outline, as in VS Code) */
    height: 1px;
    background: var(--border-section);
  }
  .head {
    height: 22px;
    display: flex;
    align-items: center;
    gap: 5px;
    padding-left: 10px;
    color: var(--fg-section);
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
  }
  /* As VS Code: one right-pointing chevron, turned to point down when open, in the title colour, on its own layer
     (will-change), which makes Chromium draw it in grey without ClearType's coloured edges, as VS Code's is. */
  .chevron {
    width: 16px;
    font-size: 12px;
    text-align: center;
  }
  .open .chevron {
    transform: rotate(90deg);
  }
  .chevron {
    will-change: transform;
    color: var(--fg-side-title);
  }
  .body {
    display: flex;
    flex-direction: column;
    padding: 2px 0 6px;
  }
</style>
