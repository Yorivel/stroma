<script lang="ts">
  /*
   * VS Code's notification toasts (workbench/browser/parts/notifications/notificationsToasts.*, notificationsList.css,
   * notificationsViewer.ts, contrib/modernUI/.../notificationsDialogs.css, frostedGlass.css). Bottom right, the visible
   * toast 8 px from the window's right edge and 8 px above the status bar; the newest on top, at most three, 4 px apart;
   * each slides up while fading in (300 ms, CSS ease-out), then turns to frosted glass. A toast without buttons is one
   * row whose toolbar shows while it is hovered or focused; one with buttons (an action of its own, or else for
   * warnings Don't Show Again; the first button the primary one) has a row for them and always shows its toolbar. After 10 / 12 / 15 s (info /
   * warning / error) a toast hides, unless the pointer is on it or it has focus right then: its time starts over (and
   * in a background window it starts over once the window has focus again); an error with buttons never hides by
   * itself (notificationsToasts.ts:372-412, notifications.ts:636-651; checked live). Escape or Delete clears the
   * focused one.
   * They carry the workspace's placement notices (core: workspace/placement.rs), whose "Don't Show Again" is
   * remembered in Settings.toml, errors from core commands, and the interface's own messages.
   */
  import { invoke } from '@tauri-apps/api/core';
  import { prefersReducedMotion } from 'svelte/motion';
  import { easeOut } from '$lib/easing';
  import { hover } from '$lib/hover';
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

  const severity = (n: Notice): Severity => n.severity ?? 'warning';
  const shown = $derived(notices.slice(-MAX_VISIBLE).reverse());
  /** A toast's own action is its button; else warnings offer "Don't Show Again"; no other toast has buttons. */
  const hasButtons = (n: Notice) => !!n.action || severity(n) === 'warning';
  let faded = $state<Record<string, boolean>>({});
  /** The pointer is on it or it has focus. */
  const held: Record<string, boolean> = {};
  /** Each shown toast's timer. */
  const timers = new Map<string, number>();

  /** VS Code's toast motion: up from its own height below, fading in. */
  function toastIn(_node: Element) {
    return {
      duration: prefersReducedMotion.current ? 0 : SLIDE_MS,
      easing: easeOut,
      css: (t: number) => `transform: translateY(${(1 - t) * 100}%); opacity: ${t}`,
    };
  }

  function close(id: string) {
    notices = notices.filter((n) => n.id !== id);
    clearTimeout(timers.get(id));
    timers.delete(id);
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

  // Hiding by themselves (notificationsToasts.ts purgeNotification): each toast's time runs out, then it hides unless
  // held or sticky (its time starts over), or the window is in the background (starts over once it has focus).
  function expire(n: Notice) {
    const wait = () => timers.set(n.id, window.setTimeout(check, STAY_MS[severity(n)]));
    const check = () => {
      if (!document.hasFocus()) window.addEventListener('focus', wait, { once: true });
      else if (held[n.id] || (severity(n) === 'error' && hasButtons(n))) wait();
      else close(n.id);
    };
    wait();
  }
  $effect(() => {
    for (const n of shown) if (!timers.has(n.id)) expire(n);
  });
  $effect(() => () => timers.forEach((t) => clearTimeout(t)));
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
      onkeydown={(e) => (e.key === 'Escape' || e.key === 'Delete') && close(n.id)}
    >
      <div class="notification-list-item" class:expanded={hasButtons(n)}>
        <div class="main-row">
          <span class="icon codicon {ICONS[severity(n)]}"></span>
          <p class="message">{n.message}{n.suggestion ? ` ${n.suggestion}` : ''}</p>
          <div class="toolbar">
            <button
              class="icon-button"
              aria-label="Clear Notification (Del)"
              use:hover={{ text: 'Clear Notification (Del)' }}
              onclick={() => close(n.id)}
            >
              <span class="codicon codicon-close"></span>
            </button>
          </div>
        </div>
        {#if hasButtons(n)}
          <div class="details-row">
            <span class="source">Source: Stroma</span>
            <div class="buttons">
              {#if n.action}
                {@const action = n.action}
                <button
                  class="monaco-button primary"
                  onclick={() => {
                    close(n.id);
                    action.run();
                  }}>{action.label}</button
                >
              {:else}
                <button class="monaco-button primary" onclick={() => dontShowAgain(n.id)}>Don't Show Again</button>
              {/if}
            </div>
          </div>
        {/if}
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
    width: calc(min(450px, 100vw - 16px) + 10px); /* (the list's 450 px: MAX_WIDTH, notificationsToasts.ts:631-640) */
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
  /* A toast is a row of VS Code's notifications list, so it takes the list's hover fill, at once, over the glass
     (notificationsList.ts: a WorkbenchList; list.hoverBackground; checked live 2026-11-19). */
  .notification-toast:hover .notification-list-item {
    background: var(--list-hover);
  }
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) .notification-toast:hover .notification-list-item {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
  }
  /* An item (notificationsList.css, notificationsDialogs.css): 6 px 2 px, 22 px lines. */
  .notification-list-item {
    display: flex;
    flex-direction: column;
    padding: 6px 2px;
    line-height: 22px;
    cursor: pointer; /* (as VS Code's: a click focuses the toast) */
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
  /* The toolbar shows while the toast is hovered or focused, always with buttons (notificationsList.css:78-88). */
  .toolbar {
    display: none;
    margin-left: 4px;
    color: var(--fg-icon); /* (icon.foreground, as every workbench codicon: checked live) */
  }
  .notification-list-item:hover .toolbar,
  .notification-toast:focus-within .toolbar,
  .notification-list-item.expanded .toolbar {
    display: flex;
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
  /* The button (button.css:6-20, notificationsViewer.ts): the first is the primary one (VS Code's later ones are
     secondary; Stroma's toasts have one at most). */
  .monaco-button {
    margin: 0 4px 0 0;
    padding: 4px 8px;
    line-height: 16px;
    font-size: 12px;
    border: 0; /* (the primary has none: 24 px tall) */
    box-shadow: inset 0 0 0 1px var(--button-border); /* (button.border, High Contrast only: drawn inside) */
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
</style>
