<script lang="ts">
  /*
   * VS Code's activity bar with Modern UI (workbench/browser/parts/activitybar/*, contrib/modernUI/.../activityBar.css,
   * browser/media/floatingPanels.css): its own 44 px card, 36 px items 8 px apart with 24 px icons, a 32 px rounded box
   * at the top of the open view's item (and a fainter one on hover), the badge at its lower right. Clicking the open
   * view hides or shows the side bar; a second click within 300 ms is ignored (paneCompositeBar.ts). Up / Down /
   * Home / End move between items, Enter / Space open; the item last focused is the bar's one Tab stop (actionbar.ts).
   * The gear at the bottom is VS Code's Manage: its menu opens beside it, its bottom on the gear's (measured live).
   * Above it, Accounts (globalCompositeBar.ts AccountsActivityActionViewItem): the person icon, or the account's picture
   * once signed in (`img.accounts-avatar`: 1 em, round, the icon back when it can't load); its menu opens the same way.
   * The items are the side bar's view containers (src/lib/views.ts): pressed and dragged they move along it or out to
   * the panel or the secondary side bar, and a view or container dragged onto it gets an item of its own there
   * (lib/viewdrag.svelte.ts). Where it would land shows as a 2 px line in activityBar.dropBorder, the bar's width, at the
   * top of the item it goes before or the bottom of the last (activityaction.css:11-42); while dragging, items don't
   * light on hover (modernUI/activityBar.css:18).
   */
  import Menu from './Menu.svelte';
  import { menuButton } from '#lib/menubutton.ts';
  import { hover } from '#lib/hover.ts';
  import { rove } from '#lib/keys.ts';
  import type { ActivityBadge, MenuEntry } from '#lib/types.ts';
  import { viewDrag } from '#lib/viewdrag.svelte.ts';

  let {
    items,
    active = 'mods',
    onactive,
    sidebarVisible = $bindable(true),
    manage,
    badge = null,
    accountsBadge = null,
    accounts,
    avatar = null,
    right = false,
  }: {
    /** The side bar's containers, in order. */
    items: { id: string; label: string; icon: string; keybinding?: string; badge?: ActivityBadge | null }[];
    /** The open one. */
    active?: string;
    /** Another one was opened. */
    onactive: (id: string) => void;
    /** Whether the side bar shows: clicking the open view's item hides or shows it. */
    sidebarVisible?: boolean;
    /** The Manage menu's entries (VS Code's: Command Palette, Settings, Keyboard Shortcuts, Themes...). */
    manage: MenuEntry[];
    /** The Manage gear's badge (an update: VS Code's "1", or its progress icon while checking or downloading). */
    badge?: ActivityBadge | null;
    /** The Accounts item's badge (VS Code's "1" for a sign-in requested: Nexus refused the kept one). */
    accountsBadge?: ActivityBadge | null;
    /** The Accounts menu's entries (the signed-in account's submenu, or the sign-in). */
    accounts: MenuEntry[];
    /** The signed-in account's picture, if any. */
    avatar?: string | null;
    /** At the window's right edge (the side bar moved right): its corners and menus mirror. */
    right?: boolean;
  } = $props();
  /** The picture failed to load: the icon shows instead. */
  let avatarFailed = $state(false);
  $effect(() => {
    void avatar;
    avatarFailed = false;
  });

  /** The gear's name with its badge's description, as VS Code's activity titles (compositeBarActions.ts). */
  const manageTitle = $derived(badge ? `Manage - ${badge.description}` : 'Manage');
  const accountsTitle = $derived(accountsBadge ? `Accounts - ${accountsBadge.description}` : 'Accounts');

  /** An item's name, its key and what its badge counts. */
  const titleOf = ({ label, badge }: (typeof items)[number], keybinding?: string) =>
    `${label}${keybinding ? ` (${keybinding})` : ''}${badge ? ` - ${badge.description}` : ''}`;
  /** (compositeBarActions.ts: from a thousand on in thousands) */
  const shownNumber = (n: number) => (n > 999 ? `${Math.floor(n / 1000)}K${n % 1000 ? '+' : ''}` : `${n}`);

  let gear = $state<HTMLButtonElement>();
  let person = $state<HTMLButtonElement>();
  /** The open menu of the bottom group: which, its item, and where (beside the item, its bottom on the item's). */
  let globalMenu = $state<{
    of: 'accounts' | 'manage';
    item: HTMLElement;
    x: number;
    y: number;
    keyboard: boolean;
  } | null>(null);
  function openMenu(of: 'accounts' | 'manage', keyboard: boolean) {
    const wasOpen = globalMenu?.of;
    const item = of === 'manage' ? gear : person;
    globalMenu = null;
    if (wasOpen === of) return item?.focus();
    const r = item?.getBoundingClientRect();
    if (item && r) globalMenu = { of, item, x: right ? r.left : r.right, y: r.bottom, keyboard };
  }

  /** A second click this soon after the first is ignored (paneCompositeBar.ts). */
  const DOUBLE_CLICK_MS = 300;

  /** The item that takes the focus when Tab reaches the bar. */
  let tabStop = $state(0);

  /** Where a drag would land: a line at the top of item `i` (it goes before it, or after the one above), or at the
   *  bottom of the last (after it, or past it). */
  const drop = $derived(viewDrag.over?.part === 'activity' ? viewDrag.over : null);
  function line(i: number): 'top' | 'bottom' | null {
    if (!drop) return null;
    const at = drop.target ? items.findIndex((it) => it.id === drop.target) : items.length - 1;
    if (at < 0) return null;
    if (drop.target && drop.before) return at === i ? 'top' : null;
    return at === i - 1 ? 'top' : at === i && i === items.length - 1 ? 'bottom' : null;
  }

  let lastClick = 0;
  function pick(id: string) {
    const now = performance.now();
    if (now - lastClick < DOUBLE_CLICK_MS) return; // (a double-click doesn't toggle twice)
    lastClick = now;
    if (id === active) {
      sidebarVisible = !sidebarVisible;
    } else {
      onactive(id);
      sidebarVisible = true;
    }
  }

  let bar = $state<HTMLElement>();

  /** Up / Down move through a group; Right, or Down past the last view, goes to the bottom group, and Up / Left from
   *  there back to the last view (activitybarPart.ts:575-597, actionbar.ts:149-153; checked live). */
  function keydown(e: KeyboardEvent) {
    const views = [...(bar?.querySelectorAll<HTMLElement>('.items:not(.global) button') ?? [])];
    const globals = [...(bar?.querySelectorAll<HTMLElement>('.items.global button') ?? [])];
    const bottom = globals[0];
    if (e.target instanceof Element && e.target.closest('.global')) {
      const at = globals.indexOf(e.target as HTMLElement);
      if (e.key === 'ArrowDown' && at < globals.length - 1) {
        e.preventDefault();
        globals[at + 1]?.focus();
      } else if (e.key === 'ArrowUp' && at > 0) {
        e.preventDefault();
        globals[at - 1]?.focus();
      } else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') {
        e.preventDefault();
        views.at(-1)?.focus();
      }
    } else if (e.key === 'ArrowRight' || (e.key === 'ArrowDown' && document.activeElement === views.at(-1))) {
      e.preventDefault();
      bottom?.focus();
    } else rove(e, bar, '.items:not(.global) button', { orientation: 'vertical', wrap: false });
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<nav
  class={['activity', { alone: !sidebarVisible, right }]}
  aria-label="Views"
  data-part="activity"
  bind:this={bar}
  onkeydown={keydown}
