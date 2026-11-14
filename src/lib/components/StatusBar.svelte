<script lang="ts">
  /*
   * The status bar, as VS Code's Modern UI builds it (statusbarpart.css, modernUI statusBar.css, floatingPanels.css):
   * 2 px above and below 24 px items (28 px in all); 12 px at the sides, so the first icon sits in the activity bar's
   * icon lane; items 3 px apart with 5 px inside (the first and last 6 px, no outer margin); 4 px corners; a hover and
   * a stronger pressed background; codicons at their normal 16 px, joined to their text by a space as VS Code writes
   * "$(icon) text"; the bar's colour changes over 0.15 s (purple until a game is set up, VS Code's "no folder open").
   * Its hovers show above, compact and without a pointer (statusbarPart.ts).
   */
  import { hover } from '$lib/hover';

  let {
    profile,
    game,
    enabled,
    total,
    conflicts = 0,
    updates = 0,
  }: {
    profile: string;
    game: string;
    enabled: number;
    total: number;
    conflicts?: number;
    updates?: number;
  } = $props();
</script>

<footer class="status">
  <button class="item first" aria-label="Game: {game}" use:hover={{ text: game, placement: 'top', pointer: false }}>
    <span class="codicon codicon-game"></span>
  </button>
  <button class="item" use:hover={{ text: `Profile: ${profile}`, placement: 'top', pointer: false }}>
    <span class="codicon codicon-layers"></span>
    {profile}
  </button>
  <button
    class="item"
    use:hover={{ text: `Conflicts: ${conflicts} mods overwrite files of others`, placement: 'top', pointer: false }}
  >
    <span class="codicon codicon-warning"></span>
    {conflicts}
  </button>
  <button class="item" use:hover={{ text: `Updates: ${updates} available`, placement: 'top', pointer: false }}>
    <span class="codicon codicon-arrow-up"></span>
    {updates}
  </button>
  <span class="spacer"></span>
  <button class="item" use:hover={{ text: `${enabled} of ${total} mods enabled`, placement: 'top', pointer: false }}>
    <span class="codicon codicon-check-all"></span>
    {enabled}/{total}
  </button>
  <button class="item" use:hover={{ text: 'Game version', placement: 'top', pointer: false }}>{game}</button>
  <button
    class="item last"
    aria-label="Notifications"
    use:hover={{ text: 'No New Notifications', placement: 'top', pointer: false }}
  >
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
  .item:hover {
    background: var(--status-item-hover);
  }
  .item:active {
    background: var(--status-item-active);
  }
  .spacer {
    flex: 1;
  }
</style>
