<script lang="ts">
  /*
   * VS Code's sash: the handle between two parts that resizes them (base/browser/ui/sash/*, contrib/modernUI/.../
   * sashHandles.css, browser/media/floatingPanels.css). It fills the 4 px gap between the cards; its highlight (4 px,
   * 2 px corners, the focus colour) comes after resting on it and at once while dragging (lib/sash.ts); a grip of three
   * dots shows at rest and fades out on hover. At the size limits the cursor says which way is left (e- / w-resize).
   * Dragged below half its minimum the side bar snaps closed, and back out it opens again (splitview's snapping); it
   * stays draggable while closed. A double-click puts the size back to its default.
   * `horizontal`: it lies across, above the part it sizes (the panel, measured live: 4 px, ns-resize), which grows as
   * it is dragged up; its limits say n- / s-resize. `before`: it lies left of the part it sizes (the secondary side
   * bar), which grows as it is dragged left; its limits say w- / e-resize.
   */
  import { log } from '$lib/log';
  import { sash } from '$lib/sash';

  let {
    size = $bindable(),
    collapsed = false,
    oncollapse,
    min,
    max,
    defaultSize,
    label,
    horizontal = false,
    before = false,
  }: {
    size: number;
    /** The part is snapped closed. */
    collapsed?: boolean;
    /**
     * It snaps closed (true) or opens again (false) while dragged. (A callback rather than a two-way binding: the
     * part's visibility is the parent's own state, and Prettier breaks Svelte's getter/setter bindings.)
     */
    oncollapse: (hidden: boolean) => void;
    min: number;
    max: number;
    defaultSize: number;
    /** What it resizes, for the log and screen readers ("side bar"). */
    label: string;
    /** Across, above the part it sizes (the panel). */
    horizontal?: boolean;
    /** Left of the part it sizes (the secondary side bar). */
    before?: boolean;
  } = $props();

  let startSize = 0;

  const clamp = (v: number) => Math.round(Math.max(min, Math.min(max, v)));
  // (closed, it can only grow: e-resize, as VS Code's; across, growing is upwards)
  const [grow, shrink, both] = $derived(
    horizontal
      ? ['n-resize', 's-resize', 'ns-resize']
      : before
        ? ['w-resize', 'e-resize', 'ew-resize']
        : ['e-resize', 'w-resize', 'ew-resize'],
  );
  const cursor = $derived(collapsed || size <= min ? grow : size >= max ? shrink : both);

  function start() {
    startSize = collapsed ? 0 : size;
  }

  function move(dx: number, dy: number) {
    const wanted = horizontal ? startSize - dy : before ? startSize - dx : startSize + dx;
    if (wanted < min / 2) {
      if (!collapsed) oncollapse(true);
    } else {
      if (collapsed) oncollapse(false);
      size = clamp(wanted);
    }
  }

  function end() {
    if (collapsed) log.debug(`${label} snapped closed`);
    else if (size !== startSize) log.debug(`${label} resized: ${startSize} -> ${size} px`);
  }

  function reset() {
    if (collapsed) oncollapse(false);
    size = clamp(defaultSize);
  }
</script>

<div
  class="sash"
  class:horizontal
  style:cursor
  role="separator"
  aria-orientation={horizontal ? 'horizontal' : 'vertical'}
  aria-label="Resize {label}"
  aria-valuenow={collapsed ? 0 : size}
  aria-valuemin={min}
  aria-valuemax={max}
  use:sash={{ onstart: start, onmove: move, onend: end, onreset: reset, cursor: () => cursor }}
></div>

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
  /* Hidden while the pointer rests (lib/sash.ts), fading out over 0.3 s (modernUI's sashGrippers rule:
     --sash-grip-opacity 0, --sash-grip-transition-duration .3s). */
  :global(:root[data-sash-grippers-hidden]) .sash::after {
    opacity: 0;
    transition-duration: 0.3s;
  }
  @media (prefers-reduced-motion: reduce) {
    .sash::before,
    .sash::after {
      transition: none;
    }
  }
</style>
