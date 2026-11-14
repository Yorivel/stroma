<script lang="ts">
  /*
   * VS Code's notification toasts (workbench/browser/parts/notifications/notificationsToasts.*, notificationsList.css,
   * notificationsViewer.ts, contrib/modernUI/.../notificationsDialogs.css, frostedGlass.css). Bottom right, the visible
   * toast 8 px from the window's right edge and 8 px above the status bar; the newest on top, at most three, 4 px apart;
   * each slides up while fading in (300 ms ease-out), then turns to frosted glass. A toast with buttons always shows
   * its toolbar. Toasts hide by themselves after 10 / 12 / 15 s (info / warning / error), not while the pointer is on
   * one, one has focus, or the window is in the background. Escape closes the focused one.
   * They carry the workspace's placement notices (core: workspace/placement.rs), whose "Don't Show Again" is
   * remembered in Settings.toml, and errors from core commands.
   */
  import { invoke } from '@tauri-apps/api/core';
  import { cubicOut } from 'svelte/easing';
  import { log } from '$lib/log';
  import type { Notice } from '$lib/types';

  let { notices = $bindable() }: { notices: Notice[] } = $props();

  const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  /** At most this many toasts show at once (notificationsToasts.ts). */
  const MAX_VISIBLE = 3;
  /** How long a toast stays, by severity (notificationsToasts.ts PURGE_TIMEOUT). */
  const STAY_MS = { info: 10000, warning: 12000, error: 15000 };

  const shown = $derived(notices.slice(-MAX_VISIBLE).reverse());
  let faded = $state<Record<string, boolean>>({});
  let held = $state<Record<string, boolean>>({});

  /** VS Code's toast motion: up from its own height below, fading in. */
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

  // Hiding by themselves: each toast's clock runs only while nothing holds it.
  $effect(() => {
    const timers = shown.map((n) => {
      const stay = STAY_MS[n.error ? 'error' : n.info ? 'info' : 'warning'];
      let left = stay;
      let last = performance.now();
      return window.setInterval(() => {
        const now = performance.now();
        if (!held[n.id] && document.hasFocus()) left -= now - last;
        last = now;
        if (left <= 0) close(n.id);
      }, 250);
    });
    return () => timers.forEach(clearInterval);
  });
</script>

<div class="notifications-toasts" aria-live="polite">
  {#each shown as n (n.id)}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      class="notification-toast"
      class:glass={faded[n.id]}
      role="status"
      transition:slide
      onintroend={() => (faded[n.id] = true)}
      onpointerenter={() => (held[n.id] = true)}
      onpointerleave={() => (held[n.id] = false)}
      onfocusin={() => (held[n.id] = true)}
      onfocusout={() => (held[n.id] = false)}
      onkeydown={(e) => e.key === 'Escape' && close(n.id)}
    >
      <div class="notification-list-item">
        <div class="main-row">
          <span class="icon codicon {n.error ? 'codicon-error' : n.info ? 'codicon-info' : 'codicon-warning'}"></span>
          <p class="message">{n.message}{n.suggestion ? ` ${n.suggestion}` : ''}</p>
          <div class="toolbar">
            <button aria-label="Close" onclick={() => close(n.id)}><span class="codicon codicon-close"></span></button>
          </div>
        </div>
        <div class="details-row">
          <span class="source">Source: Stroma</span>
          <div class="buttons">
            <button class="monaco-button primary" onclick={() => close(n.id)}>OK</button>
            {#if !n.error && !n.info}
              <button class="monaco-button secondary" onclick={() => dontShowAgain(n.id)}>Don't Show Again</button>
            {/if}
          </div>
        </div>
      </div>
    </div>
  {/each}
</div>

<style>
  /* The container (notificationsDialogs.css): 4 px less than the toast's place, which each toast's margin adds back. */
  .notifications-toasts {
    position: fixed;
    right: 4px;
    bottom: calc(var(--status-height) + 4px);
    z-index: 900;
    display: flex;
    flex-direction: column;
    width: min(450px, calc(100vw - 8px));
  }
  .notification-toast {
    position: relative;
    margin: 4px 4px 0;
    background: var(--widget-bg);
    border: 1px solid var(--widget-border);
    border-radius: var(--radius-l);
    box-shadow: var(--shadow-lg);
    overflow: hidden;
  }
  .notification-toast:last-child {
    margin-bottom: 4px;
  }
  /* An item (notificationsList.css, notificationsDialogs.css): 6 px 2 px, 22 px lines. */
  .notification-list-item {
    display: flex;
    flex-direction: column;
    padding: 6px 2px;
    line-height: 22px;
  }
  .main-row {
    display: flex;
    align-items: flex-start;
  }
  .icon {
    flex: none;
    width: 16px;
    height: 22px;
    margin: 0 8px 0 6px;
    display: flex;
    align-items: center;
    font-size: 16px;
    color: var(--warning);
  }
  .icon.codicon-info {
    color: var(--info);
  }
  .icon.codicon-error {
    color: var(--error);
  }
  .message {
    flex: 1;
    min-width: 0;
    margin: 0;
    user-select: text;
  }
  .toolbar {
    display: flex;
    margin-left: 4px;
  }
  .toolbar button {
    width: 22px;
    height: 22px;
    margin-right: 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--radius-m);
  }
  .toolbar button:hover {
    background: var(--toolbar-hover);
  }
  .details-row {
    display: flex;
    align-items: center;
    padding-left: 5px;
    margin-top: 10px;
  }
  .source {
    flex: 1;
    min-width: 0;
    margin-left: 24px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    color: var(--fg-description);
  }
  .buttons {
    display: flex;
  }
  /* Buttons (button.css:6-20, notificationsViewer.ts): the first primary, the rest secondary. */
  .monaco-button {
    margin: 0 4px 0 0;
    padding: 4px 8px;
    line-height: 16px;
    font-size: 12px;
    border: 1px solid transparent;
    border-radius: var(--radius-s);
    white-space: nowrap;
  }
  .primary {
    background: var(--button-bg);
    color: var(--button-fg);
  }
  .primary:hover {
    background: var(--button-hover);
  }
  .secondary {
    background: var(--button-secondary-bg);
    border-color: var(--button-secondary-border);
    color: var(--fg);
  }
  .secondary:hover {
    background: var(--button-secondary-hover);
  }
</style>
