<script lang="ts">
  /* Previous and Next with "3 of 12" between them (modalEditorPart.ts, `navigateModalEditorPrevious` and `Next`): a mod's page
   * while it has the list's place. Not shown for a list of one. */
  import { hover } from '#lib/hover.ts';

  let { current, total, go }: { current: number; total: number; go: (to: number) => void } = $props();

  const STEPS = [
    { by: -1, label: 'Previous', icon: 'chevron-left', key: 'Alt+Up' },
    { by: 1, label: 'Next', icon: 'chevron-right', key: 'Alt+Down' },
  ] as const;
  const can = (by: number) => current + by >= 0 && current + by < total;
</script>

{#if total > 1}
  <div class="steps">
    {#each STEPS as s (s.by)}
      {#if s.by === 1}<span aria-live="polite">{current + 1} of {total}</span>{/if}
      <!-- (aria-disabled: at the list's end the button keeps the focus) -->
      <button
        class="icon-button"
        aria-label={s.label}
        aria-disabled={!can(s.by)}
        {@attach hover({ text: `${s.label} (${s.key})` })}
        onclick={() => can(s.by) && go(current + s.by)}
      >
        <span class="codicon codicon-{s.icon}"></span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .steps {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
</style>
