<script lang="ts">
  /*
   * The search box over a list (VS Code's Extensions view's: extensionsViewlet.ts): Down goes to the results
   * (extensionsViewlet.ts:673), Escape clears it, as does the button in it while something is typed
   * (extensions.contribution.ts:1267). Its place gives it its size.
   */
  import { hover } from '#lib/hover.ts';

  let {
    value = $bindable(''),
    label,
    ondown,
  }: {
    value?: string;
    /** What it searches ("Search Downloads"): its placeholder and its name. */
    label: string;
    /** Down: the results take the focus. */
    ondown?: () => void;
  } = $props();

  let input = $state<HTMLInputElement>();
  const clearLabel = $derived(`Clear ${label.replace(/^Search /, '')} Search`);

  /** Takes the focus, its text selected (Ctrl+F on one that has text types a new one). */
  export function focus() {
    input?.focus();
    input?.select();
  }

  function keydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.altKey || e.shiftKey || e.metaKey || e.isComposing) return;
    if (e.key === 'ArrowDown' && ondown) ondown();
    else if (e.key === 'Escape' && value) value = '';
    else return;
    e.preventDefault();
    e.stopPropagation(); // (Escape clears it before it closes what the box is in)
  }
</script>

<div class="monaco-inputbox search-box">
  <input placeholder={label} aria-label={label} spellcheck="false" bind:value bind:this={input} onkeydown={keydown} />
  {#if value}
    <button
      class="icon-button small codicon codicon-clear-all"
      aria-label={clearLabel}
      {@attach hover({ text: clearLabel })}
      onpointerdown={(e) => e.preventDefault()}
      onclick={() => {
        value = '';
        input?.focus();
      }}
    ></button>
  {/if}
</div>

<style>
  .search-box {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
  }
  input {
    flex: 1;
    min-width: 0;
  }
  button {
    flex-shrink: 0;
  }
</style>
