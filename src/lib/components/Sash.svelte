<script lang="ts">
  /*
   * VS Code's sash: the handle between two parts that resizes them. It fills the 4 px gap between the cards, shows
   * the resize cursor, lights up in the focus colour after resting on it for 300 ms (at once while dragging), and a
   * double-click puts the size back to its default.
   */
  import { log } from '$lib/log';

  let {
    size = $bindable(),
    min,
    max,
    defaultSize,
    label,
  }: { size: number; min: number; max: number; defaultSize: number; label: string } = $props();

  let dragging = $state(false);
  let startX = 0;
  let startSize = 0;

  const clamp = (v: number) => Math.round(Math.max(min, Math.min(max, v)));

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    startX = e.clientX;
    startSize = size;
    dragging = true;
    document.documentElement.classList.add('resizing');
  }

  function move(e: PointerEvent) {
    if (dragging) size = clamp(startSize + e.clientX - startX);
  }

  function up() {
    if (!dragging) return;
    dragging = false;
    document.documentElement.classList.remove('resizing');
    if (size !== startSize) log.debug(`${label} resized: ${startSize} -> ${size} px`);
  }

  function reset() {
    size = clamp(defaultSize);
  }
</script>

<div
  class="sash"
  class:dragging
  role="separator"
  aria-orientation="vertical"
  aria-label="Resize {label}"
  aria-valuenow={size}
  aria-valuemin={min}
  aria-valuemax={max}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  ondblclick={reset}
></div>

<style>
  .sash {
    width: var(--gap-frame);
    flex-shrink: 0;
    cursor: ew-resize;
    touch-action: none;
    transition: background-color 0.1s ease-out 0s;
  }
  .sash:hover {
    background: var(--focus-border);
    transition-delay: 0.3s;
  }
  .sash.dragging {
    background: var(--focus-border);
    transition-delay: 0s;
  }
</style>
