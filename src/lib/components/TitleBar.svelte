<script lang="ts">
  /*
   * VS Code's title bar on Windows (workbench/browser/parts/titlebar/*, the command center and Modern UI's
   * titlebar.css). Three columns: the app icon and the menu bar (20 %, MenuBar.svelte), the command center centred on
   * the window (60 %, as wide as it needs), the layout toggle and the window buttons (20 %). When the window loses focus
   * everything but the window buttons dims (titlebarpart.css:150).
   * A right-click does what it does in VS Code (checked live): on the empty bar, Windows' own window menu at the pointer
   * (on the app icon, below it); on a menu title or the back / forward arrows, VS Code's title bar menu (whether the
   * menu bar, the command center, the arrows and the layout controls show); on a layout button, its own menu; on the
   * search box and the window buttons, nothing.
   */
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { hover } from '#lib/hover.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { toolbar } from '#lib/keys.ts';
  import { log } from '#lib/log.ts';
  import { unlisten } from '#lib/tauri.ts';
  import type { LayoutToggle, MenuBarMenu, MenuEntry, TitleBarShown, UpdateState } from '#lib/types.ts';
  import Logo from './Logo.svelte';
  import MenuBar from './MenuBar.svelte';

  let {
    shown = $bindable({
      'menu-bar': true,
      'command-center': true,
      navigation: true,
      'layout-controls': true,
      'hidden-layout-controls': [],
    }),
    layout = [],
    fullScreen = false,
    canGoBack = false,
    canGoForward = false,
    label = '',
    menus = [],
    onback = () => {},
    onforward = () => {},
    onsearch = () => {},
    update = { state: 'none' },
    onupdate = () => {},
    bell,
  }: {
    /** What it shows (its right-click menu's toggles; the menu bar also from Customize Layout). */
    shown?: TitleBarShown;
    /** The layout controls, in VS Code's order (Customize Layout..., then the toggles: Primary Side Bar, Panel,
     *  Secondary Side Bar). */
    layout?: LayoutToggle[];
    /** The window is in full screen: it has no buttons then. */
    fullScreen?: boolean;
    canGoBack?: boolean;
    canGoForward?: boolean;
    /** What the command center shows: VS Code shows the workspace's name, Stroma the game's. */
    label?: string;
    menus?: MenuBarMenu[];
    onback?: () => void;
    onforward?: () => void;
    /** The command center was clicked (VS Code opens Quick Open). */
    onsearch?: () => void;
    /** Where an update stands: the update button shows unless there is none. */
    update?: UpdateState;
    /** The update button was clicked (download, or restart into the update). */
    onupdate?: () => void;
    /** Toggle Notifications, when the notifications are at the top right: the bell after the layout controls
     *  (notificationsCommands.ts: MenuId.TitleBar; titlebarPart.ts puts those after the layout actions). */
    bell?: () => void;
  } = $props();

  // (the menus that don't fit go into the menu bar's last one: the title bar keeps the logo, the right part and a box
  // of this width)
  const LOGO_WIDTH = 35;
  const LEAST_BOX_WIDTH = 120;
  let barWidth = $state(0);
  let rightWidth = $state(0);
  const room = $derived(barWidth ? barWidth - LOGO_WIDTH - rightWidth - LEAST_BOX_WIDTH : Infinity);

  // The update button's label per state (updateTitleBarEntry.ts onStateChange).
  const updateLabel = $derived(
    update.state === 'downloading' ? 'Downloading...' : update.state === 'restarting' ? 'Restarting...' : 'Update',
  );

  /** A right-click menu of the title bar, where it was opened, or null. */
  /** One of the right-click menu's toggles. */
  const flip = (key: 'menu-bar' | 'command-center' | 'navigation' | 'layout-controls') => ({
    checked: shown[key],
    run: () => (shown = { ...shown, [key]: !shown[key] }),
  });
  /** VS Code's title bar menu (MenuId.TitleBarContext; its agent and browser items are VS Code's own features). */
  const titleBarEntries = (): MenuEntry[] => [
    { label: 'Menu Bar', ...flip('menu-bar') },
    { label: 'Command Center', ...flip('command-center') },
    { label: 'Navigation Controls', ...flip('navigation') },
    { label: 'Layout Controls', ...flip('layout-controls') },
  ];
  /** A layout button's own menu (its action's context menu: Hide '<it>', then the action itself). */
  const layoutEntries = (toggle: LayoutToggle): MenuEntry[] => [
    {
      label: `Hide '${toggle.label}'`,
      run: () => (shown = { ...shown, 'hidden-layout-controls': [...shown['hidden-layout-controls'], toggle.label] }),
    },
    'separator',
    { label: toggle.label, run: toggle.run },
  ];

  /** The title bar's menus; on its empty space (and the app icon), Windows' own window menu. */
  function menu(target: Element): MenuEntry[] | null {
    const on = (selector: string) => target.closest(selector) !== null;
    if (on('.controls') || on('.command-center-center')) return null;
    if (on('.menubar') || on('.command-center .action')) return titleBarEntries();
    const toggle = layout.find((t) => t.label === target.closest<HTMLElement>('.layout [data-toggle]')?.dataset.toggle);
    if (toggle) return layoutEntries(toggle);
    return null;
  }

  function windowMenu(e: MouseEvent) {
    const on = (selector: string) => e.target instanceof Element && e.target.closest(selector) !== null;
    if (on('.controls') || on('.command-center') || on('.menubar') || on('.layout')) return;
    // Windows' own window menu: at the pointer, or below the app icon (in physical pixels).
    const below = on('.app-icon')
      ? [e.clientX, e.currentTarget instanceof Element ? e.currentTarget.clientHeight : 0]
      : null;
    const at = below?.map((v) => Math.round(v * devicePixelRatio));
    invoke('show_window_menu', { at }).catch((err) => log.warn(`window menu: ${err}`));
  }

  const win = getCurrentWindow();
  let maximized = $state(false);
  $effect(() => {
    win.isMaximized().then((m) => (maximized = m));
    return unlisten(win.onResized(async () => (maximized = await win.isMaximized())));
  });

  // Windows 11 offers its window layouts over the Maximize button: a window of the core's lies over it
  // (maximize_button.rs), which takes the pointer, so it says when the button is hovered and pressed.
  let maximizeButton = $state<HTMLElement>();
  let pointer = $state<'away' | 'over' | 'pressed' | 'clicked'>('away');
  let barHeight = $state(0);
  $effect(() => unlisten(listen<typeof pointer>('maximize-button', (e) => (pointer = e.payload))));
  $effect(() => {
    void [barWidth, barHeight, maximized]; // (it moves with the window's edge, and with its zoom)
    const { left, top, width, height } = maximizeButton?.getBoundingClientRect() ?? {};
    const at = fullScreen || !width ? null : [left, top, width, height].map((v) => Math.round(v! * devicePixelRatio));
    invoke('place_maximize_button', { at }).catch((e) => log.warn(`maximize button: ${e}`));
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header
  bind:clientWidth={barWidth}
  bind:clientHeight={barHeight}
  class="titlebar"
  oncontextmenu={windowMenu}
  {@attach contextmenu(menu)}
>
  <div class="drag-region" data-tauri-drag-region></div>
  <div class="left">
    <div class="app-icon" data-tauri-drag-region><Logo /></div>
    <MenuBar {menus} hidden={!shown['menu-bar']} {room} />
  </div>

  <div class="center">
    <div class={['command-center', { hidden: !shown['command-center'] }]}>
      <span class="contents" {@attach toolbar()}>
        <button
          class={['icon-button action', { hidden: !shown.navigation }]}
          aria-label="Go back"
          {@attach hover({ text: 'Go Back' })}
          disabled={!canGoBack}
          onclick={onback}
        >
          <span class="codicon codicon-arrow-left"></span>
        </button>
        <button
          class={['icon-button action', { hidden: !shown.navigation }]}
          aria-label="Go forward"
          {@attach hover({ text: 'Go Forward' })}
          disabled={!canGoForward}
          onclick={onforward}
        >
          <span class="codicon codicon-arrow-right"></span>
        </button>
      </span>
      <!-- (a press doesn't take the focus: it goes back to the list it was in; actionViewItems.ts) -->
      <button
        class="command-center-center"
        {@attach hover({ text: `Search ${label}` })}
        onmousedown={(e) => e.preventDefault()}
        onclick={onsearch}
      >
        <span class="search-label">{label}</span>
      </button>
    </div>
  </div>

  <div class="right">
    <div class="right-content" bind:offsetWidth={rightWidth}>
      {#if update.state !== 'none'}
        <!-- (VS Code's update indicator: its own toolbar, 4 px before the layout buttons) -->
        <div class="update" {@attach toolbar()}>
          <button
            class={[
              'update-indicator',
              {
                prominent: update.state === 'available' || update.state === 'ready',
                'progress-percent': update.state === 'downloading',
                'progress-indefinite': update.state === 'restarting',
              },
            ]}
            style:--update-progress={update.state === 'downloading' ? `${update.progress}%` : undefined}
            aria-label={updateLabel}
            onclick={onupdate}
          >
            <span class="indicator-label">{updateLabel}</span>
          </button>
        </div>
      {/if}
      <div class={['layout', { hidden: !shown['layout-controls'] }]} {@attach toolbar({ label: 'Title actions' })}>
        {#each layout.filter((t) => !shown['hidden-layout-controls'].includes(t.label)) as toggle (toggle.label)}
          {const title = $derived(`${toggle.label}${toggle.key ? ` (${toggle.key})` : ''}`)}
          <button
            class="icon-button action"
            data-toggle={toggle.label}
            aria-label={title}
            aria-pressed={toggle.on}
            {@attach hover({ text: title })}
            onclick={toggle.run}
          >
            <span class="codicon codicon-{toggle.icon}{toggle.on === false ? '-off' : ''}"></span>
          </button>
        {/each}
        {#if bell}
          <button
            class="icon-button action"
            aria-label="Toggle Notifications"
            {@attach hover({ text: 'Toggle Notifications' })}
            onclick={bell}
          >
            <span class="codicon codicon-bell"></span>
          </button>
        {/if}
      </div>
      <!-- Windows' own glyphs (Segoe Fluent Icons): VS Code shows Windows' native buttons, which Tab doesn't reach. -->
      <!-- (none in full screen, titlebarpart.css:361) -->
      <div class="controls" hidden={fullScreen}>
        <button aria-label="Minimise" tabindex="-1" onclick={() => win.minimize()}>&#xE921;</button>
        <!-- (ChromeRestore / ChromeMaximize as entities, like the others: raw private-use glyphs get lost in edits) -->
        <button
          bind:this={maximizeButton}
          class={{ over: pointer === 'over' || pointer === 'clicked', pressed: pointer === 'pressed' }}
          aria-label={maximized ? 'Restore' : 'Maximise'}
          tabindex="-1"
          onclick={() => win.toggleMaximize()}
        >
          {#if maximized}&#xE923;{:else}&#xE922;{/if}
        </button>
        <!-- (the focus stays where it is: closing may be called off, where there is something to save) -->
        <button
          aria-label="Close"
          class="close"
          tabindex="-1"
          onmousedown={(e) => e.preventDefault()}
          onclick={() => win.close()}
        >
          &#xE8BB;
        </button>
      </div>
    </div>
  </div>
</header>

<style>
  /* titlebarpart.css:18-98: 35 px, line-height 22, the three columns. */
  .titlebar {
    position: relative;
    height: var(--title-height);
    flex-shrink: 0;
    display: flex;
    align-items: center;
    line-height: 22px;
    background: var(--shell);
    color: var(--title-fg);
  }
  .drag-region {
    position: absolute;
    inset: 0;
  }
  /* (never narrower than what is in them: the box between them gives way, titlebarpart.css:82-98) */
  .left,
  .right {
    min-width: min-content;
    position: relative; /* (above the drag region; the empty space in them drags through) */
    width: 20%;
    flex-grow: 2;
    height: 100%;
    display: flex;
    align-items: center;
    pointer-events: none;
  }
  .right {
    justify-content: flex-end;
  }
  .right-content {
    display: flex;
    align-items: center;
    height: 100%;
  }
  .center {
    position: relative;
    width: 60%;
    max-width: fit-content;
    min-width: 0;
    margin: 0 10px;
    height: 100%;
    display: flex;
    align-items: center;
    pointer-events: none;
  }
  /* (global: the menu bar and its menus are MenuBar's elements, which this component's scoped styles don't reach) */
  .left > :global(*),
  .right > :global(*),
  .center > :global(*) {
    pointer-events: auto;
  }
  /* The window lost focus: the contents dim, the window buttons don't (they take the colour only). */
  .left,
  .center,
  .update,
  .layout {
    opacity: var(--title-dim);
  }
  .app-icon {
    width: 35px;
    height: 100%;
    display: grid;
    place-items: center;
  }
  .app-icon :global(img) {
    pointer-events: none; /* (a press on the logo drags the window like the rest of the bar) */
  }
  .hidden {
    display: none !important;
  }
  /* Its action buttons (app.css .icon-button) show a pressed state too (style.css:355-363). */
  .action:active:enabled {
    background: var(--toolbar-active);
  }
  /* The command center (titlebarpart.css:136-251). VS Code 1.146 shows it as the chat agents' status pill in compact
     mode (chat/.../agenttitlebarstatuswidget.css, modernUI/commandCenter.css): transparent at rest with the command
     center's border, the label on the left as placeholder text (60 %). No hover fill: the pill's own :hover rule loses
     to Modern UI's `transparent !important` (checked live). Stroma has no agents, so the pill's status icons are left
     out. */
  .command-center {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  /* While the quick input is open docked over it (QuickInput.svelte), it hides, keeping its place
     (commandCenterControl.ts, titlebarpart.css:146). */
  :global(:root:has(.quick-input-widget.docked)) .command-center {
    visibility: hidden;
  }
  .command-center-center {
    display: flex;
    align-items: center;
    overflow: hidden;
    margin: 0 6px;
    padding: 0 10px;
    height: 22px;
    width: 38vw;
    max-width: 600px;
    border-radius: var(--radius-m);
    color: var(--cc-fg);
    background-color: transparent;
    border: 1px solid var(--cc-border);
    font-size: 12px;
  }
  .search-label {
    flex: 1;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    opacity: 0.6;
  }
  /* The layout toolbar (titlebarpart.css:437-456). */
  .layout {
    display: flex;
    gap: 4px;
    height: 100%;
    align-items: center;
    padding-right: 4px;
  }
  /* The window buttons: Windows 11's (VS Code shows the native ones). */
  .controls {
    display: flex;
    height: 100%;
  }
  /* While a modal is open (Modal.svelte), the window's buttons stay usable above its backdrop, dimmed as VS Code dims
     the native ones (hostService.setWindowDimmed -> dimColor): only the base colours are halved - the glyph here, the
     title bar through the backdrop below - while Windows' hover layers and the close button's red and white glyph
     stay as they are (measured on screen: tools/parity/checks/modal_window_buttons.py). */
  :global(:root[data-modal]) .controls {
    --controls-fg: color-mix(in srgb, var(--title-fg) 50%, black);
  }
  /* (above the first start's onboarding too, not dimmed there: VS Code's own buttons stay as they are over it) */
  :global(:root:is([data-modal], [data-onboarding])) .controls {
    position: relative;
    z-index: 945;
  }
  /* Windows' own caption buttons as VS Code shows them (measured live): 46 x 33 px from the window's top edge; the
     hover fades in over 150 ms and goes at once; pressed is lighter still; the glyph doesn't change (white on red). */
  .controls button {
    cursor: default;
    width: 46px;
    height: 33px;
    align-self: flex-start;
    font-family: var(--font-window-icons);
    font-size: 10px;
    color: var(--controls-fg, var(--title-fg));
  }
  .controls button:is(:hover, .over, .pressed) {
    background: var(--window-button-hover);
    transition: background-color 150ms ease-out;
  }
  .controls button:is(:active, .pressed) {
    background: var(--window-button-pressed);
  }
  .controls .close:hover {
    background: var(--close-hover);
    color: var(--close-hover-fg);
  }
  .controls .close:active {
    background: var(--close-pressed);
  }
  /* The update button (contrib/update/browser/media/updateTitleBarEntry.css, titlebarpart.css:415-418, Modern UI
     roundedCorners.css:80): 22 px, 8 px in, small text; a primary button when there is something to do, plain with a
     1 px progress line under its label while it works (a filling one with a percentage, a moving one without). */
  .update {
    margin-right: 4px;
  }
  .update-indicator {
    display: flex;
    align-items: center;
    height: 22px;
    padding: 0 8px;
    border: 1px solid transparent;
    border-radius: var(--radius-s);
    white-space: nowrap;
    font-size: 12px;
    line-height: 22px;
  }
  .update-indicator:hover {
    background: var(--toolbar-hover);
  }
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) .update-indicator:hover {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
  }
  .update-indicator.prominent {
    background: var(--button-bg);
    border-color: var(--button-bg);
    color: var(--button-fg);
  }
  .update-indicator.prominent:hover {
    background: var(--button-hover);
    border-color: var(--button-hover);
  }
  .indicator-label {
    position: relative;
  }
  .progress-percent .indicator-label::after,
  .progress-indefinite .indicator-label::after {
    content: '';
    position: absolute;
    left: 0;
    bottom: 1px;
    width: 100%;
    height: 1px;
    border-radius: 1px;
  }
  .progress-percent .indicator-label::after {
    background: linear-gradient(
      90deg,
      var(--progress) var(--update-progress, 0%),
      color-mix(in srgb, var(--progress) 25%, transparent) var(--update-progress, 0%)
    );
    transition: background 0.3s ease;
  }
  .progress-indefinite .indicator-label::after {
    background: linear-gradient(90deg, transparent 0%, var(--progress) 80%, transparent 100%);
    background-size: 200% 100%;
    animation: update-indicator-shimmer 1.5s ease-in-out infinite;
  }
  @keyframes update-indicator-shimmer {
    0% {
      background-position: 100% 0;
    }
    100% {
      background-position: -100% 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .progress-indefinite .indicator-label::after {
      animation: none;
    }
    .progress-percent .indicator-label::after {
      transition: none;
    }
  }
</style>
