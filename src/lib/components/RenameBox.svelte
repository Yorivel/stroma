<script lang="ts">
  /*
   * A row's name typed in place (files/browser/views/explorerViewer.ts renderInputBox, measured live), for the mod list
   * and the profiles: the box runs from the name to the row's end and starts focused with the whole name selected.
   * Enter or leaving it ends it keeping the name, Escape without. A problem shows under it once something was typed (VS
   * Code's input box is idle until then).
   */
  import { onMount } from 'svelte';
  import type { NameProblem } from '#lib/format.ts';

  let {
    value = $bindable(),
    label,
    placeholder,
    problem,
    onend,
  }: {
    value: string;
    /** For screen readers: what is typed here. */
    label: string;
    placeholder?: string;
    problem: NameProblem;
    /** It ended: `keep` the name typed, or not. */
    onend: (keep: boolean) => void;
  } = $props();

  let typed = $state(false);
  const shown = $derived(typed ? problem : null);
  /** (its blur, as it goes, doesn't end it again) */
  let ended = false;
  function end(keep: boolean) {
    if (ended) return;
    ended = true;
    onend(keep);
  }
  let input: HTMLInputElement;
  onMount(() => {
    input.focus(); // (mounted: its value is in, to select)
    input.select();
  });
</script>

<div class={['monaco-inputbox rename', { invalid: shown }]}>
  <input
    bind:this={input}
    bind:value
    aria-label="{label} Press Enter to confirm or Escape to cancel."
    {placeholder}
    spellcheck="false"
    oninput={() => (typed = true)}
    onkeydown={(e) => {
      e.stopPropagation();
      if (e.key === 'Enter' || e.key === 'Escape') {
        e.preventDefault();
        end(e.key === 'Enter');
      }
    }}
    onblur={() => end(true)}
    onclick={(e) => e.stopPropagation()}
    onpointerdown={(e) => e.stopPropagation()}
  />
  {#if shown}
    <div class="rename-message">
      {shown[0]}{#if shown[1]}<b>{shown[1]}</b>{/if}{shown[2]}
    </div>
  {/if}
</div>

<style>
  /* 22 px with the input 20 px inside; a problem turns its border red and shows under it, 1 px over its edge. */
  .rename {
    position: relative;
    flex: 1;
    align-self: stretch;
    border: 1px solid transparent;
    box-shadow: none;
    cursor: text;
  }
  .rename > input {
    height: 20px;
    padding: 0;
  }
  .rename.invalid {
    outline: none;
    border-color: var(--validation-error-border);
  }
  .rename-message {
    position: absolute;
    z-index: 10;
    top: 20px; /* (21 px from the box's outer edge) */
    left: -1px;
    right: -1px;
    padding: 0.4em;
    font-size: 12px;
    line-height: 17px;
    overflow-wrap: break-word;
    white-space: normal;
    border: 1px solid var(--validation-error-border);
    background: var(--validation-error-bg);
    color: var(--fg);
  }
</style>
