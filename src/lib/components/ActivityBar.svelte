<script lang="ts">
  /*
   * VS Code's activity bar with Modern UI (workbench/browser/parts/activitybar/*, contrib/modernUI/.../activityBar.css,
   * browser/media/floatingPanels.css): its own 44 px card, 36 px items 8 px apart with 24 px icons, a 32 px rounded box
   * at the top of the open view's item (and a fainter one on hover), the badge at its lower right. Clicking the open
   * view hides or shows the side bar; a second click within 300 ms is ignored (paneCompositeBar.ts). Up / Down /
   * Home / End move between items, Enter / Space open (actionbar.ts).
   */
  import { hover } from '$lib/hover';
  import type { View } from '$lib/types';

  let {
    active = $bindable('mods'),
    sidebarVisible = $bindable(true),
    downloads = 0,
  }: { active?: View; sidebarVisible?: boolean; downloads?: number } = $props();

  const items: { id: View; label: string; icon: string }[] = [
    { id: 'mods', label: 'Mods', icon: 'layers' },
    { id: 'downloads', label: 'Downloads', icon: 'cloud-download' },
    { id: 'conflicts', label: 'Conflicts', icon: 'git-compare' },
    { id: 'saves', label: 'Saves', icon: 'save' },
  ];

  let lastClick = 0;
  function pick(id: View) {
    const now = performance.now();
    if (now - lastClick < 300) return; // (a double-click doesn't toggle twice)
    lastClick = now;
    if (id === active) {
      sidebarVisible = !sidebarVisible;
    } else {
      active = id;
      sidebarVisible = true;
    }
  }

  let bar = $state<HTMLElement>();
  function keydown(e: KeyboardEvent) {
    const buttons = [...(bar?.querySelectorAll<HTMLButtonElement>('button') ?? [])];
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (at < 0) return;
    const to =
      e.key === 'ArrowDown'
        ? (at + 1) % buttons.length
        : e.key === 'ArrowUp'
          ? (at - 1 + buttons.length) % buttons.length
          : e.key === 'Home'
            ? 0
            : e.key === 'End'
              ? buttons.length - 1
              : -1;
    if (to < 0) return;
    e.preventDefault();
    buttons[to].focus();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<nav class="activity" class:alone={!sidebarVisible} aria-label="Views" bind:this={bar} onkeydown={keydown}>
  <div class="items">
    {#each items as it, i}
      <button
        class:checked={active === it.id}
        aria-label={it.label}
        aria-pressed={active === it.id}
        tabindex={i === 0 ? 0 : -1}
        use:hover={{ text: it.label, placement: 'right' }}
        onclick={() => pick(it.id)}
      >
        <span class="indicator"></span>
        <span class="codicon codicon-{it.icon}"></span>
        {#if it.id === 'downloads' && downloads > 0}
          <span class="badge">{downloads}</span>
        {/if}
      </button>
    {/each}
  </div>
  <div class="items global">
    <button aria-label="Settings" tabindex="-1" use:hover={{ text: 'Settings', placement: 'right' }}>
      <span class="indicator"></span>
      <span class="codicon codicon-settings-gear"></span>
    </button>
  </div>
</nav>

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
  /* The indicator (modernUI/activityBar.css:17-45): a 32 px box at the item's top, 2 px in. */
  .indicator {
    position: absolute;
    top: 0;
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
  /* Keyboard focus (activityaction.css:68-100): a white icon and a 2 px bar on the left; on the open view a 1 px
     ring. */
  button:focus-visible {
    outline: none;
  }
  button:not(.checked):focus-visible {
    color: #ffffff;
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
  /* The badge (activityaction.css:162-173, modernUI/activityBar.css:248-251, fontRamp.css:95-102). */
  .badge {
    position: absolute;
    top: 18px;
    right: 3px;
    min-width: 8px;
    height: 16px;
    padding: 0 4px;
    border-radius: 20px;
    background: var(--badge-bg);
    color: var(--badge-fg);
    font-size: 10px;
    font-weight: 400;
    line-height: 16px;
    text-align: center;
  }
</style>
