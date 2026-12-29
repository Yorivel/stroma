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
   * focused one; Escape hides every toast (the notifications stay in the centre).
   * The notification centre (notificationsCenter.ts, notificationsCenter.css, Modern UI's notificationsDialogs.css,
   * fontRamp.css, frostedGlass.css): where the toasts show, 8 px from the side and 36 px from the bottom (32 without
   * the status bar; 36 from the top at the top right), as wide as a toast, frosted glass with 8 px corners. A 35 px
   * header (the title, then Clear All Notifications, Configure Do Not Disturb..., Configure Notifications
   * Position... and Hide Notifications), then every notification, newest first, in the toasts' rows, 1 px apart, at
   * most 400 px before it scrolls. Opening it hides the toasts and focuses the first row (Up / Down / Home / End move,
   * Delete clears one, Escape closes it); it closes once it is empty. Do Not Disturb (State.toml): only errors show
   * as toasts. The model is shared with the bell: #lib/notifications.svelte.ts.
   * They carry the libraries' placement notices (core: user_data/placement.rs), whose "Don't Show Again" is
   * remembered in Settings.toml, errors from core commands, and the interface's own messages.
   */
  import { invoke } from '@tauri-apps/api/core';
  import { tick } from 'svelte';
  import { prefersReducedMotion } from 'svelte/motion';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { copyText } from '#lib/dom.ts';
  import { focusContent, holdFocus } from '#lib/focus.ts';
  import { menuButton } from '#lib/menubutton.ts';
  import Menu from './Menu.svelte';
  import { easeOut } from '#lib/easing.ts';
  import { hover } from '#lib/hover.ts';
  import { rove, toolbar } from '#lib/keys.ts';
  import { log } from '#lib/log.ts';
  import { severityOf, type NotificationsModel, type NotificationsPosition } from '#lib/notifications.svelte.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import type { MenuEntry, Notice, NoticeAction, Severity } from '#lib/types.ts';

  let {
    model,
    position,
    statusBar,
    onposition,
    onmod,
  }: {
    model: NotificationsModel;
    position: NotificationsPosition;
    /** The status bar shows (the toasts and the centre sit above it). */
    statusBar: boolean;
    /** Configure Notifications Position...: one picked (the setting). */
    onposition: (position: NotificationsPosition) => void;
    /** A mod of an expanded notification clicked: its row in the mod list. */
    onmod: (name: string) => void;
  } = $props();

  /** At most this many toasts show at once (notificationsToasts.ts). */
  const MAX_VISIBLE = 3;
  /** How long a toast stays, by severity (notificationsToasts.ts PURGE_TIMEOUT). */
  const STAY_MS: Record<Severity, number> = { info: 10000, warning: 12000, error: 15000 };
  /** Each severity's icon (notificationsViewer.ts). */
  const ICONS: Record<Severity, string> = { info: 'codicon-info', warning: 'codicon-warning', error: 'codicon-error' };
  /** The slide-in's length (notificationsToasts.css). */
  const SLIDE_MS = 300;
  /** The positions, as Configure Notifications Position... lists them (notificationsCommands.ts). */
  const POSITIONS: [NotificationsPosition, string][] = [
    ['bottom-right', 'Bottom Right'],
    ['bottom-left', 'Bottom Left'],
    ['top-right', 'Top Right'],
  ];

  const byId = (id: string) => model.all.find((n) => n.id === id);
  const shown = $derived(
    model.toasts
      .slice(-MAX_VISIBLE)
      .reverse()
      .map(byId)
      .filter((n) => !!n),
  );
  /** The centre's rows: newest first (the model adds at the top). */
  const rows = $derived(model.all.toReversed());
  /** A toast's own actions are its buttons; else warnings offer "Don't Show Again"; no other toast has buttons. */
  const hasButtons = (n: Notice) => !!n.actions?.length || severityOf(n) === 'warning';
  /** The notifications expanded to the mods they are about (notificationsViewItem `toggle`). */
  let expanded = $state<Record<string, boolean>>({});
  const isExpanded = (n: Notice) => expanded[n.id] ?? !!n.open;
  /** It has more to show: its mods, or a row for each of what it gathers. */
  const hasMore = (n: Notice) => !!n.mods?.length || !!n.rows?.length;
  /** A click on the message expands it (VS Code: a double-click), unless it ended a text selection. */
  function toggle(n: Notice) {
    if (hasMore(n) && !getSelection()?.toString()) expanded[n.id] = !isExpanded(n);
  }
  /** A row's button; the notification keeps the keyboard when the row goes with it. */
  async function runOnRow(e: MouseEvent, action: NoticeAction) {
    const button = e.currentTarget as HTMLElement;
    const item = button.closest<HTMLElement>(`${TOASTS}, ${ROWS}`);
    const had = document.activeElement === button;
    action.run();
    await tick();
    if (had && !button.isConnected && item?.isConnected) item.focus();
  }
  let faded = $state<Record<string, boolean>>({});
  /** The pointer is on it or it has focus. */
  const held: Record<string, boolean> = {};
  /** Each shown toast's timer. */
  const timers = new Map<string, number>();

  /** VS Code's toast motion: up from its own height below (in from the right at the top right), fading in. */
  function toastIn(_node: Element) {
    const slide = position === 'top-right' ? 'translateX' : 'translateY';
    return {
      duration: prefersReducedMotion.current ? 0 : SLIDE_MS,
      easing: easeOut,
      css: (t: number) => `transform: ${slide}(${(1 - t) * 100}%); opacity: ${t}`,
    };
  }

  /** A notification's own button ran, or Don't Show Again: it is cleared. */
  async function dontShowAgain(id: string) {
    model.clear(id);
    try {
      await invoke('dismiss_notice', { id });
    } catch (e) {
      log.warn(`notice ${id}: not remembered: ${e}`);
    }
  }

  // Hiding by themselves (notificationsToasts.ts purgeNotification): each toast's time runs out, then it hides unless
  // held or sticky (its time starts over), or the window is in the background (starts over once it has focus). The
  // notification stays in the centre.
  function expire(n: Notice) {
    const wait = () => timers.set(n.id, window.setTimeout(check, STAY_MS[severityOf(n)]));
    const check = () => {
      if (!document.hasFocus()) window.addEventListener('focus', wait, { once: true });
      else if (
        held[n.id] ||
        (hasMore(n) && isExpanded(n)) ||
        (severityOf(n) === 'error' && hasButtons(n)) ||
        byId(n.id)?.progress !== undefined
      )
        wait();
      else model.hideToast(n.id);
    };
    wait();
  }
  $effect(() => {
    const ids = new Set(shown.map((n) => n.id));
    for (const n of shown) if (!timers.has(n.id)) expire(n);
    for (const [id, timer] of timers)
      if (!ids.has(id)) {
        clearTimeout(timer);
        timers.delete(id);
        delete held[id];
        delete faded[id];
      }
  });
  $effect(() => () => timers.forEach((t) => clearTimeout(t)));

  // --- The centre
  let list = $state<HTMLElement>();
  let centre = $state<HTMLElement>();
  const ROWS = '.notification-row';
  /** The row that is the list's one Tab stop (the one focused last), as a list widget's. */
  let current = $state(0);

  // Showing focuses the first row, also when it already shows (notificationsCenter.ts show: focusFirst); closing
  // hands the focus back to what had it.
  $effect(() => {
    void model.shown;
    current = 0;
    tick().then(() => list?.querySelector<HTMLElement>(ROWS)?.focus());
  });
  $effect(() => {
    if (model.centreVisible) {
      const giveBack = holdFocus();
      const own = centre;
      return () => {
        giveBack(own);
        menu = null;
      };
    }
  });

  /** Delete clears the focused row; the focus stays at its place in the list. */
  async function clearRow(id: string) {
    const at = rows.findIndex((n) => n.id === id);
    model.clear(id);
    await tick();
    const left = [...(list?.querySelectorAll<HTMLElement>(ROWS) ?? [])];
    left[Math.min(at, left.length - 1)]?.focus();
  }

  const textOf = (n: Notice) => (n.suggestion ? `${n.message} ${n.suggestion}` : n.message);
  /** Right-click, and Ctrl+C on a row (notificationsList.ts: Copy Text). */
  const noticeMenu = (n: Notice) => (): MenuEntry[] => [
    { label: 'Copy Text', keybinding: 'Ctrl+C', run: () => void copyText(textOf(n)) },
    ...(n.progress === undefined
      ? [{ label: 'Clear Notification', keybinding: 'Del', run: () => model.clear(n.id) }]
      : []),
  ];
  /** Ctrl+C on a row or a toast, unless text in it is selected; whether it was that. */
  function copyKey(e: KeyboardEvent, n: Notice): boolean {
    if (!e.ctrlKey || e.shiftKey || e.altKey || e.key.toLowerCase() !== 'c' || getSelection()?.toString()) return false;
    e.preventDefault();
    void copyText(textOf(n));
    return true;
  }

  // --- The toasts with the keyboard (notificationsCommands.ts focusToasts, focusNextToast...)
  let toasts = $state<HTMLElement>();
  const TOASTS = '.notification-toast';
  /** Focuses the newest toast; whether one shows. */
  export function focusToasts(): boolean {
    const first = toasts?.querySelector<HTMLElement>(TOASTS);
    first?.focus();
    return !!first;
  }
  function toastKeydown(e: KeyboardEvent, n: Notice) {
    if (e.target === e.currentTarget && copyKey(e, n)) return;
    if (e.key === 'Delete' || e.key === 'Escape') {
      e.preventDefault();
      // (now: the toast keeps the focus while it fades out, and then it is gone. The one after it, else the one before:
      // notificationsToasts.ts removeToast)
      const others = [...(toasts?.querySelectorAll<HTMLElement>(TOASTS) ?? [])];
      const at = others.indexOf(e.currentTarget as HTMLElement);
      const next = e.key === 'Delete' ? (others[at + 1] ?? others[at - 1]) : undefined;
      if (e.key === 'Delete') model.clear(n.id);
      else model.hideToasts();
      if (next) next.focus();
      else focusContent();
    } else if (e.target !== e.currentTarget) return;
    else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      toggle(n);
    } else rove(e, toasts, TOASTS, { orientation: 'vertical', wrap: false, start: 'first' });
  }

  function rowKeydown(e: KeyboardEvent, n: Notice) {
    if (e.target !== e.currentTarget || copyKey(e, n)) return;
    if (e.key === 'Delete') clearRow(n.id);
    else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      toggle(n);
    } else rove(e, list, ROWS, { orientation: 'vertical', wrap: false, start: 'first' });
  }

  function centreKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && !menu) {
      e.stopPropagation();
      model.hide();
    }
  }

  /** Escape that nothing else used (a list clears its selection first): the centre closes, or the toasts go
   *  (notificationsCommands.ts:238-250). What uses Escape says so with `preventDefault`. */
  function windowKeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented) return;
    if (model.centreVisible) model.hide();
    else model.hideToasts();
  }

  // The header's drop-downs (DropdownMenuActionViewItem: under the button, above it when there's no room).
  let menu = $state<{ entries: MenuEntry[]; x: number; y: number; above: number; keyboard: boolean } | null>(null);
  function openMenu(button: HTMLElement, keyboard: boolean, entries: () => MenuEntry[]) {
    if (menu) {
      menu = null;
      return;
    }
    const r = button.getBoundingClientRect();
    menu = { entries: entries(), x: r.left, y: r.bottom, above: r.top, keyboard };
  }
  const doNotDisturbEntries = (): MenuEntry[] => [
    {
      label: model.doNotDisturb ? 'Disable Do Not Disturb Mode' : 'Enable Do Not Disturb Mode',
      run: () => model.setDoNotDisturb(!model.doNotDisturb),
    },
  ];
  const positionEntries = (): MenuEntry[] =>
    POSITIONS.map(([value, label]) => ({ label, checked: position === value, run: () => onposition(value) }));
