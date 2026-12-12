<script lang="ts">
  /*
   * The status bar, as VS Code's Modern UI builds it (statusbarpart.css, modernUI statusBar.css, floatingPanels.css):
   * 2 px above and below 24 px items (28 px in all); 12 px at the sides, so the first icon sits in the activity bar's
   * icon lane; items 3 px apart with 5 px inside (the first and last 6 px, no outer margin); 4 px corners; a hover and
   * a stronger pressed background; codicons at their normal 16 px, joined to their text by a space as VS Code writes
   * "$(icon) text"; the bar's colour changes over 0.15 s (purple until a game is set up, VS Code's "no folder open").
   * Its hovers show above (statusbarPart.ts).
   */
  import { hover, type HoverOptions } from '$lib/hover';
  import { roveItems } from '$lib/keys';

  let {
    profile,
    game,
    enabled,
    total,
    conflicts = 0,
    updates = 0,
    message = '',
  }: {
    /** The active profile's name. */
    profile: string;
    /** The game and its build, as the right side shows it. */
    game: string;
    /** How many mods are on, of `total`. */
    enabled: number;
    total: number;
    /** Mods overwriting others' files (filled in with conflict detection, milestone M4). */
    conflicts?: number;
    /** Mods with updates (filled in with Nexus Mods, milestone M5). */
    updates?: number;
    /** A status message (a chord waiting for its second key): VS Code's, the last item on the left, plain text. */
    message?: string;
  } = $props();

  /** A status bar item's hover: above it (statusbarPart.ts). */
  const tip = (text: string): HoverOptions => ({ text, placement: 'top' });

  let bar = $state<HTMLElement>();

  /** VS Code's keys (statusbarPart.ts): the bar is one Tab stop; Left / Right move through its items, wrapping (from
   *  the bar itself: Right to the first, Left to the last), Home / End to the ends, Escape back to the bar. Checked
   *  live. */
  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && e.target !== bar) {
      e.preventDefault();
      bar?.focus();
    } else roveItems(e, [...(bar?.querySelectorAll<HTMLElement>('button.item') ?? [])], { orientation: 'horizontal' });
  }
</script>

<!-- (a live region as VS Code's: what changes in it is read out) -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<footer class="status" role="status" tabindex="0" bind:this={bar} onkeydown={keydown}>
  <button tabindex="-1" class="item first" aria-label="Game: {game}" use:hover={tip(game)}>
    <span class="codicon codicon-game"></span>
  </button>
  <button tabindex="-1" class="item" use:hover={tip(`Profile: ${profile}`)}>
    <span class="codicon codicon-layers"></span>
    {profile}
  </button>
  <button tabindex="-1" class="item" use:hover={tip(`Conflicts: ${conflicts} mods overwrite files of others`)}>
    <span class="codicon codicon-warning"></span>
    {conflicts}
  </button>
  <button tabindex="-1" class="item" use:hover={tip(`Updates: ${updates} available`)}>
    <span class="codicon codicon-arrow-up"></span>
    {updates}
  </button>
  {#if message}<span class="item message">{message}</span>{/if}
  <span class="spacer"></span>
  <button tabindex="-1" class="item" use:hover={tip(`${enabled} of ${total} mods enabled`)}>
    <span class="codicon codicon-check-all"></span>
    {enabled}/{total}
  </button>
  <button tabindex="-1" class="item" use:hover={tip('Game version')}>{game}</button>
  <button tabindex="-1" class="item last" aria-label="Notifications" use:hover={tip('No New Notifications')}>
    <span class="codicon codicon-bell"></span>
  </button>
</footer>

<style>
  /* The focus rings in the status bar's own colours (statusbarpart.css: statusBar.focusBorder, statusBarItem.focusBorder). */
  .status:focus-visible {
    outline-color: var(--status-focus);
  }
  .item:focus-visible {
    outline-color: var(--status-item-focus);
  }

  .status {
    height: var(--status-height);
    display: flex;
    align-items: center;
    padding: 2px 12px;
    background: var(--status-bg);
    box-shadow: 0 1px 0 var(--status-bg); /* (statusbarPart.ts:736-738) */
    color: var(--status-fg);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    flex-shrink: 0;
    transition: background-color 0.15s ease-out;
  }
  .item {
    height: 100%;
    display: flex;
    align-items: center;
    margin: 0 3px;
    padding: 0 5px;
    border-radius: var(--radius-s);
    white-space: pre;
  }
  .item.first,
  .item.last {
    margin: 0;
    padding: 0 6px;
  }
  .item:not(.message):hover {
    background: var(--status-item-hover);
  }
  .item:not(.message):active {
    background: var(--status-item-active);
  }
  .spacer {
    flex: 1;
  }
</style>
