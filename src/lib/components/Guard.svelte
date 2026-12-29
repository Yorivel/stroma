<script lang="ts" module>
  import { createContext } from 'svelte';

  /** Opens Stroma's log: given by the workbench to every guard inside it. */
  export const [outputOpener, giveOutputOpener, hasOutputOpener] = createContext<() => void>();
</script>

<script lang="ts">
  /*
   * Keeps a mistake in drawing one part of the window in that part: the rest goes on, and here is what happened, with
   * Try Again and Show Output. VS Code's page for an editor that can't be opened (browser/parts/editor/
   * editorPlaceholder.ts ErrorPlaceholderEditor, media/editorplaceholder.css).
   */
  import type { Snippet } from 'svelte';
  import { log } from '#lib/log.ts';

  let {
    what,
    of = what,
    shown = true,
    output = true,
    children,
  }: {
    /** What the part is called: "The mod window". */
    what: string;
    /** What the part shows now: once it is something else, that is tried. */
    of?: unknown;
    /** Whether the part shows now (one kept while hidden says nothing). */
    shown?: boolean;
    /** Whether it offers Show Output (not in a dialog, which stays in front of it). */
    output?: boolean;
    children?: Snippet;
  } = $props();

  // (around the workbench itself there is nothing to show it in)
  const showOutput = hasOutputOpener() ? outputOpener() : null;

  let again: (() => void) | null = null;
  let failedOn: unknown;

  function keep(error: unknown, reset: () => void) {
    // (the error itself: hooks.client.ts)
    log.error(`${what} couldn't be shown: ${(error as { message?: string } | null)?.message ?? String(error)}`);
    failedOn = of;
    again = reset;
  }

  $effect(() => {
    if (of === failedOn || !again) return;
    const reset = again;
    again = null;
    reset();
  });
</script>

<svelte:boundary onerror={keep}>
  {@render children?.()}
  {#snippet failed(_error, reset)}
    {#if shown}
      <div class="guard" role="alert">
        <span class="codicon codicon-error" aria-hidden="true"></span>
        <p>{what} couldn't be shown because of an unexpected error. Stroma's log has the details.</p>
        <div class="buttons">
          <button class="monaco-button primary" onclick={reset}>Try Again</button>
          {#if output && showOutput}<button class="monaco-button secondary" onclick={showOutput}>
              Show Output
            </button>{/if}
        </div>
      </div>
    {/if}
  {/snippet}
</svelte:boundary>

<style>
  .guard {
    box-sizing: border-box;
    flex: 1;
    width: 100%;
    min-height: 0;
    padding: 5px 10px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    overflow: hidden;
    text-align: center;
  }
  .guard > .codicon {
    font-size: 48px;
    color: var(--fg-error);
  }
  p {
    margin: 0;
    max-width: 450px;
    font-size: 14px;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
  }
</style>