</script>

<svelte:window onkeydown={windowKeydown} />

{#snippet item(n: Notice, clear: () => void)}
  <div class={['notification-list-item', { expanded: hasButtons(n) || hasMore(n) }]}>
    <div class="main-row">
      <span class="icon codicon {ICONS[severityOf(n)]}"></span>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
      <!-- (the keyboard has the chevron, and Enter on the centre's row) -->
      <p class="message" onclick={() => toggle(n)}>{n.message}{n.suggestion ? ` ${n.suggestion}` : ''}</p>
      <div class="toolbar">
        {#if hasMore(n)}
          {const label = $derived(isExpanded(n) ? 'Collapse Notification' : 'Expand Notification')}
          <button
            class="icon-button"
            tabindex="-1"
            aria-label={label}
            aria-expanded={isExpanded(n)}
            {@attach hover({ text: label })}
            onclick={() => (expanded[n.id] = !isExpanded(n))}
          >
            <span class="codicon codicon-chevron-{isExpanded(n) ? 'down' : 'up'}"></span>
          </button>
        {/if}
        {#if n.progress === undefined}<button
            class="icon-button"
            tabindex="-1"
            aria-label="Clear Notification (Del)"
            {@attach hover({ text: 'Clear Notification (Del)' })}
            onclick={clear}
          >
            <span class="codicon codicon-close"></span>
          </button>{/if}
      </div>
    </div>
    {#if isExpanded(n) && n.mods?.length}
      <div class="mods" {@attach scrollbar()}>
        {#each n.mods as name, i (i)}
          <button class="mod" onclick={() => onmod(name)}>{name}</button>
        {/each}
      </div>
    {/if}
    {#if isExpanded(n) && n.rows?.length}
      <!-- (not read out at every step: the message says how far all of them are) -->
      <div class="mods" role="list" aria-label="Downloads" aria-live="off" {@attach scrollbar()}>
        {#each n.rows as row (row.key)}
          <div class="gathered" role="listitem">
            <span class="name" {@attach hover({ text: row.name, whenCut: true })}>{row.name}</span>
            <span class={['detail', row.state]}>
              {#if row.state === 'done'}<span class="codicon codicon-check"></span>{/if}{row.detail}
            </span>
            <span class="row-actions">
              <!-- (by place: Pause turns into Resume under the focus) -->
              {#each row.actions ?? [] as action, i (i)}
                <button
                  class="icon-button"
                  aria-label="{action.label}: {row.name}"
                  {@attach hover({ text: action.label })}
                  onclick={(e) => runOnRow(e, action)}
                >
                  <span class="codicon codicon-{action.icon}"></span>
                </button>
              {/each}
            </span>
            {#if row.progress !== undefined}
              <div class="row-progress">
                <div
                  class={['progress-bit', { busy: row.progress === null }]}
                  style:width="{(row.progress ?? 0) * 100}%"
                ></div>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
    {#if hasButtons(n)}
      <div class="details-row">
        <span class="source">Source: Stroma</span>
        <div class="buttons">
          {#each n.actions ?? [] as action, i (i)}
            <button
              class={['monaco-button', i ? 'secondary' : 'primary']}
              onclick={() => {
                if (!action.keeps) model.clear(n.id);
                action.run();
              }}
            >
              {action.label}
            </button>
          {:else}
            <button class="monaco-button primary" onclick={() => dontShowAgain(n.id)}>Don't Show Again</button>
          {/each}
        </div>
      </div>
    {/if}
    {#if n.progress !== undefined}
      <!-- (VS Code's discrete progress bar along the bottom: progressbar.css, 2 px, progressBar.background) -->
      <div
        class="monaco-progress-container"
        role="progressbar"
        aria-label="Progress"
        aria-valuemin="0"
        aria-valuemax="100"
        aria-valuenow={n.progress === null ? undefined : Math.round(n.progress * 100)}
      >
        <div class={['progress-bit', { busy: n.progress === null }]} style:width="{(n.progress ?? 0) * 100}%"></div>
      </div>
    {/if}
  </div>
{/snippet}

<!-- (The live region announces each new toast once; the toasts themselves have no role of their own.) -->
<div
  class="notifications-toasts {position}"
  style:--notifications-inset={statusBar ? '36px' : '32px'}
  aria-live="polite"
  bind:this={toasts}
>
  {#each shown as n (n.id)}
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_no_noninteractive_tabindex -->
    <div
      class={['notification-toast', { glass: faded[n.id] }]}
      transition:toastIn
      onintroend={() => (faded[n.id] = true)}
      onpointerenter={() => (held[n.id] = true)}
      onpointerleave={() => (held[n.id] = false)}
      onfocusin={() => (held[n.id] = true)}
      onfocusout={() => (held[n.id] = false)}
      onkeydown={(e) => toastKeydown(e, n)}
      tabindex="0"
      {@attach contextmenu(noticeMenu(n))}
    >
      {@render item(n, () => model.clear(n.id))}
    </div>
  {/each}
</div>

{#if model.centreVisible}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="notifications-center glass {position}"
    style:--notifications-inset={statusBar ? '36px' : '32px'}
    bind:this={centre}
    onkeydown={centreKeydown}
  >
    <div class="header">
      <span class="title">{model.all.length ? 'Notifications' : 'No new notifications'}</span>
      <div class="header-toolbar" {@attach toolbar({ label: 'Notification Center Actions' })}>
        <button
          class="icon-button"
          aria-label="Clear All Notifications"
          {@attach hover({ text: 'Clear All Notifications' })}
          disabled={!model.clearable}
          onclick={() => model.clearAll()}
        >
          <span class="codicon codicon-clear-all"></span>
        </button>
        <button
          class={['icon-button', { active: menu?.entries.length === 1 }]}
          aria-label="Configure Do Not Disturb..."
          aria-haspopup="menu"
          {@attach hover({ text: 'Configure Do Not Disturb...' })}
          {@attach menuButton((b, keyboard) => openMenu(b, keyboard, doNotDisturbEntries))}
        >
          <span class="codicon codicon-bell-slash"></span>
        </button>
        <button
          class={['icon-button', { active: menu?.entries.length === POSITIONS.length }]}
          aria-label="Configure Notifications Position..."
          aria-haspopup="menu"
          {@attach hover({ text: 'Configure Notifications Position...' })}
          {@attach menuButton((b, keyboard) => openMenu(b, keyboard, positionEntries))}
        >
          <span class="codicon codicon-arrow-swap"></span>
        </button>
        <button
          class="icon-button"
          aria-label="Hide Notifications (Escape)"
          {@attach hover({ text: 'Hide Notifications (Escape)' })}
          onclick={() => model.hide()}
        >
          <span class="codicon codicon-chevron-{position === 'top-right' ? 'up' : 'down'}"></span>
        </button>
      </div>
    </div>
    {#if rows.length}
      <div class="list" role="list" aria-label="Notifications Center" bind:this={list} {@attach scrollbar()}>
        {#each rows as n, i (n.id)}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
          <div
            class="notification-row"
            role="listitem"
            tabindex={i === Math.min(current, rows.length - 1) ? 0 : -1}
            onfocus={() => (current = i)}
            onkeydown={(e) => rowKeydown(e, n)}
            {@attach contextmenu(noticeMenu(n))}
          >
            {@render item(n, () => model.clear(n.id))}
          </div>
        {/each}
      </div>
    {/if}
  </div>
  {#if menu}
    <Menu
      entries={menu.entries}
      x={menu.x}
      y={menu.y}
      above={menu.above}
      selectFirst={menu.keyboard}
      onclose={() => (menu = null)}
    />
  {/if}
{/if}

<style>
  /* The container (notificationsDialogs.css): 4 px less than the toast's place (8 px from the side, 36 px from the
     bottom, 32 without the status bar; 36 px from the top at the top right), which each toast's margin adds back. */
  .notifications-toasts {
    position: fixed;
    right: 4px;
    bottom: calc(var(--notifications-inset) - 4px);
    z-index: 900;
    display: flex;
    flex-direction: column;
    width: calc(min(450px, 100vw - 16px) + 10px); /* (the list's 450 px: MAX_WIDTH, notificationsToasts.ts:631-640) */
  }
  .notifications-toasts.bottom-left {
    right: auto;
    left: 4px;
  }
  .notifications-toasts.top-right {
    bottom: auto;
    top: 32px;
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
  .notification-toast:hover .notification-list-item,
  .notification-row:hover .notification-list-item {
    background: var(--list-hover);
  }
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) .notification-toast:hover .notification-list-item,
  :global(:root[data-theme$='-hc']) .notification-row:hover .notification-list-item {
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
    position: relative;
  }
  /* A task's progress, along the item's bottom edge (measured live: 2 px, the toast's width). */
  .monaco-progress-container {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    overflow: hidden;
  }
  .progress-bit {
    height: 100%;
    background: var(--progress);
  }
  /* (how far isn't known: VS Code's infinite bar, app.css) */
  .progress-bit.busy {
    width: 2% !important;
    animation: progress-running 4s linear infinite;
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
    overflow-wrap: anywhere; /* (a path has nowhere to break; VS Code cuts its one line off, this shows all of it) */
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
  .notification-row:focus-within .toolbar,
  .notification-list-item.expanded .toolbar {
    display: flex;
  }
  .toolbar .icon-button {
    margin-right: 4px;
  }
  /* The mods it is about, under the message (not VS Code's): links as a message's, ten rows before they scroll. */
  .mods {
    position: relative;
    max-height: 220px;
    margin: 4px 4px 0 30px;
    overflow: hidden;
  }
  .mod {
    display: block;
    max-width: 100%;
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg-link);
    font: inherit;
    line-height: 22px;
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    cursor: pointer;
  }
  .mod:hover {
    text-decoration: underline;
  }
  /* One of those it gathers (not VS Code's, #143): its name, how far it is, its buttons, and its progress below as
     thin as the notification's own. */
  .gathered {
    position: relative;
    display: grid;
    grid-template-columns: minmax(64px, 1fr) auto 48px;
    column-gap: 8px;
    align-items: start;
    padding: 2px 0 4px;
  }
  .gathered .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .gathered .detail {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--fg-description);
    overflow-wrap: anywhere;
  }
  .gathered .detail.failed {
    color: var(--fg-error);
  }
  .gathered .detail .codicon {
    font-size: 14px;
  }
  .row-actions {
    display: flex;
    justify-content: flex-end;
    color: var(--fg-icon);
  }
  .row-progress {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    overflow: hidden;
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
  /* The buttons (app.css .monaco-button, notificationsViewer.ts): the first is the primary one (VS Code's later ones
     are secondary; Stroma's toasts have one at most). */
  .monaco-button {
    margin: 0 4px 0 0;
  }

  /* The centre (notificationsCenter.css, notificationsDialogs.css): where a toast shows, as wide as one (452 px with
     its border), frosted glass, 8 px corners; above the toasts' layer, below menus. */
  .notifications-center {
    position: fixed;
    right: 8px;
    bottom: var(--notifications-inset);
    z-index: 910;
    width: calc(min(450px, 100vw - 16px) + 2px);
    border: 1px solid var(--widget-border);
    border-radius: var(--radius-l);
    box-shadow: var(--shadow-lg);
    overflow: hidden;
  }
  .notifications-center.bottom-left {
    right: auto;
    left: 8px;
  }
  .notifications-center.top-right {
    bottom: auto;
    top: 36px;
  }
  /* The header: 35 px, padding 8 px / 2 px, its own background; the title 12 px semibold (fontRamp.css label1). */
  .header {
    display: flex;
    align-items: center;
    height: 35px;
    padding: 0 2px 0 8px;
    background: var(--notifications-header-bg);
  }
  .title {
    font-size: 12px;
    font-weight: 600;
  }
  .header-toolbar {
    flex: 1;
    display: flex;
    justify-content: flex-end;
  }
  /* Its actions 4 px apart, 4 px after the last (notificationsActions.css), as the rows' toolbar. */
  .header-toolbar .icon-button {
    margin-right: 4px;
  }
  /* The list: at most 400 px (MAX_DIMENSIONS), less what the window leaves (layout: the header, both bars, 12 px above
     and below); the rows 1 px apart (notifications.border); the focused one outlined (list.focusOutline). */
  .list {
    max-height: min(400px, 100vh - 35px - var(--title-height) - var(--status-height) - 24px);
    overflow: hidden;
    position: relative;
  }
  .notification-row:not(:last-child) {
    border-bottom: 1px solid var(--notifications-border);
  }
  .notification-row:focus {
    outline: none;
  }
  /* The last row takes the centre's bottom corners (notificationsCenter.css), so its focus outline and hover follow
     the rounding instead of being clipped by it. */
  .notification-row:last-child,
  .notification-row:last-child .notification-list-item {
    border-radius: 0 0 var(--radius-l) var(--radius-l);
  }
  .notification-row:focus-visible .notification-list-item,
  .notification-row:focus .notification-list-item {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  @media (prefers-reduced-motion: reduce) {
    .progress-bit.busy {
      animation: none;
    }
  }
</style>
