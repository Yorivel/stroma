<script lang="ts">
  /*
   * A mod's Install, Download or Update button. While that runs it says so and does nothing (VS Code's
   * InstallingLabelAction, extensionsActions.ts), and Resume once it is paused. It keeps the focus throughout.
   */
  import type { Snippet } from 'svelte';
  import type { ClassValue } from 'svelte/elements';
  import type { Work } from '#lib/workbench/operations.svelte.ts';

  let {
    work,
    disabled = false,
    class: classes,
    tabindex,
    title,
    onclick,
    children,
  }: {
    /** What runs on the mod now. */
    work?: Work;
    disabled?: boolean;
    class?: ClassValue;
    tabindex?: number;
    title?: string;
    onclick: (e: MouseEvent) => void;
    children: Snippet;
  } = $props();
</script>

<button
  class={classes}
  {tabindex}
  {title}
  {disabled}
  aria-disabled={work && !work.resume ? true : undefined}
  onclick={(e) => (work ? work.resume?.() : onclick(e))}
>
  {#if work}{work.label}{:else}{@render children()}{/if}
</button>
