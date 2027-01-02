<script lang="ts">
  /*
   * The sheet over a group of tabs that says where a dragged tab or group would land (lib/viewdrag.svelte.ts): over the
   * half that would be split off, or all of the group. It fades in and out where it is, and glides from one place to the
   * next (editorDropTarget.ts, media/editordroptarget.css; measured live, 1.150).
   */
  import { viewDrag, type DropOverlay } from '#lib/viewdrag.svelte.ts';

  const over = $derived(viewDrag.overlay?.of === 'editor' ? viewDrag.overlay : null);
  /** Where it is, kept while it fades out. */
  let at = $state.raw<DropOverlay | null>(null);
  /** It glides once it has been placed: no slide from where it was last. */
  let glides = $state(false);
  $effect(() => {
    if (over) at = over;
  });
  const shown = $derived(!!over);
  $effect(() => {
    if (!shown) return void (glides = false);
    const later = setTimeout(() => (glides = true));
    return () => clearTimeout(later);
  });
</script>

{#if at}
  <div
    class={{ shown, glides }}
    style:left="{at.x}px"
    style:top="{at.y}px"
    style:width="{at.w}px"
    style:height="{at.h}px"
  ></div>
{/if}

<style>
  div {
    position: fixed;
    z-index: 10000;
    pointer-events: none;
    opacity: 0;
    background: var(--editor-drop);
    transition: opacity 150ms ease-out;
  }
  .shown {
    opacity: 1;
  }
  .glides {
    transition:
      opacity 150ms ease-out,
      top 70ms ease-out,
      left 70ms ease-out,
      width 70ms ease-out,
      height 70ms ease-out;
  }
  :global(:root[data-theme$='-hc']) div {
    outline: 2px dashed var(--contrast-active-border);
    outline-offset: -2px;
  }
  @media (prefers-reduced-motion: reduce) {
    div,
    .glides {
      transition: none;
    }
  }
</style>
