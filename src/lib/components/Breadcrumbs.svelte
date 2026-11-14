<script lang="ts">
  /*
   * VS Code's breadcrumbs (base/browser/ui/breadcrumbs/breadcrumbsWidget.*, workbench/browser/parts/editor/
   * breadcrumbsControl.ts, media/breadcrumbscontrol.css, editortitlecontrol.css): 22 px, 16 px in, each item its icon
   * (6 px gap), label and the chevron after it (hidden on the last, which keeps 8 px on its right). Hover and keyboard
   * focus brighten an item; a focused item is underlined. Left / Right move between items.
   */
  import type { Crumb } from '$lib/types';

  let { items }: { items: Crumb[] } = $props();

  function keydown(e: KeyboardEvent) {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    const all = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>('.item')];
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    all[at + (e.key === 'ArrowLeft' ? -1 : 1)]?.focus();
    e.preventDefault();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<nav class="breadcrumbs" aria-label="Location" onkeydown={keydown}>
  {#each items as item}
    <button class="item">
      {#if item.icon}<span class="icon codicon codicon-{item.icon}"></span>{/if}
      <span class="label">{item.label}</span>
      <span class="separator codicon codicon-chevron-right"></span>
    </button>
  {/each}
</nav>

<style>
  .breadcrumbs {
    height: 22px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    padding-left: 16px;
    overflow: hidden;
    color: var(--breadcrumb-fg);
    background: var(--editor-bg);
  }
  .item {
    max-width: 80%;
    height: 100%;
    display: flex;
    align-items: center;
    flex-shrink: 0;
    white-space: nowrap;
  }
  .item:last-child {
    padding-right: 8px;
  }
  .item:hover,
  .item:focus-visible {
    color: var(--breadcrumb-focus-fg);
  }
  .item:focus-visible {
    outline: none;
  }
  .item:focus-visible .label {
    text-decoration: underline;
  }
  .icon {
    font-size: 16px;
    padding-right: 6px;
  }
  .separator {
    font-size: 16px;
  }
  .item:last-child .separator {
    display: none;
  }
</style>
