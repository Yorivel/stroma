<script lang="ts">
  /*
   * A section of the side bar: VS Code's view pane (base/browser/ui/splitview/paneview.*, workbench/browser/parts/views,
   * contrib/modernUI/.../paneHeaders.css, padding.css, fontRamp.css). The header is the focusable element: Enter / Space
   * toggle, Left closes, Right opens, Up / Down move to the previous / next header (paneview.ts). Its buttons show only
   * while the section is open and the pointer is over it or something in it has focus. Opening and closing animate
   * over 0.15 s (paneview.css:121-136).
   */
  import type { Snippet } from 'svelte';
  import { cubicOut } from 'svelte/easing';
  import { slide } from 'svelte/transition';

  let {
    title,
    open = $bindable(true),
    children,
    actions,
  }: {
    title: string;
    open?: boolean;
    children?: Snippet;
    /** Buttons at the header's right end (VS Code's pane header actions). */
    actions?: Snippet;
  } = $props();

  const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  function keydown(e: KeyboardEvent) {
    if (e.target !== e.currentTarget) return; // (keys in the header's own buttons)
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      open = !open;
    } else if (e.key === 'ArrowLeft') {
      e.preventDefault();
      open = false;
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      open = true;
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault();
      const headers = [...document.querySelectorAll<HTMLElement>('.pane-header')];
      const at = headers.indexOf(e.currentTarget as HTMLElement);
      headers[at + (e.key === 'ArrowUp' ? -1 : 1)]?.focus();
    }
  }
</script>

<section class="pane" class:expanded={open}>
  <div
    class="pane-header"
    role="button"
    tabindex="0"
    aria-expanded={open}
    onclick={() => (open = !open)}
    onkeydown={keydown}
  >
    <span class="codicon {open ? 'codicon-chevron-down' : 'codicon-chevron-right'}"></span>
    <h3 class="title">{title}</h3>
    {#if actions}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="actions" onclick={(e) => e.stopPropagation()}>{@render actions()}</div>
    {/if}
  </div>
  {#if open && children}
    <div class="pane-body" transition:slide={{ duration: reducedMotion ? 0 : 150, easing: cubicOut }}>
      {@render children()}
    </div>
  {/if}
</section>

<style>
  .pane {
    display: flex;
    flex-direction: column;
  }
  /* The header (paneview.css:25-57, padding.css:35-39, paneHeaders.css:78-101). */
  .pane-header {
    position: relative;
    height: 28px;
    line-height: 28px;
    display: flex;
    align-items: center;
    flex-shrink: 0;
    overflow: hidden;
    margin: 0 4px;
    padding-left: 4px;
    border-radius: var(--radius-s);
    background: var(--surface);
    color: var(--fg);
    cursor: pointer;
  }
  .pane-header:hover {
    background: var(--list-hover);
  }
  /* Mouse focus shows no ring; keyboard focus 2 px in (paneHeaders.css:108-119). */
  .pane-header:focus-visible {
    outline-offset: -2px;
  }
  /* The line above every section but the first, 4 px in from the header's sides (paneHeaders.css:37-63). */
  .pane:not(:first-of-type) > .pane-header::before {
    content: '';
    position: absolute;
    top: 0;
    left: 4px;
    right: 4px;
    height: 1px;
    background: var(--section-border);
    pointer-events: none;
  }
  .codicon {
    font-size: 16px;
    margin: 0 2px;
  }
  .expanded .codicon {
    transform: translateY(1px);
  }
  .title {
    margin: 0;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    font-weight: 600;
    text-transform: capitalize;
  }
  /* The header's buttons (paneview.css:64-84). */
  .actions {
    display: none;
    margin-left: auto;
    gap: 4px;
    padding-right: 4px;
  }
  .pane.expanded:hover .actions,
  .pane.expanded:focus-within .actions {
    display: flex;
  }
  .actions :global(button) {
    width: 20px;
    height: 20px;
    padding: 2px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--radius-s);
    color: var(--fg-icon);
  }
  .actions :global(button:hover) {
    background: var(--toolbar-hover);
  }
  .pane-body {
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
</style>
