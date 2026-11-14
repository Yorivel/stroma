<script lang="ts">
  /*
   * VS Code's sash: the handle between two parts that resizes them (base/browser/ui/sash/*, contrib/modernUI/.../
   * sashHandles.css, browser/media/floatingPanels.css). It fills the 4 px gap between the cards; its highlight (4 px,
   * 2 px corners, the focus colour) comes after resting on it for 300 ms and at once while dragging; a grip of three
   * dots shows at rest and fades out on hover. At the size limits the cursor says which way is left (e- / w-resize).
   * Dragged below half its minimum the side bar snaps closed, and back out it opens again (splitview's snapping); it
   * stays draggable while closed. A double-click puts the size back to its default.
   */
  import { log } from '$lib/log';

  let {
    size = $bindable(),
    collapsed = false,
    oncollapse,
    min,
    max,
    defaultSize,
    label,
  }: {
    size: number;
    /** The part is snapped closed. */
    collapsed?: boolean;
    /** It snaps closed (true) or opens again (false) while dragged. */
    oncollapse?: (hidden: boolean) => void;
    min: number;
    max: number;
    defaultSize: number;
    label: string;
  } = $props();

  let dragging = $state(false);
  let hovered = $state(false);
  let hoverTimer = 0;
  let startX = 0;
  let startSize = 0;

  const clamp = (v: number) => Math.round(Math.max(min, Math.min(max, v)));
  const atMin = $derived(!collapsed && size <= min);
  const atMax = $derived(!collapsed && size >= max);
  const cursor = $derived(atMin ? 'e-resize' : atMax ? 'w-resize' : 'ew-resize');

  function enter() {
    clearTimeout(hoverTimer);
    hoverTimer = window.setTimeout(() => (hovered = true), 300);
  }
  function leave() {
    clearTimeout(hoverTimer);
    hovered = false;
  }

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    startX = e.clientX;
    startSize = collapsed ? 0 : size;
    dragging = true;
    document.documentElement.classList.add('resizing');
  }

  function move(e: PointerEvent) {
    if (!dragging) return;
    const raw = startSize + e.clientX - startX;
    if (raw < min / 2) {
      if (!collapsed) oncollapse?.(true);
    } else {
      if (collapsed) oncollapse?.(false);
      size = clamp(raw);
    }
    document.documentElement.style.setProperty('--resize-cursor', cursor);
  }

  function up() {
    if (!dragging) return;
    dragging = false;
    document.documentElement.classList.remove('resizing');
    document.documentElement.style.removeProperty('--resize-cursor');
    if (collapsed) log.debug(`${label} snapped closed`);
    else if (size !== startSize) log.debug(`${label} resized: ${startSize} -> ${size} px`);
  }

  function reset() {
    if (collapsed) oncollapse?.(false);
    size = clamp(defaultSize);
  }
</script>

<div
  class="sash"
  class:hover={hovered || dragging}
  style:cursor
  role="separator"
  aria-orientation="vertical"
  aria-label="Resize {label}"
  aria-valuenow={collapsed ? 0 : size}
  aria-valuemin={min}
  aria-valuemax={max}
  onpointerenter={enter}
  onpointerleave={leave}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  ondblclick={reset}
></div>

<style>
  .sash {
    position: relative;
    width: var(--gutter);
    flex-shrink: 0;
    touch-action: none;
  }
  /* The highlight (sash.css:105-131, roundedCorners.css:235-237). */
  .sash::before {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 2px;
    background: transparent;
    transition: background-color 0.1s ease-out;
  }
  .sash.hover::before {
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
    background: #cccccc66; /* modernSash.gripForeground */
    box-shadow:
      0 -5px #cccccc66,
      0 5px #cccccc66;
    transition: opacity 0.15s ease-out;
  }
  .sash.hover::after {
    opacity: 0;
  }
</style>
