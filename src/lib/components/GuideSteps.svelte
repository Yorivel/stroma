<script lang="ts">
  /* The three steps to a first modded game in one line, over what the mod list says next (#125): `now` stands out. */
  import type { Step } from '#lib/workbench/getstarted.svelte.ts';

  let { steps, now }: { steps: Step[]; now: Step['id'] } = $props();
</script>

<ol aria-label="Get Started">
  {#each steps as { id, name, done } (id)}
    <li
      class={{ now: id === now }}
      aria-current={id === now ? 'step' : undefined}
      aria-label="{name}{done ? ', done' : ''}"
    >
      <span class="codicon codicon-{done ? 'pass-filled' : 'circle-large-outline'}" aria-hidden="true"></span>{name}
    </li>
  {/each}
</ol>

<style>
  ol {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 24px;
    margin: 0 0 24px;
    padding: 0;
    list-style: none;
    color: var(--fg-description);
  }
  li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  li.now {
    color: var(--fg);
    font-weight: 600;
  }
  li .codicon-pass-filled {
    color: var(--fg-link);
  }
</style>
