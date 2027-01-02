<script lang="ts">
  /*
   * VS Code's sash: the handle between two parts that resizes them (base/browser/ui/sash/*, contrib/modernUI/.../
   * sashHandles.css, browser/media/floatingPanels.css). It fills the 4 px gap between the cards; its highlight (4 px,
   * 2 px corners, the focus colour) comes after resting on it and at once while dragging (lib/sash.ts); a grip of three
   * dots shows at rest and fades out on hover. At the size limits the cursor says which way is left (e- / w-resize).
   * Dragged below half its minimum the side bar snaps closed, and back out it opens again (splitview's snapping); it
   * stays draggable while closed. A double-click puts the size back to its default.
   * Inside an editor (the Storage page's halves, VS Code's SplitView in the Profiles editor, measured live): no
   * `oncollapse` (no snapping: it stops at `min`), no `defaultSize` (a double-click does nothing), no grip.
   * `part`: which side of it the part it sizes is on, which grows as the sash is dragged away from it: left (the side
   * bar), right (the secondary side bar), below or above (the panel at the bottom or top; then it lies across:
   * measured live, 4 px, ns-resize). Its limits say the way it can still go (e- / w-, n- / s-resize).
   * `start` / `end`: the crossing sash it ends on at its left / top or right / bottom end; there an 8 px corner
   * handle (sash.css' orthogonal-drag-handle, all-scroll) drags both (lib/sash.ts).
   */
  import { log } from '#lib/log.ts';
  import { sash } from '#lib/sash.ts';

  let {
    size = $bindable(),
    collapsed = false,
    oncollapse,
    min,
    max,
    defaultSize,
    label,
    part = 'left',
    node = $bindable(),
    start,
    end,
    grip = true,
    onend,
    onreset,
  }: {
    size: number;
    /** The part is snapped closed. */
    collapsed?: boolean;
    /**
     * It snaps closed (true) or opens again (false) while dragged. (A callback rather than a two-way binding: the
     * part's visibility is the parent's own state, and Prettier breaks Svelte's getter/setter bindings.)
     */
    oncollapse?: (hidden: boolean) => void;
    min: number;
    max: number;
    defaultSize?: number;
    /** What it resizes, for the log and screen readers ("side bar"). */
    label: string;
    /** Where the part it sizes is: left of it (the default), right, below or above. */
    part?: 'left' | 'right' | 'below' | 'above';
    /** Its element, for the sashes it crosses. */
    node?: HTMLElement;
    /** The crossing sash at its start (left / top) end. */
    start?: HTMLElement | null;
    /** The crossing sash at its other end. */
    end?: HTMLElement | null;
    /** The three dots at rest (the workbench's sashes; an editor's split view has none). */
    grip?: boolean;
    /** A drag ended, at `size`. */
    onend?: (size: number) => void;
    /** A double-click, where there is no `defaultSize` to go back to. */
    onreset?: () => void;
  } = $props();

  const horizontal = $derived(part === 'below' || part === 'above');
  /** The way it moves to grow the part: +1 right / down, -1 left / up. */
  const growing = $derived(part === 'left' || part === 'above' ? 1 : -1);

  let startSize = 0;
  /** Its size before the drag, which it opens at again once it was dragged closed (splitview.ts setVisible). */
  let sizeBefore = 0;

  const clamp = (v: number) => Math.round(Math.max(min, Math.min(max, v)));
  // (closed, it can only grow: e-resize for the side bar, as VS Code's)
  const [grow, shrink, both] = $derived(
    horizontal
      ? growing > 0
        ? ['s-resize', 'n-resize', 'ns-resize']
        : ['n-resize', 's-resize', 'ns-resize']
      : growing > 0
        ? ['e-resize', 'w-resize', 'ew-resize']
        : ['w-resize', 'e-resize', 'ew-resize'],
  );
  const cursor = $derived(collapsed || size <= min ? grow : size >= max ? shrink : both);

  function begin() {
    startSize = collapsed ? 0 : size;
    sizeBefore = size;
  }

  function move(dx: number, dy: number) {
    const wanted = startSize + growing * (horizontal ? dy : dx);
    if (oncollapse && wanted < min / 2) {
      if (!collapsed) oncollapse(true);
      size = sizeBefore;
    } else {
      if (collapsed) oncollapse?.(false);
      size = clamp(wanted);
    }
  }

  function done() {
    if (collapsed) log.debug(`${label} snapped closed`);
    else if (size !== startSize) log.debug(`${label} resized: ${startSize} -> ${size} px`);
    onend?.(size);
  }

  function reset() {
    if (defaultSize === undefined) return onreset?.();
    if (collapsed) oncollapse?.(false);
    size = clamp(defaultSize);
  }
