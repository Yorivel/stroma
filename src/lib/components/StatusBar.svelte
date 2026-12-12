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
</script>

<footer class="status">
  <button class="item first" aria-label="Game: {game}" use:hover={tip(game)}>
    <span class="codicon codicon-game"></span>
  </button>
  <button class="item" use:hover={tip(`Profile: ${profile}`)}>
    <span class="codicon codicon-layers"></span>
    {profile}
  </button>
  <button class="item" use:hover={tip(`Conflicts: ${conflicts} mods overwrite files of others`)}>
    <span class="codicon codicon-warning"></span>
    {conflicts}
  </button>
  <button class="item" use:hover={tip(`Updates: ${updates} available`)}>
    <span class="codicon codicon-arrow-up"></span>
    {updates}
  </button>
  {#if message}<span class="item message" role="status">{message}</span>{/if}
  <span class="spacer"></span>
  <button class="item" use:hover={tip(`${enabled} of ${total} mods enabled`)}>
    <span class="codicon codicon-check-all"></span>
    {enabled}/{total}
  </button>
  <button class="item" use:hover={tip('Game version')}>{game}</button>
  <button class="item last" aria-label="Notifications" use:hover={tip('No New Notifications')}>
    <span class="codicon codicon-bell"></span>
  </button>
</footer>

<style>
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
