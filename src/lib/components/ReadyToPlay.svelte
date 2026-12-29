<script lang="ts">
  /*
   * Under the first mods of a list, until a game ran with its mods (#125): that they are on, and the button that starts
   * the game. After that the list has its rows alone.
   */
  import type { GetStarted } from '#lib/workbench/getstarted.svelte.ts';
  import GuideSteps from './GuideSteps.svelte';

  let { guide }: { guide: GetStarted } = $props();

  const steps = $derived(guide.steps);
  const step = $derived(steps.find((s) => s.id === 'play')!);
</script>

<div class="ready">
  <GuideSteps {steps} now="play" />
  <h2>{step.title}</h2>
  <p>{step.text}</p>
  <div class="actions">
    {#each step.actions as action, i (action.label)}
      <button
        class={['monaco-button tool', i ? 'secondary' : 'primary']}
        disabled={!action.enabled}
        onclick={action.run}
      >
        {action.label}
      </button>
    {/each}
  </div>
</div>

<style>
  .ready {
    display: flex;
    flex-direction: column;
    gap: 8px;
    box-sizing: border-box;
    width: 100%;
    max-width: 560px;
    margin: 0 auto;
    padding: 68px 20px 20px;
    line-height: 1.5;
  }
  h2 {
    margin: 0;
    font-size: var(--font-heading2);
    font-weight: 600;
  }
  p {
    margin: 0;
    color: var(--fg-description);
    overflow-wrap: anywhere;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 8px 0;
  }
</style>
