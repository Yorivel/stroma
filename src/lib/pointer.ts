/**
 * Following a pointer press until it ends: every drag in the interface (sashes, scrollbar sliders, mod list rows)
 * goes through {@link trackPointer}, so each removes its listeners the same way, also when it is cancelled or the
 * component goes away mid-drag.
 */

/** How far the pointer moves before a press becomes a drag (listView.ts; Chromium's own). */
export const DRAG_THRESHOLD = 4;
/** Where the drag image sits from the pointer. */
export const DRAG_IMAGE_OFFSET = { x: 12, y: 8 };

/** What to do while a press is followed. */
export interface PointerHandlers {
  /** The pointer moved. */
  move?: (e: PointerEvent) => void;
  /** The press ended: released (`true`) or cancelled by the system (`false`, e.g. the window lost the pointer). */
  end?: (e: PointerEvent, released: boolean) => void;
}

/**
 * Follows the press `start` (its pointer only) until it ends. With `capture`, that element captures the pointer, so
 * the drag goes on outside it and over other elements. Returns a function that stops following at once, without
 * calling `end` (for Escape, or a component going away).
 */
export function trackPointer(start: PointerEvent, handlers: PointerHandlers, capture?: Element): () => void {
  const stop = new AbortController();
  const options = { signal: stop.signal };
  const ours = (e: PointerEvent) => e.pointerId === start.pointerId;
  const finish = (e: PointerEvent, released: boolean) => {
    stop.abort();
    handlers.end?.(e, released);
  };
  capture?.setPointerCapture(start.pointerId);
  window.addEventListener('pointermove', (e) => ours(e) && handlers.move?.(e), options);
  window.addEventListener('pointerup', (e) => ours(e) && finish(e, true), options);
  window.addEventListener('pointercancel', (e) => ours(e) && finish(e, false), options);
  return () => stop.abort();
}
