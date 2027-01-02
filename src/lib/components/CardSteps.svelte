<script lang="ts">
  /* Where one is in an onboarding card of several steps: its dots, in the card's header (as VS Code's card has them). */
  let { at, of }: { at: number; of: number } = $props();
</script>

<div class="dots" role="img" aria-label="Step {at + 1} of {of}">
  {#each Array(of).keys() as i (i)}<span class={{ active: i === at, completed: i < at }}></span>{/each}
</div>

<style>
  .dots {
    display: flex;
    gap: 6px;
    min-height: 8px;
  }
  .dots span {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--focus);
    opacity: 0.25;
    outline: 1px solid var(--contrast-border);
  }
  .dots .active {
    width: 24px;
    border-radius: 4px;
    opacity: 1;
  }
  .dots .completed {
    opacity: 0.7;
  }
</style>
