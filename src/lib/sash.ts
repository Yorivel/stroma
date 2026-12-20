/**
 * VS Code's sash behaviour as a Svelte attachment: `<div class="sash" {@attach sash({ onmove: (dx) => ... })}>`
 * (base/browser/ui/sash/sash.ts). The element gets the class `hover` after the pointer rests on it for
 * {@link SASH_HOVER_DELAY} ms and at once while it is dragged (its highlight); a drag reports how far the pointer
 * moved since the press (across and down: a sash on a top or bottom edge uses the second), and while it lasts its cursor holds over the whole window (app.css, `html.resizing`).
 * A double-click calls `onreset`. Used by the side bar's sash, the find box's resize edge and the modal's edges.
 *
 * Corners (sash.ts' orthogonalStartSash / orthogonalEndSash): where a sash ends on a crossing one, a `.corner` handle
 * at that end (`orthogonal` names the crossing sash's element) drags both at once, the cursor `all-scroll` throughout
 * (sash.ts onPointerStart's isMultisashResize); resting on it lights both, and a double-click resets both.
 *
 * While a sash is on screen, the grips (Sash.svelte) hide {@link GRIP_HIDE_AFTER} ms after the pointer last moved and
 * come back on its next move: the root gets `data-sash-grippers-hidden`, as VS Code's workbench does (measured live
 * 2026-11-20, VS Code 1.147: set 2 s after the last pointer move, cleared at the next; typing doesn't clear it).
 */
import type { Action } from 'svelte/action';
import { attachment } from './attach';
import { trackPointer } from './pointer';

/** How long the pointer rests on a sash before it lights up (sash.ts, workbench.sash.hoverDelay's default). */
const SASH_HOVER_DELAY = 300;

/** How long the pointer stays still before the grips hide (VS Code: 2 s, measured live). */
const GRIP_HIDE_AFTER = 2000;

/** The grips' idle watch, shared by every sash on screen: the first one mounted starts it, the last one stops it. */
let gripUsers = 0;
let gripTimer = 0;
const GRIP_ATTR = 'data-sash-grippers-hidden';
function gripMoved() {
  document.documentElement.removeAttribute(GRIP_ATTR);
  clearTimeout(gripTimer);
  gripTimer = window.setTimeout(() => document.documentElement.setAttribute(GRIP_ATTR, ''), GRIP_HIDE_AFTER);
}
function gripWatch(on: boolean) {
  gripUsers += on ? 1 : -1;
  if (on && gripUsers === 1) {
    window.addEventListener('pointermove', gripMoved, { passive: true });
    gripMoved();
  } else if (!on && gripUsers === 0) {
    window.removeEventListener('pointermove', gripMoved);
    clearTimeout(gripTimer);
    document.documentElement.removeAttribute(GRIP_ATTR);
  }
}

/** What a sash does. */
export interface SashOptions {
  /** A drag started. */
  onstart?: () => void;
  /** The pointer is `dx` px right (negative: left) and `dy` px down (negative: up) of where the drag started. */
  onmove: (dx: number, dy: number) => void;
  /** The drag ended. */
  onend?: () => void;
  /** A double-click: back to the default size. */
  onreset?: () => void;
  /** The cursor while dragging (asked on each move: it changes at the size limits); default `ew-resize`. */
  cursor?: () => string;
  /** The crossing sash at this sash's start (left / top) or end, whose corner handle (`.corner.start` / `.corner.end`,
   *  a child of the node) drags both. */
  orthogonal?: (end: 'start' | 'end') => HTMLElement | null | undefined;
}

/** What a crossing sash's corner handle can ask of a sash on screen. */
interface Linked {
  start: (e: PointerEvent) => void;
  enter: () => void;
  leave: () => void;
  reset: () => void;
}
const linked = new WeakMap<Element, Linked>();

const sashAction: Action<HTMLElement, SashOptions> = (node, initial) => {
  let options = initial;
  let hoverTimer = 0;
  let resting = false;
  let stopDrag: (() => void) | null = null;
  /** This drag moves a crossing sash too (started from a corner). */
  let multi = false;
  const root = document.documentElement;
  /** The crossing sash a corner handle stands for. */
  const across = (target: EventTarget | null) => {
    const corner = target instanceof Element ? target.closest('.corner') : null;
    const other = corner && options.orthogonal?.(corner.classList.contains('end') ? 'end' : 'start');
    return other ? linked.get(other) : undefined;
  };

  const paint = () => node.classList.toggle('hover', resting || stopDrag !== null);
  const setCursor = () =>
    root.style.setProperty('--resize-cursor', multi ? 'all-scroll' : (options.cursor?.() ?? 'ew-resize'));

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
    multi = false;
    root.classList.remove('resizing');
    root.style.removeProperty('--resize-cursor');
    paint();
  }
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    const other = across(e.target);
    if (other) {
      multi = true;
      other.start(e);
    }
    start(e);
  }
  function start(e: PointerEvent) {
    e.preventDefault(); // (focus stays where it was, as sash.ts' EventHelper.stop: Escape still reaches a modal)
    const from = { x: e.clientX, y: e.clientY };
    stopDrag = trackPointer(
      e,
      {
        move: (ev) => {
          options.onmove(ev.clientX - from.x, ev.clientY - from.y);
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
  function reset(e: MouseEvent) {
    across(e.target)?.reset();
    options.onreset?.();
  }
  // (a corner handle lights the crossing sash as this one lights itself)
  const over = (e: PointerEvent) => {
    const corner = across(e.target);
    if (corner && !(e.relatedTarget instanceof Node && (e.target as Element).contains(e.relatedTarget))) corner.enter();
  };
  const out = (e: PointerEvent) => {
    const corner = across(e.target);
    if (corner && !(e.relatedTarget instanceof Node && (e.target as Element).contains(e.relatedTarget))) corner.leave();
  };
  linked.set(node, { start: (e) => ((multi = true), start(e)), enter, leave, reset: () => options.onreset?.() });

  node.addEventListener('pointerenter', enter);
  node.addEventListener('pointerleave', leave);
  node.addEventListener('pointerdown', down);
  node.addEventListener('dblclick', reset);
  node.addEventListener('pointerover', over);
  node.addEventListener('pointerout', out);
  gripWatch(true);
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
      node.removeEventListener('pointerover', over);
      node.removeEventListener('pointerout', out);
      linked.delete(node);
      gripWatch(false);
    },
  };
};

/** The attachment: `{@attach sash({ ... })}` (lib/attach.ts). */
export const sash = attachment(sashAction);
