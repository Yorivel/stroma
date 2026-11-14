<script lang="ts">
  /*
   * VS Code's notification toasts (workbench/browser/parts/notifications/notificationsToasts.*, notificationsList.css,
   * notificationsViewer.ts, contrib/modernUI/.../notificationsDialogs.css, frostedGlass.css). Bottom right, the visible
   * toast 8 px from the window's right edge and 8 px above the status bar; the newest on top, at most three, 4 px apart;
   * each slides up while fading in (300 ms ease-out), then turns to frosted glass. A toast with buttons always shows
   * its toolbar. Toasts hide by themselves after 10 / 12 / 15 s (info / warning / error), not while the pointer is on
   * one, one has focus, or the window is in the background. Escape closes the focused one.
   * They carry the workspace's placement notices (core: workspace/placement.rs), whose "Don't Show Again" is
   * remembered in Settings.toml, errors from core commands, and the interface's own messages.
   */
  import { invoke } from '@tauri-apps/api/core';
  import { cubicOut } from 'svelte/easing';
  import { prefersReducedMotion } from 'svelte/motion';
  import { log } from '$lib/log';
  import type { Notice, Severity } from '$lib/types';

  let { notices = $bindable() }: { notices: Notice[] } = $props();

  /** At most this many toasts show at once (notificationsToasts.ts). */
  const MAX_VISIBLE = 3;
  /** How long a toast stays, by severity (notificationsToasts.ts PURGE_TIMEOUT). */
  const STAY_MS: Record<Severity, number> = { info: 10000, warning: 12000, error: 15000 };
  /** Each severity's icon (notificationsViewer.ts). */
  const ICONS: Record<Severity, string> = { info: 'codicon-info', warning: 'codicon-warning', error: 'codicon-error' };
  /** The slide-in's length (notificationsToasts.css). */
  const SLIDE_MS = 300;
  /** How often the toasts' clocks advance. */
  const TICK_MS = 250;

  const severity = (n: Notice): Severity => n.severity ?? 'warning';
  const shown = $derived(notices.slice(-MAX_VISIBLE).reverse());
  let faded = $state<Record<string, boolean>>({});
  let held = $state<Record<string, boolean>>({});
  /** The time each shown toast has left (ms), counted down while nothing holds it. */
  const left = new Map<string, number>();

  /** VS Code's toast motion: up from its own height below, fading in. */
  function toastIn(_node: Element) {
    return {
      duration: prefersReducedMotion.current ? 0 : SLIDE_MS,
      easing: cubicOut,
      css: (t: number) => `transform: translateY(${(1 - t) * 100}%); opacity: ${t}`,
    };
  }

  function close(id: string) {
    notices = notices.filter((n) => n.id !== id);
    left.delete(id);
    delete held[id];
    delete faded[id];
  }

  async function dontShowAgain(id: string) {
    close(id);
    try {
      await invoke('dismiss_notice', { id });
    } catch (e) {
      log.warn(`notice ${id}: not remembered: ${e}`);
    }
  }

  // Hiding by themselves: one clock for all toasts, each counting down only while nothing holds it (a new toast
  // doesn't restart the others').
  $effect(() => {
    let last = performance.now();
    const timer = window.setInterval(() => {
      const now = performance.now();
      const passed = now - last;
      last = now;
      if (!document.hasFocus()) return;
      for (const n of shown) {
        if (held[n.id]) continue;
        const remaining = (left.get(n.id) ?? STAY_MS[severity(n)]) - passed;
        if (remaining <= 0) close(n.id);
        else left.set(n.id, remaining);
      }
    }, TICK_MS);
    return () => clearInterval(timer);
  });
</script>

<!-- (The live region announces each new toast once; the toasts themselves have no role of their own.) -->
<div class="notifications-toasts" aria-live="polite">
  {#each shown as n (n.id)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="notification-toast"
      class:glass={faded[n.id]}
      transition:toastIn
      onintroend={() => (faded[n.id] = true)}
      onpointerenter={() => (held[n.id] = true)}
      onpointerleave={() => (held[n.id] = false)}
      onfocusin={() => (held[n.id] = true)}
      onfocusout={() => (held[n.id] = false)}
      onkeydown={(e) => e.key === 'Escape' && close(n.id)}
    >
      <div class="notification-list-item">
        <div class="main-row">
          <span class="icon codicon {ICONS[severity(n)]}"></span>
          <p class="message">{n.message}{n.suggestion ? ` ${n.suggestion}` : ''}</p>
          <div class="toolbar">
            <button class="icon-button" aria-label="Close" onclick={() => close(n.id)}>
              <span class="codicon codicon-close"></span>
            </button>
          </div>
        </div>
        <div class="details-row">
          <span class="source">Source: Stroma</span>
          <div class="buttons">
            <button class="monaco-button primary" onclick={() => close(n.id)}>OK</button>
            {#if severity(n) === 'warning'}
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
  .toolbar .icon-button {
    margin-right: 4px;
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
