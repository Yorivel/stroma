<script lang="ts">
  /*
   * VS Code's activity bar with Modern UI (workbench/browser/parts/activitybar/*, contrib/modernUI/.../activityBar.css,
   * browser/media/floatingPanels.css): its own 44 px card, 36 px items 8 px apart with 24 px icons, a 32 px rounded box
   * at the top of the open view's item (and a fainter one on hover), the badge at its lower right. Clicking the open
   * view hides or shows the side bar; a second click within 300 ms is ignored (paneCompositeBar.ts). Up / Down /
   * Home / End move between items, Enter / Space open; the item last focused is the bar's one Tab stop (actionbar.ts).
   * The gear at the bottom is VS Code's Manage: its menu opens beside it, its bottom on the gear's (measured live).
   */
  import Menu from './Menu.svelte';
  import { hover } from '$lib/hover';
  import { rove } from '$lib/keys';
  import type { MenuEntry } from '$lib/types';

  /** The views (only Mods has a side bar yet; the others come with their milestones). */
  type View = 'mods' | 'downloads' | 'conflicts' | 'saves';

  let {
    sidebarVisible = $bindable(true),
    manage,
  }: {
    /** Whether the side bar shows: clicking the open view's item hides or shows it. */
    sidebarVisible?: boolean;
    /** The Manage menu's entries (VS Code's: Command Palette, Settings, Keyboard Shortcuts, Themes...). */
    manage: MenuEntry[];
  } = $props();

  let gear = $state<HTMLButtonElement>();
  let manageMenu = $state<{ x: number; y: number; keyboard: boolean } | null>(null);
  function openManage(e: MouseEvent) {
    if (manageMenu) return void (manageMenu = null);
    const r = gear?.getBoundingClientRect();
    if (r) manageMenu = { x: r.right, y: r.bottom, keyboard: e.detail === 0 };
  }

  /** A second click this soon after the first is ignored (paneCompositeBar.ts). */
  const DOUBLE_CLICK_MS = 300;

  let active = $state<View>('mods');
  /** The item that takes the focus when Tab reaches the bar. */
  let tabStop = $state(0);

  const items: { id: View; label: string; icon: string }[] = [
    { id: 'mods', label: 'Mods', icon: 'layers' },
    { id: 'downloads', label: 'Downloads', icon: 'cloud-download' },
    { id: 'conflicts', label: 'Conflicts', icon: 'git-compare' },
    { id: 'saves', label: 'Saves', icon: 'save' },
  ];

  let lastClick = 0;
  function pick(id: View) {
    const now = performance.now();
    if (now - lastClick < DOUBLE_CLICK_MS) return; // (a double-click doesn't toggle twice)
    lastClick = now;
    if (id === active) {
      sidebarVisible = !sidebarVisible;
    } else {
      active = id;
      sidebarVisible = true;
    }
  }

  let bar = $state<HTMLElement>();

  /** Up / Down move through a group; Right, or Down past the last view, goes to the bottom group, and Up / Left from
   *  there back to the last view (activitybarPart.ts:575-597, actionbar.ts:149-153; checked live). */
  function keydown(e: KeyboardEvent) {
    const views = [...(bar?.querySelectorAll<HTMLElement>('.items:not(.global) button') ?? [])];
    const bottom = bar?.querySelector<HTMLElement>('.items.global button');
    if (e.target instanceof Element && e.target.closest('.global')) {
      if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') {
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
<nav class="activity" class:alone={!sidebarVisible} aria-label="Views" bind:this={bar} onkeydown={keydown}>
  <div class="items" role="tablist" aria-label="Active View Switcher">
    {#each items as it, i}
      <!-- (with the side bar hidden no view is open, so none is checked: checked live) -->
      <button
        class:checked={sidebarVisible && active === it.id}
        role="tab"
        aria-label={it.label}
        aria-selected={sidebarVisible && active === it.id}
        tabindex={i === tabStop ? 0 : -1}
        use:hover={{ text: it.label, placement: 'right' }}
        onfocus={() => (tabStop = i)}
        onclick={() => pick(it.id)}
      >
        <span class="indicator"></span>
        <span class="codicon codicon-{it.icon}"></span>
      </button>
    {/each}
  </div>
  <div class="items global" role="toolbar" aria-label="Manage">
    <button
      bind:this={gear}
      aria-label="Manage"
      aria-haspopup="menu"
      aria-expanded={!!manageMenu}
      use:hover={{ text: 'Manage', placement: 'right' }}
      onclick={openManage}
    >
      <span class="indicator"></span>
      <span class="codicon codicon-settings-gear"></span>
    </button>
  </div>
</nav>

{#if manageMenu}
  <Menu
    entries={manage}
    x={manageMenu.x}
    y={manageMenu.y}
    alignBottom
    selectFirst={manageMenu.keyboard}
    keep={gear}
    onclose={() => {
      manageMenu = null;
      gear?.focus();
    }}
  />
{/if}

<style>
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
  button:not(.checked):hover {
    color: var(--activity-active-fg);
  }
  button:not(.checked):hover .indicator {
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