>
  <div class="items views" role="tablist" aria-label="Active View Switcher" data-view-part="activity">
    {#each items as it, i (it.id)}
      <!-- (with the side bar hidden no view is open, so none is checked: checked live) -->
      <button
        class={{
          checked: sidebarVisible && active === it.id,
          'drop-top': line(i) === 'top',
          'drop-bottom': line(i) === 'bottom',
        }}
        role="tab"
        aria-label={titleOf(it)}
        aria-selected={sidebarVisible && active === it.id}
        tabindex={i === tabStop ? 0 : -1}
        data-view-id={it.id}
        {@attach hover({ text: titleOf(it, it.keybinding), placement: 'right' })}
        onfocus={() => (tabStop = i)}
        onclick={() => pick(it.id)}
        onpointerdown={(e) => viewDrag.press(e, { kind: 'container', id: it.id }, e.currentTarget, 'activity')}
      >
        <span class="indicator"></span>
        <span class="codicon codicon-{it.icon}"></span>
        {@render badgeOf(it.badge ?? null)}
      </button>
    {/each}
  </div>
  <div class="items global" role="toolbar" aria-label="Manage">
    <button
      bind:this={person}
      aria-label={accountsTitle}
      aria-haspopup="menu"
      aria-expanded={globalMenu?.of === 'accounts'}
      {@attach hover({ text: accountsTitle, placement: 'right' })}
      {@attach menuButton((_, keyboard) => openMenu('accounts', keyboard))}
    >
      <span class="indicator"></span>
      {#if avatar && !avatarFailed}
        <img
          class="accounts-avatar"
          src={avatar}
          alt=""
          aria-hidden="true"
          draggable="false"
          referrerpolicy="no-referrer"
          onerror={() => (avatarFailed = true)}
        />
      {:else}
        <span class="codicon codicon-account"></span>
      {/if}
      {@render badgeOf(accountsBadge)}
    </button>
    <button
      bind:this={gear}
      aria-label={manageTitle}
      aria-haspopup="menu"
      aria-expanded={globalMenu?.of === 'manage'}
      {@attach hover({ text: manageTitle, placement: 'right' })}
      {@attach menuButton((_, keyboard) => openMenu('manage', keyboard))}
    >
      <span class="indicator"></span>
      <span class="codicon codicon-settings-gear"></span>
      {@render badgeOf(badge)}
    </button>
  </div>
</nav>

{#snippet badgeOf(b: ActivityBadge | null)}
  {#if b}
    <span class={['badge', { 'progress-badge': b.kind === 'progress' }]} aria-hidden="true">
      <span class="badge-content">{b.kind === 'number' ? shownNumber(b.number ?? 1) : ''}</span>
    </span>
  {/if}
{/snippet}

{#if globalMenu}
  <Menu
    entries={globalMenu.of === 'manage' ? manage : accounts}
    x={globalMenu.x}
    y={globalMenu.y}
    alignBottom
    alignRight={right}
    selectFirst={globalMenu.keyboard}
    keep={globalMenu?.item}
    onclose={() => {
      // (read first: the menu asks `keep` as the focus moves, when it is closed already)
      const back = globalMenu?.item;
      globalMenu = null;
      back?.focus();
    }}
  />
{/if}

<style>
  /* The account's picture in place of the icon (globalCompositeBar.css): the icon's size (24 px), round. */
  .accounts-avatar {
    width: 24px;
    height: 24px;
    object-fit: cover;
    border-radius: 50%;
  }
  /* The gear's badge (activityaction.css:134-174, Modern UI's activityBar.css:248-257 and fontRamp.css's Label 3):
     a pill at 18 px from the top and 3 px from the right, 16 px high, 10 px semi-bold, in activityBarBadge's colours;
     the progress badge is a 16 px circle with VS Code's 13 px progress glyph (progressService.css). */
  .badge {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
    z-index: 2;
  }
  .badge-content {
    position: absolute;
    top: 18px;
    right: 3px;
    font-size: 10px;
    font-weight: 600;
    min-width: 8px;
    height: 16px;
    line-height: 16px;
    padding: 0 4px;
    border-radius: 20px;
    text-align: center;
    color: var(--activity-badge-fg);
    background: var(--activity-badge-bg);
  }
  .progress-badge .badge-content {
    min-width: unset;
    width: 16px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    line-height: 1;
    border-radius: 50%;
  }
  .progress-badge .badge-content::before {
    content: '';
    display: block;
    flex-shrink: 0;
    width: 13px;
    height: 13px;
    background-color: currentColor;
    mask: url('data:image/svg+xml;base64,PHN2ZyB3aWR0aD0iMTMiIGhlaWdodD0iMTMiIHZpZXdCb3g9IjAgMCAxMyAxMyIgeG1sbnM9Imh0dHA6Ly93d3cudzMub3JnLzIwMDAvc3ZnIj4KPHBhdGggZD0iTTQuNSA3QzQuNzc2IDcgNSA3LjIyNCA1IDcuNUM1IDcuNzc2IDQuNzc2IDggNC41IDhIMy45MDIzNEM0LjQzMTM2IDguOTEzOTEgNS40MTkwNiA5LjUgNi41IDkuNUM3LjQ4MSA5LjUgOC4zOTk5MSA5LjAxODg3IDguOTYxOTEgOC4yMTM4N0M5LjEyMDkyIDcuOTg1OTEgOS40MzMyMiA3LjkzMjg2IDkuNjU4MiA4LjA4OTg0QzkuODg1MTQgOC4yNDY4NSA5Ljk0MDE4IDguNTYwMTMgOS43ODIyMyA4Ljc4NzExQzkuMDM0MjMgOS44NTkxMSA3LjgwOCAxMC41IDYuNSAxMC41QzUuMDM0MTQgMTAuNSAzLjY5NzA2IDkuNjkzMjcgMyA4LjQzODQ4VjkuNUMzIDkuNzc2IDIuNzc2IDEwIDIuNSAxMEMyLjIyNCAxMCAyIDkuNzc2IDIgOS41VjcuNUMyIDcuMjI0IDIuMjI0IDcgMi41IDdINC41WiIgZmlsbD0id2hpdGUiLz4KPHBhdGggZD0iTTYuNSAyLjVDNy45NjU4NSAyLjUgOS4zMDI5NCAzLjMwNjc0IDEwIDQuNTYxNTJWMy41QzEwIDMuMjI0MDEgMTAuMjI0IDMuMDAwMDIgMTAuNSAzQzEwLjc3NiAzIDExIDMuMjIzMDIgMTEgMy40OTkwMlY1LjQ5OTAyQzExIDUuNzc1MDEgMTAuNzc2IDUuOTk5MDIgMTAuNSA1Ljk5OTAySDguNUM4LjIyNDAzIDUuOTk5IDguMDAwMDEgNS43NzUgOCA1LjQ5OTAyQzggNS4yMjMwNCA4LjIyNDAyIDQuOTk5MDUgOC41IDQuOTk5MDJIOS4wOTc2NkM4LjU2ODYzIDQuMDg1MTEgNy41ODA5NCAzLjQ5OTAyIDYuNSAzLjQ5OTAyQzUuNTE5MDIgMy40OTkwNCA0LjYwMDA4IDMuOTgwMTcgNC4wMzgwOSA0Ljc4NTE2QzMuODc5MDcgNS4wMTIwOCAzLjU2NTc3IDUuMDY1MTYgMy4zNDE4IDQuOTA5MThDMy4xMTQ4OCA0Ljc1MjE3IDMuMDU5ODQgNC40Mzk4NiAzLjIxNzc3IDQuMjEyODlDMy45NjU3NyAzLjE0MDkgNS4xOTIwMiAyLjUwMDAxIDYuNSAyLjVaIiBmaWxsPSJjdXJyZW50Q29sb3IiLz4KPC9zdmc+Cg==')
      no-repeat;
  }

  /* The card (floatingPanels.css:224-245, 296): 44 px border-box, 1 px border all round, rounded on the left (all
     round while the side bar is hidden). */
  .activity {
    width: var(--activity-width);
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    background: var(--activity-bg);
    border: 1px solid var(--surface-border);
    border-radius: var(--radius-l) 0 0 var(--radius-l);
  }
  .activity.right {
    border-radius: 0 var(--radius-l) var(--radius-l) 0;
  }
  .activity.alone {
    border-radius: var(--radius-l);
  }
  /* The items: 3 px in and 3 px down inside the border (floatingPanels.css:326-346), 36 px, 8 px apart. */
  .items {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 3px 0 0 3px;
  }
  .items.global {
    padding: 0 0 3px 3px;
  }
  /* (the views' group takes the room down to the bottom group: dropped there, a view goes at the end) */
  .items.views {
    flex: 1;
  }
  /* A drop's line (activityaction.css:11-42): 2 px, the bar's width inside its border, on the item's top or bottom. */
  button.drop-top::after,
  button.drop-bottom::after {
    content: '';
    position: absolute;
    z-index: 3;
    left: -3px;
    width: calc(var(--activity-width) - 2px);
    height: 2px;
    background: var(--activity-drop);
    pointer-events: none;
  }
  button.drop-top::after {
    top: 0;
  }
  button.drop-bottom::after {
    bottom: 0;
  }
  button {
    position: relative;
    width: 36px;
    height: 36px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--activity-fg);
  }
  .codicon {
    position: relative; /* (above the indicator) */
    font-size: 24px;
  }
  /* The indicator (modernUI/activityBar.css:17-45): a 32 px box 2 px in from the item's left and top, so it is
     centred on the icon. The CSS rule says top 0, but VS Code draws it 2 px down (measured live 2026-11-19,
     tools/parity/checks/activity_centre_bg.py: box 2..33 in the 36 px item, its centre on the icon's). */
  .indicator {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 32px;
    height: 32px;
    border-radius: var(--radius-s);
  }
  button.checked {
    color: var(--activity-active-fg);
  }
  button.checked .indicator {
    background: var(--activity-active-bg);
  }
  :global(html:not(.dragging-view)) button:not(.checked):hover {
    color: var(--activity-active-fg);
  }
  :global(html:not(.dragging-view)) button:not(.checked):hover .indicator {
    background: var(--activity-hover-bg);
  }
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) button.checked .indicator {
    outline: 1px solid var(--contrast-active-border);
    outline-offset: -1px;
  }
  :global(:root[data-theme$='-hc']) button:not(.checked):hover .indicator {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
    background: none; /* (its hover fill isn't drawn there: checked live) */
  }
  /* Keyboard focus (activityaction.css:68-100): a white icon and a 2 px bar on the left; on the open view a 1 px
     ring. */
  button:focus-visible {
    outline: none;
  }
  button:not(.checked):focus-visible {
    color: var(--activity-focus-fg);
  }
  button:not(.checked):focus-visible::before {
    content: '';
    position: absolute;
    left: -3px;
    top: 0;
    bottom: 0;
    border-left: 2px solid var(--focus);
  }
  button.checked:focus-visible .indicator {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
</style>
