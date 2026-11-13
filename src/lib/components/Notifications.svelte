<script lang="ts">
  /*
   * VS Code's notification toasts, bottom right above the status bar: an icon, the message, where it comes from, and
   * buttons. For now they carry the workspace's placement notices (core: workspace/placement.rs); "Don't Show Again"
   * is remembered in Settings.toml.
   */
  import { invoke } from '@tauri-apps/api/core';
  import { fade, fly } from 'svelte/transition';
  import { log } from '$lib/log';
  import type { Notice } from '$lib/types';

  let { notices = $bindable() }: { notices: Notice[] } = $props();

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
    <div
      class="toast"
      role="status"
      onkeydown={(e) => e.key === 'Escape' && close(n.id)}
      in:fly={{ y: 16, duration: 200 }}
      out:fade={{ duration: 150 }}
    >
      <div class="main">
        <span class="icon codicon codicon-warning"></span>
        <div class="text">
          <p class="message">{n.message}</p>
          <p class="suggestion">{n.suggestion}</p>
        </div>
        <button class="close" aria-label="Close" onclick={() => close(n.id)}>
          <span class="codicon codicon-close"></span>
        </button>
      </div>
      <div class="footer">
        <span class="source">Source: Strata</span>
        <span class="spacer"></span>
        <button class="secondary" onclick={() => dontShowAgain(n.id)}>Don't Show Again</button>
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
    gap: 8px;
    padding: 10px 10px 10px 12px;
    background: var(--bg-widget);
    border: 1px solid var(--border-widget);
    border-radius: var(--radius-card);
    box-shadow: 0 0 8px 2px var(--shadow);
  }
  .main {
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }
  .icon {
    margin-top: 1px;
    color: var(--warn);
  }
  .text {
    flex: 1;
    min-width: 0;
    user-select: text;
  }
  .message,
  .suggestion {
    margin: 0;
    line-height: 20px;
  }
  .suggestion {
    color: var(--fg-placeholder);
  }
  .close {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 5px;
  }
  .close:hover {
    background: var(--bg-toolbar-hover);
  }
  .footer {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: 26px;
  }
  .source {
    font-size: 12px;
    color: var(--fg-muted);
  }
  .spacer {
    flex: 1;
  }
  .footer button {
    height: 26px;
    padding: 0 12px;
    border-radius: 2px;
  }
  .primary {
    background: var(--accent-button);
    color: #fff;
  }
  .primary:hover {
    background: var(--accent-button-hover);
  }
  .secondary {
    background: #3a3d41;
    color: #fff;
  }
  .secondary:hover {
    background: #45494e;
  }
</style>
