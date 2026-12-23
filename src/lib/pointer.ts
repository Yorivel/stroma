/**
 * Following a pointer press until it ends: every drag in the interface (sashes, scrollbar sliders, mod list rows)
 * goes through {@link trackPointer}, so each removes its listeners the same way, also when it is cancelled or the
 * component goes away mid-drag.
 */

/** How far the pointer moves before a press becomes a drag (listView.ts; Chromium's own). */
export const DRAG_THRESHOLD = 4;
/** Where the drag image sits from the pointer. */
export const DRAG_IMAGE_OFFSET = { x: 12, y: 8 };

/** The click the browser sends after a drag's release (on the pressed element: the pointer is captured there). */
export function swallowClick() {
  const stop = (e: MouseEvent) => e.stopPropagation();
  window.addEventListener('click', stop, { capture: true, once: true });
  setTimeout(() => window.removeEventListener('click', stop, { capture: true }));
}

/** What to do while a press is followed. */
export interface PointerHandlers {
  /** The pointer moved. */
  move?: (e: PointerEvent) => void;
  /** The press ended: released (`true`) or cancelled by the system (`false`, e.g. the window lost the pointer). */
  end?: (e: PointerEvent, released: boolean) => void;
  /** Escape gives a drag up: whether there was one (a press that hasn't moved far enough isn't, and Escape is then
   *  another's). `end` isn't called. */
  cancel?: () => boolean;
}

/**
 * Follows the press `start` (its pointer only) until it ends. With `capture`, that element captures the pointer, so
 * the drag goes on outside it and over other elements. Returns a function that stops following at once, without
 * calling `end` (for a component going away).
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
  // (before the list the press was in, which has the focus and an Escape of its own)
  const escape = (e: KeyboardEvent) => {
    if (e.key !== 'Escape' || !handlers.cancel?.()) return;
    e.preventDefault();
    e.stopPropagation();
    stop.abort();
    // (the button is still down: letting go of it isn't a click on what is under it)
    window.addEventListener('pointerup', swallowClick, { capture: true, once: true });
  };
  window.addEventListener('keydown', escape, { ...options, capture: true });
  return () => stop.abort();
}
