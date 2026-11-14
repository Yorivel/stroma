/**
 * VS Code's sash behaviour as a Svelte action: `<div class="sash" use:sash={{ onmove: (dx) => ... }}>`
 * (base/browser/ui/sash/sash.ts). The element gets the class `hover` after the pointer rests on it for
 * {@link SASH_HOVER_DELAY} ms and at once while it is dragged (its highlight); a drag reports how far the pointer
 * moved since the press, and while it lasts its cursor holds over the whole window (app.css, `html.resizing`).
 * A double-click calls `onreset`. Used by the side bar's sash and the find box's resize edge.
 */
import type { Action } from 'svelte/action';
import { trackPointer } from './pointer';

/** How long the pointer rests on a sash before it lights up (sash.ts, workbench.sash.hoverDelay's default). */
export const SASH_HOVER_DELAY = 300;

/** What a sash does. */
export interface SashOptions {
  /** A drag started. */
  onstart?: () => void;
  /** The pointer is `dx` px right (negative: left) of where the drag started. */
  onmove: (dx: number) => void;
  /** The drag ended. */
  onend?: () => void;
  /** A double-click: back to the default size. */
  onreset?: () => void;
  /** The cursor while dragging (asked on each move: it changes at the size limits); default `ew-resize`. */
  cursor?: () => string;
}

export const sash: Action<HTMLElement, SashOptions> = (node, initial) => {
  let options = initial;
  let hoverTimer = 0;
  let resting = false;
  let stopDrag: (() => void) | null = null;
  const root = document.documentElement;

  const paint = () => node.classList.toggle('hover', resting || stopDrag !== null);
  const setCursor = () => root.style.setProperty('--resize-cursor', options.cursor?.() ?? 'ew-resize');

  function enter() {
    clearTimeout(hoverTimer);
    hoverTimer = window.setTimeout(() => {
      resting = true;
      paint();
    }, SASH_HOVER_DELAY);
  }
  function leave() {
    clearTimeout(hoverTimer);
    resting = false;
    paint();
  }
  function finish() {
    stopDrag?.();
    stopDrag = null;
    root.classList.remove('resizing');
    root.style.removeProperty('--resize-cursor');
    paint();
  }
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    const from = e.clientX;
    stopDrag = trackPointer(
      e,
      {
        move: (ev) => {
          options.onmove(ev.clientX - from);
          setCursor();
        },
        end: () => {
          finish();
          options.onend?.();
        },
      },
      node,
    );
    root.classList.add('resizing');
    setCursor();
    paint();
    options.onstart?.();
  }
  const reset = () => options.onreset?.();

  node.addEventListener('pointerenter', enter);
  node.addEventListener('pointerleave', leave);
  node.addEventListener('pointerdown', down);
  node.addEventListener('dblclick', reset);
  return {
    update(next) {
      options = next;
    },
    destroy() {
      clearTimeout(hoverTimer);
      if (stopDrag) finish();
      node.removeEventListener('pointerenter', enter);
      node.removeEventListener('pointerleave', leave);
      node.removeEventListener('pointerdown', down);
      node.removeEventListener('dblclick', reset);
    },
  };
};
