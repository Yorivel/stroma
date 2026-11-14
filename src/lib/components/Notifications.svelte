<script lang="ts">
  /*
   * VS Code's notification toasts, bottom right above the status bar. Values from VS Code's source
   * (notificationsToasts.css and Modern UI's notificationsDialogs.css: slide up from one toast-height below while fading in, 300 ms ease-out, none with reduced
   * motion; 8 px corners; toolbar only on hover or focus) and measured from a real VS Code toast (background, padding,
   * 22 px lines, 26 px buttons). They carry the workspace's placement notices (core: workspace/placement.rs), whose
   * "Don't Show Again" is remembered in Settings.toml, and errors from core commands.
   */
  import { invoke } from '@tauri-apps/api/core';
  import { cubicOut } from 'svelte/easing';
  import { log } from '$lib/log';
  import type { Notice } from '$lib/types';

  let { notices = $bindable() }: { notices: Notice[] } = $props();

  const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  /** VS Code's toast motion: up from its own height below, fading in (out: the reverse). */
  function slide(_node: Element) {
    return {
      duration: reducedMotion ? 0 : 300,
      easing: cubicOut,
      css: (t: number) => `transform: translateY(${(1 - t) * 100}%); opacity: ${t}`,
    };
  }

  function close(id: string) {
    notices = notices.filter((n) => n.id !== id);
  }

  async function dontShowAgain(id: string) {
    close(id);
    try {
      await invoke('dismiss_notice', { id });
    } catch (e) {
      log.warn(`notice ${id}: not remembered: ${e}`);
    }
  }
</script>

<div class="toasts" aria-live="polite">
  {#each notices as n (n.id)}
    <!-- Escape closes the one that has the keyboard focus, as in VS Code (the keys come from its buttons). -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="toast" role="status" onkeydown={(e) => e.key === 'Escape' && close(n.id)} transition:slide>
      <div class="main">
        <span class="icon codicon {n.error ? 'codicon-error' : 'codicon-warning'}"></span>
        <p class="message">{n.message}{n.suggestion ? ` ${n.suggestion}` : ''}</p>
        <div class="toolbar">
          <button aria-label="Close" onclick={() => close(n.id)}><span class="codicon codicon-close"></span></button>
        </div>
      </div>
      <div class="details">
        <span class="source">Source: Stroma</span>
        {#if !n.error}
          <button class="secondary" onclick={() => dontShowAgain(n.id)}>Don't Show Again</button>
        {/if}
        <button class="primary" onclick={() => close(n.id)}>OK</button>
      </div>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    /* Flush with the cards' edges, as VS Code's (measured): the frame gap from the right and above the status bar. */
    right: var(--gap-frame);
    bottom: calc(var(--status-height) + var(--gap-frame));
    z-index: 900;
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: min(450px, calc(100vw - 8px));
  }
  .toast {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 6px 10px 10px 8px;
    background: linear-gradient(var(--bg-toast-top), var(--bg-toast-bottom));
    border: 1px solid var(--border-widget);
    border-radius: var(--radius-large); /* (Modern UI: cornerRadius.large) */
    box-shadow: 0 0 8px 2px var(--shadow);
  }
  .main {
    display: flex;
    align-items: flex-start;
    gap: 9px;
  }
  .icon {
    flex: none;
    width: 16px;
    margin-top: 3px;
    color: var(--warn);
  }
  .icon.codicon-error {
    color: var(--error-icon); /* VS Code's notificationsErrorIcon.foreground (editorError.foreground) */
  }
  .message {
    flex: 1;
    min-width: 0;
    margin: 0;
    line-height: 22px;
    user-select: text;
  }
  /* (Shown on hover or focus, as VS Code's.) */
  .toolbar {
    display: flex;
    visibility: hidden;
  }
  .toast:hover .toolbar,
  .toast:focus-within .toolbar {
    visibility: visible;
  }
  .toolbar button {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 5px;
  }
  .toolbar button:hover {
    background: var(--bg-toolbar-hover);
  }
  .details {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
    padding-left: 25px;
  }
  .source {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .details button {
    height: 26px;
    padding: 0 8px;
    border: 1px solid transparent;
    border-radius: var(--radius-item);
    white-space: nowrap;
  }
  .primary {
    background: var(--accent-button);
    color: #fff;
  }
  .primary:hover {
    background: var(--accent-button-hover);
  }
  .secondary {
    background: var(--bg-button-secondary);
    border-color: var(--border-button-secondary);
    color: var(--fg);
  }
  .secondary:hover {
    background: var(--bg-hover);
  }
</style>
