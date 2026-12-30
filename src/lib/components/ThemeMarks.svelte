<script lang="ts">
  /*
   * The marks of the Theme Designer (ThemeDesigner.svelte): a frame around each place in the window that uses the colour
   * pointed at, over everything and out of the pointer's way. With `onfind` the window can be asked the other way round: a
   * click on a place in it says which part it is; Escape ends that.
   */
  import type { Box } from '#lib/uses.ts';

  let {
    boxes,
    onfind,
    onpoint,
    onend,
  }: {
    boxes: readonly Box[];
    /** A place was clicked. */
    onfind?: (at: Element) => void;
    /** The pointer is over a place. */
    onpoint?: (at: Element | null) => void;
    /** Escape, or the window lost the keyboard. */
    onend?: () => void;
  } = $props();

  /** What lies under the pointer, below the layer that catches it. */
  const below = (e: MouseEvent) =>
    document.elementsFromPoint(e.clientX, e.clientY).find((it) => !it.closest('.theme-marks')) ?? null;

  /** Over the whole window, whatever part it is made in. */
  function overAll(node: HTMLElement) {
    document.body.append(node);
    return () => node.remove();
  }
  function keydown(e: KeyboardEvent) {
    if (!onfind || e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    onend?.();
  }
</script>

<svelte:window onkeydowncapture={keydown} onblur={() => onfind && onend?.()} />

<div class={['theme-marks', { finding: !!onfind }]} aria-hidden="true" {@attach overAll}>
  {#if onfind}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (the pointer's way only) -->
    <div
      class="catch"
      onpointermove={(e) => onpoint?.(below(e))}
      onclick={(e) => {
        const at = below(e);
        if (at) onfind(at);
      }}
    ></div>
  {/if}
  {#each boxes as { left, top, width, height }, i (i)}
    <i style:left="{left}px" style:top="{top}px" style:width="{width}px" style:height="{height}px"></i>
  {/each}
</div>

<style>
  .theme-marks {
    position: fixed;
    inset: 0;
    z-index: 100000;
    overflow: hidden;
    pointer-events: none;
  }
  .catch {
    position: absolute;
    inset: 0;
    pointer-events: auto;
    cursor: crosshair;
  }
  /* (two lines, a light and a dark one: one of them is seen on any colour) */
  i {
    position: absolute;
    border: 1px solid #fff;
    outline: 1px solid #000;
    outline-offset: -2px;
    border-radius: 2px;
  }
</style>
