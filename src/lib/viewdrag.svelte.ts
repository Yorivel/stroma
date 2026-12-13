/**
 * Dragging a view's tab between the panel and the secondary side bar (VS Code's composite bar drag and drop:
 * workbench/browser/parts/compositeBar.ts, compositeBarActions.ts). VS Code's tabs drag with HTML5 drag and drop;
 * Stroma's window takes file drops from Windows, which leaves HTML5 drags in the page dead (WebView2), so a press on
 * a tab is followed with pointer events instead (lib/pointer.ts), as the mod list's rows are.
 *
 * A strip that takes drops is marked `data-view-part="<part>"`, its tabs `data-view-id`; an empty part's message area
 * is marked `data-view-part` too (paneCompositePart.ts' empty message takes drops). Over a tab the drop goes before
 * or after it (compositeBarActions.ts updateFromDragging: the outer 40 % of either side forces that side, the middle
 * keeps the side it had); past the last tab it goes at the end; over the tab being dragged nothing happens. A tab the
 * pointer stays on for 800 ms opens (DelayedDragHandler, base/browser/dnd.ts).
 */
import { trackPointer } from './pointer';

/** Where a view can be. */
export type ViewPart = 'panel' | 'secondary';

/** Where a drop would put the dragged view. */
export interface ViewDrop {
  part: ViewPart;
  /** The tab it lands next to (none: at the end, or into an empty part). */
  target?: string;
  /** Before the target (else after it). */
  before: boolean;
}

/** How far the pointer moves before a press on a tab becomes a drag (Chromium's drag threshold, as the mod list's). */
const DRAG_THRESHOLD = 4;
/** How long the pointer rests on a tab during a drag before that tab opens (base/browser/dnd.ts DelayedDragHandler). */
export const OPEN_ON_DRAG_OVER_MS = 800;

class ViewDrag {
  /** The view being dragged, once the press has become a drag. */
  view = $state<string | null>(null);
  /** Where it would land now; null over nowhere that takes it. */
  over = $state<ViewDrop | null>(null);
  /** The tab's picture following the pointer: the tab's own box, kept at the offset where it was pressed. */
  image = $state<{ label: string; x: number; y: number; width: number; height: number } | null>(null);

  /** Moves the view (`onmove`) and opens a tab rested on (`onopen`): set by the workbench. */
  onmove: (view: string, drop: ViewDrop) => void = () => {};
  onopen: (view: string) => void = () => {};

  #rest = 0;
  #restingOn: string | null = null;

  /** A press on a view's tab: a drag once it moves far enough. */
  press(e: PointerEvent, view: string, label: string, tab: HTMLElement) {
    if (e.button !== 0) return;
    const start = { x: e.clientX, y: e.clientY };
    const box = tab.getBoundingClientRect();
    const offset = { x: e.clientX - box.left, y: e.clientY - box.top };
    let moving = false;
    const stop = trackPointer(e, {
      move: (ev) => {
        if (!moving && Math.hypot(ev.clientX - start.x, ev.clientY - start.y) <= DRAG_THRESHOLD) return;
        if (!moving) {
          moving = true;
          this.view = view;
          document.documentElement.classList.add('dragging-view');
        }
        this.image = {
          label,
          x: ev.clientX - offset.x,
          y: ev.clientY - offset.y,
          width: box.width,
          height: box.height,
        };
        this.#track(ev.clientX, ev.clientY);
      },
      end: (_, released) => {
        if (moving && released && this.over) this.onmove(view, this.over);
        this.#end();
      },
    });
    const escape = (k: KeyboardEvent) => {
      if (k.key !== 'Escape' || !this.view) return;
      k.preventDefault();
      stop();
      this.#end();
    };
    window.addEventListener('keydown', escape, { capture: true });
    this.#cleanup = () => window.removeEventListener('keydown', escape, { capture: true });
  }

  #cleanup = () => {};

  #end() {
    this.#cleanup();
    clearTimeout(this.#rest);
    this.#restingOn = null;
    this.view = null;
    this.over = null;
    this.image = null;
    document.documentElement.classList.remove('dragging-view');
  }

  #track(x: number, y: number) {
    const at = document.elementFromPoint(x, y);
    const strip = at?.closest<HTMLElement>('[data-view-part]');
    const tab = at?.closest<HTMLElement>('[data-view-id]');
    this.#restOn(tab?.dataset.viewId ?? null);
    if (!strip) {
      this.over = null;
      return;
    }
    const part = strip.dataset.viewPart as ViewPart;
    if (!tab) {
      // (past the last tab, or an empty part: at the end)
      this.over = { part, before: false };
      return;
    }
    const target = tab.dataset.viewId!;
    if (target === this.view) {
      this.over = null;
      return;
    }
    const r = tab.getBoundingClientRect();
    const was = this.over?.target === target ? this.over.before : null;
    const before =
      x <= r.left + r.width * 0.4 ? true : x > r.right - r.width * 0.4 ? false : (was ?? x <= r.left + r.width / 2);
    this.over = { part, target, before };
  }

  /** Opens a tab the pointer rests on (not the dragged one's own). */
  #restOn(id: string | null) {
    if (id === this.#restingOn) return;
    clearTimeout(this.#rest);
    this.#restingOn = id;
    if (id && id !== this.view) this.#rest = window.setTimeout(() => this.onopen(id), OPEN_ON_DRAG_OVER_MS);
  }
}

/** The one view drag (one pointer, one drag at a time). */
export const viewDrag = new ViewDrag();

/** Where `view` goes in `order` for a drop next to `target` (VS Code's getTargetIndex: before it, or after it). */
export function placeView(order: string[], view: string, drop: ViewDrop): string[] {
  const rest = order.filter((v) => v !== view);
  if (!drop.target) return [...rest, view];
  const at = rest.indexOf(drop.target);
  if (at < 0) return [...rest, view];
  rest.splice(drop.before ? at : at + 1, 0, view);
  return rest;
}
