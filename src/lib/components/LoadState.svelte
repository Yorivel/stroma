<script lang="ts">
  /*
   * A view's content while it isn't there (loaded.ts): VS Code's progress line along the view's top while it is read
   * (viewPane.ts getProgressIndicator; progressbar.css: 2 px, a bit running across in 4 s, shown after 800 ms), and
   * after a failure why, with Try Again where that can help (editorPlaceholder.ts). Nothing once it is there.
   */
  import type { Loaded } from '#lib/loaded.ts';

  let {
    of,
    what,
  }: { of: Loaded<unknown>; /** What is read, as a sentence names it ("the conflicts"). */ what: string } = $props();
</script>

{#if of.state === 'reading'}
  <div class="line" role="progressbar" aria-label="Reading {what}"><div class="bit"></div></div>
{:else if of.state === 'failed'}
  <p class="view-message" role="alert">
    Couldn't read {what}: {of.why.replace(/\.$/, '')}.
    {#if of.retry}<button class="link" onclick={of.retry}>Try Again</button>{/if}
  </p>
{/if}

<style>
  .line {
    flex: none;
    height: 2px;
    overflow: hidden;
    animation: shown 0s 800ms backwards;
  }
  .bit {
    width: 2%;
    height: 100%;
    background: var(--progress);
    animation: across 4s linear infinite;
  }
  @keyframes shown {
    from {
      visibility: hidden;
    }
  }
  @keyframes across {
    from {
      transform: translateX(0) scaleX(1);
    }
    50% {
      transform: translateX(2500%) scaleX(3);
    }
    to {
      transform: translateX(4900%) scaleX(1);
    }
  }
</style>
