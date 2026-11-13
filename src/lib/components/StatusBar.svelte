<script lang="ts">
  let {
    profile,
    game,
    conflicts = 0,
    updates = 0,
  }: { profile: string; game: string; conflicts?: number; updates?: number } = $props();
</script>

<footer class="status">
  <button class="item"><span class="codicon codicon-layers"></span>{profile}</button>
  <button class="item"><span class="codicon codicon-warning"></span>{conflicts}</button>
  <button class="item"><span class="codicon codicon-arrow-up"></span>{updates}</button>
  <span class="spacer"></span>
  <button class="item">{game}</button>
</footer>

<style>
  .status {
    height: 22px;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 0 6px;
    background: var(--accent);
    color: #fff;
    font-size: 12px;
    flex-shrink: 0;
  }
  .item {
    height: 100%;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 6px;
  }
  .item:hover {
    background: rgba(255, 255, 255, 0.12);
  }
  .item .codicon {
    font-size: 14px;
  }
  .spacer {
    flex: 1;
  }
</style>