</script>

<div
  bind:this={node}
  class={['sash', { horizontal, 'no-grip': !grip }]}
  style:cursor
  role="separator"
  aria-orientation={horizontal ? 'horizontal' : 'vertical'}
  aria-label="Resize {label}"
  aria-valuenow={collapsed ? 0 : size}
  aria-valuemin={min}
  aria-valuemax={max}
  {@attach sash({
    onstart: begin,
    onmove: move,
    onend: done,
    onreset: reset,
    cursor: () => cursor,
    orthogonal: (at) => (at === 'start' ? start : end),
  })}
>
  {#if start}<div class="corner start"></div>{/if}
  {#if end}<div class="corner end"></div>{/if}
</div>

<style>
  .sash {
    position: relative;
    width: var(--gutter);
    flex-shrink: 0;
    touch-action: none;
  }
  .sash.horizontal {
    width: auto;
    height: var(--gutter);
  }
  /* The highlight (sash.css:105-131, roundedCorners.css:235-237); lib/sash.ts sets `hover`. Its fade and the grip's
     run only with motion (VS Code puts them under `.monaco-enable-motion`: none with reduced motion, checked live). */
  .sash::before {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 2px;
    background: transparent;
    transition: background-color 0.1s ease-out;
  }
  .sash:global(.hover)::before {
    background: var(--focus);
  }
  /* The grip: three 2 px dots 5 px apart (sashHandles.css:31-68). */
  .sash::after {
    content: '';
    position: absolute;
    top: 50%;
    left: 50%;
    width: 2px;
    height: 2px;
    border-radius: 50%;
    transform: translate(-50%, -50%);
    background: var(--sash-grip);
    box-shadow:
      0 -5px var(--sash-grip),
      0 5px var(--sash-grip);
    transition: opacity 0.15s ease-out;
  }
  .sash.horizontal::after {
    box-shadow:
      -5px 0 var(--sash-grip),
      5px 0 var(--sash-grip);
  }
  .sash:global(.hover)::after {
    opacity: 0;
  }
  .sash.no-grip::after {
    content: none;
  }
  /* Hidden while the pointer rests (lib/sash.ts), fading out over 0.3 s (modernUI's sashGrippers rule:
     --sash-grip-opacity 0, --sash-grip-transition-duration .3s). */
  :global(:root[data-sash-grippers-hidden]) .sash::after {
    opacity: 0;
    transition-duration: 0.3s;
  }
  /* Corners (sash.css' orthogonal-drag-handle): 8 px squares centred where it meets the crossing sash, which lies
     against its end (measured live: centred on the crossing). Above both sashes. `--corner-at`: where the two cross without a
     gap between what they part. */
  .corner {
    position: absolute;
    z-index: 1;
    width: calc(var(--gutter) * 2);
    height: calc(var(--gutter) * 2);
    cursor: all-scroll;
  }
  .sash:not(.horizontal) > .corner {
    left: calc(var(--gutter) * -0.5);
  }
  .sash:not(.horizontal) > .corner.start {
    top: var(--corner-at, calc(var(--gutter) * -1.5));
  }
  .sash:not(.horizontal) > .corner.end {
    bottom: var(--corner-at, calc(var(--gutter) * -1.5));
  }
  .sash.horizontal > .corner {
    top: calc(var(--gutter) * -0.5);
  }
  .sash.horizontal > .corner.start {
    left: var(--corner-at, calc(var(--gutter) * -1.5));
  }
  .sash.horizontal > .corner.end {
    right: var(--corner-at, calc(var(--gutter) * -1.5));
  }
  @media (prefers-reduced-motion: reduce) {
    .sash::before,
    .sash::after {
      transition: none;
    }
  }
</style>
