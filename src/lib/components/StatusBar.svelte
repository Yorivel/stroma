<script lang="ts">
  let {
    profile,
    game,
    conflicts = 0,
    updates = 0,
  }: { profile: string; game: string; conflicts?: number; updates?: number } = $props();
</script>

<footer class="status">
  <!-- As wide as the activity bar, so its icon sits under the activity icons (VS Code's remote indicator). -->
  <button class="item first" aria-label="Game: {game}" title={game}><span class="codicon codicon-game"></span></button>
  <button class="item"><span class="codicon codicon-layers"></span>{profile}</button>
  <button class="item"><span class="codicon codicon-warning"></span>{conflicts}</button>
  <button class="item"><span class="codicon codicon-arrow-up"></span>{updates}</button>
  <span class="spacer"></span>
  <button class="item">{game}</button>
  <button class="item" aria-label="Notifications" title="Notifications"
    ><span class="codicon codicon-bell"></span></button
  >
</footer>

<style>
  .status {
    height: var(--status-height);
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 0 var(--gap-frame);
    background: var(--accent);
    color: #fff;
    font-size: 12px;
    flex-shrink: 0;
  }
  .item {
    height: 24px;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 5px;
    border-radius: var(--radius-item);
  }
  .item:hover {
    background: rgba(255, 255, 255, 0.12);
  }
  .item.first {
    width: var(--activity-width);
    justify-content: center;
    padding: 0;
  }
  .item .codicon {
    font-size: 14px;
  }
  .spacer {
    flex: 1;
  }
</style>
