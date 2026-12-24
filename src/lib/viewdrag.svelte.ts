/**
 * Dragging a view's tab between the panel and the secondary side bar (VS Code's composite bar drag and drop:
 * workbench/browser/parts/compositeBar.ts, compositeBarActions.ts), and an editor's tab along the editor's strip
 * (multiEditorTabsControl.ts: there the tab's halves pick the side, a tab rested on opens after 1500 ms, the dragged
 * tab's own edges count too, and only the editor's strip takes it). VS Code's tabs drag with HTML5 drag and drop;
 * Stroma's window takes file drops from Windows, which leaves HTML5 drags in the page dead (WebView2), so a press on
 * a tab is followed with pointer events instead (lib/pointer.ts), as the mod list's rows are.
 *
 * A strip that takes drops is marked `data-view-part="<part>"`, its tabs `data-view-id`; an empty part's message area
 * is marked `data-view-part` too (paneCompositePart.ts' empty message takes drops). Over a tab the drop goes before
 * or after it (compositeBarActions.ts updateFromDragging: the outer 40 % of either side forces that side, the middle
 * keeps the side it had); past the last tab it goes at the end; over the tab being dragged nothing happens. A tab the
 * pointer stays on for 800 ms opens (DelayedDragHandler, base/browser/dnd.ts).
 *
 * The activity bar takes them too (`data-view-part="activity"`, its items `data-view-id`): the same rule top and
 * bottom (updateFromDragging), the empty room under its items at the end. And a container's content
 * (`data-drop-container`, its panes `data-drop-pane`; viewPaneContainer.ts): over a pane, the half the pointer is in
 * (top / bottom, or left / right where the panes sit side by side: `data-orientation`) shows VS Code's drop overlay
 * and the views go before or after that pane; past the last pane, the room left takes them at the end. What is
 * dragged is a container (a tab, an activity bar item) or one view (a pane's header): src/lib/views.ts moves them.
 */
import { edgeScroll } from './drag.svelte';
import { hide as hideHover } from './hover';
import { DRAG_THRESHOLD, swallowClick, trackPointer } from './pointer';

/** Where a drag can land: a part's tab strip, the activity bar, a container's panes ('pane'), or the editor's own
 *  tabs. */
export type ViewPart = 'panel' | 'secondary' | 'activity' | 'pane' | 'editor';
/** The parts with tabs that views move between. */
export type PanePart = 'panel' | 'secondary';

/** Where a drop would put the dragged view. */
export interface ViewDrop {
  part: ViewPart;
  /** The tab, item or pane it lands next to (none: at the end, or into an empty part). */
  target?: string;
  /** Before the target (else after it). */
  before: boolean;
  /** For 'pane': the container it joins. */
  container?: string;
}

/** What is dragged: a container (its tab or activity bar item) or one view (its pane's header). */
export interface ViewDragged {
  kind: 'container' | 'view';
  id: string;
}

/** VS Code's drop overlay over a container's content: where it is (in the window) and whose colour it takes. */
export interface DropOverlay {
  x: number;
  y: number;
  w: number;
  h: number;
  /** The panel's colour (panelSection.dropBackground), else the side bars' (sideBar.dropBackground). */
  panel: boolean;
}

/** How a strip takes a tab: the share of each side that forces that side, and how long the pointer rests on a tab
 * before it opens (base/browser/dnd.ts DelayedDragHandler; multiEditorTabsControl.ts DRAG_OVER_OPEN_TAB_THRESHOLD). */
const RULES = { pane: { edge: 0.4, open: 800 }, editor: { edge: 0.5, open: 1500 } };
/** The overlay's smallest size (paneview.css: min-height 22px, min-width 19px). */
const OVERLAY_MIN = { w: 19, h: 22 };
const rules = (part: ViewPart) => (part === 'editor' ? RULES.editor : RULES.pane);

class ViewDrag {
  /** The view being dragged (a container's id, or a view's), once the press has become a drag. */
  view = $state<string | null>(null);
  /** Whether that is a container or one view. */
  kind = $state<ViewDragged['kind']>('container');
  /** Where it would land now; null over nowhere that takes it. */
  over = $state<ViewDrop | null>(null);
  /** The drop overlay over a container's content, while over one. */
  overlay = $state<DropOverlay | null>(null);
  /** The tab's picture following the pointer, its top-left corner on the pointer: VS Code hands the browser the tab
   * itself (`setDragImage(element, 0, 0)`, `CompositeDragAndDropObserver.registerDraggable`, dnd.ts). */
  image = $state<{ node: HTMLElement; x: number; y: number } | null>(null);

  /** Moves the view (`onmove`) and opens a tab rested on (`onopen`): set by the workbench. `takes` says whether a
   *  part takes what is dragged (the side bar's own containers stay in the activity bar). */
  onmove: (dragged: ViewDragged, drop: ViewDrop) => void = () => {};
  onopen: (view: string, part: ViewPart) => void = () => {};
  takes: (dragged: ViewDragged, part: ViewPart, container?: string) => boolean = () => true;

  /** The part the dragged tab comes from. */
  #from: ViewPart = 'panel';

  #rest = 0;
  #frame = 0;
  #restingOn: string | null = null;

  /** A press on a view's tab (or activity bar item, or pane header: `kind` 'view'): a drag once it moves far enough. */
  press(e: PointerEvent, view: string, tab: HTMLElement, from: ViewPart, kind: ViewDragged['kind'] = 'container') {
    if (e.button !== 0) return;
    this.#from = from;
    const start = { x: e.clientX, y: e.clientY };
    let moving = false;
    let node: HTMLElement | null = null;
    trackPointer(e, {
      move: (ev) => {
        if (!moving && Math.hypot(ev.clientX - start.x, ev.clientY - start.y) <= DRAG_THRESHOLD) return;
        if (!moving) {
          moving = true;
          this.view = view;
          this.kind = kind;
          document.documentElement.classList.add('dragging-view');
          hideHover();
          node = snapshot(tab);
        }
        this.image = { node: node!, x: ev.clientX, y: ev.clientY };
        this.#track(ev.clientX, ev.clientY);
        this.#frame ||= requestAnimationFrame(this.#scrollStrip);
      },
      end: (_, released) => {
        if (moving && released && this.over) this.onmove({ kind, id: view }, this.over);
        if (moving) swallowClick(); // (a pane's header dragged isn't folded by its release)
        this.#end();
      },
      cancel: () => {
        if (moving) this.#end();
        return moving;
      },
    });
  }

  /** Each frame of a drag: the editor's strip scrolls with the pointer near its end (multiEditorTabsControl.ts: "during
   *  DND the container gets scrolled"), and the tab brought under it is looked at. */
  #scrollStrip = () => {
    this.#frame = 0;
    if (!this.image) return;
    const { x, y } = this.image;
    const strip = this.#from === 'editor' && document.elementFromPoint(x, y)?.closest('[data-view-part="editor"]');
    if (strip) {
      const box = strip.getBoundingClientRect();
      const left = strip.scrollLeft;
      strip.scrollLeft += edgeScroll(x - box.left, box.width);
      if (strip.scrollLeft !== left) this.#track(x, y);
    }
    this.#frame = requestAnimationFrame(this.#scrollStrip);
  };

  #end() {
    cancelAnimationFrame(this.#frame);
    this.#frame = 0;
    clearTimeout(this.#rest);
    this.#restingOn = null;
    this.view = null;
    this.over = null;
    this.overlay = null;
    this.image = null;
    document.documentElement.classList.remove('dragging-view', 'drop-here');
  }

  #track(x: number, y: number) {
    const at = document.elementFromPoint(x, y);
    const strip = at?.closest<HTMLElement>('[data-view-part]');
    if (!strip && this.#from !== 'editor') {
      this.#restOn(null, undefined);
      this.#trackPanes(at, x, y);
      return;
    }
    this.overlay = null;
    const part = strip?.dataset.viewPart as ViewPart | undefined;
    const dragged = { kind: this.kind, id: this.view ?? '' };
    const takes = !!part && (part === 'editor') === (this.#from === 'editor') && this.takes(dragged, part);
    document.documentElement.classList.toggle('drop-here', takes);
    if (!strip || !part || !takes) {
      this.#restOn(null, part);
      this.over = null;
      return;
    }
    const tab = at?.closest<HTMLElement>('[data-view-id]');
    this.#restOn(tab?.dataset.viewId ?? null, part);
    if (!tab) {
      // (past the last tab, or an empty part: at the end)
      this.over = { part, before: false };
      return;
    }
    const target = tab.dataset.viewId!;
    if (target === this.view && part !== 'editor') {
      this.over = null;
      return;
    }
    const r = tab.getBoundingClientRect();
    const was = this.over?.part === part && this.over?.target === target ? this.over.before : null;
    const { edge } = rules(part);
    // (the activity bar's items stack: top and bottom, compositeBarActions.ts updateFromDragging)
    const [at0, size, pos] = part === 'activity' ? [r.top, r.height, y] : [r.left, r.width, x];
    const before =
      pos <= at0 + size * edge ? true : pos > at0 + size * (1 - edge) ? false : (was ?? pos <= at0 + size / 2);
    this.over = { part, target, before };
  }

  /** Over a container's content: the pane under the pointer and the half it is in, or the room past the last pane
   *  (viewPaneContainer.ts ViewPaneDropOverlay.positionOverlay, getOverlayBounds). */
  #trackPanes(at: Element | null, x: number, y: number) {
    const host = at?.closest<HTMLElement>('[data-drop-container]');
    const container = host?.dataset.dropContainer;
    const dragged = { kind: this.kind, id: this.view ?? '' };
    if (!host || !container || !this.takes(dragged, 'pane', container)) {
      document.documentElement.classList.remove('drop-here');
      this.over = null;
      this.overlay = null;
      return;
    }
    const across = host.dataset.orientation === 'horizontal';
    const panel = host.dataset.location === 'panel';
    const pane = at?.closest<HTMLElement>('[data-drop-pane]');
    const panes = [...host.querySelectorAll<HTMLElement>('[data-drop-pane]')].filter(
      (p) => p.closest('[data-drop-container]') === host,
    );
    let box: DropOverlay;
    if (pane && host.contains(pane)) {
      const target = pane.dataset.dropPane!;
      if (this.kind === 'view' && target === this.view) {
        this.over = null;
        this.overlay = null;
        document.documentElement.classList.remove('drop-here');
        return;
      }
      const r = pane.getBoundingClientRect();
      const before = across ? x < r.left + r.width / 2 : y < r.top + r.height / 2;
      box = across
        ? { x: before ? r.left : r.left + r.width / 2, y: r.top, w: r.width / 2, h: r.height, panel }
        : { x: r.left, y: before ? r.top : r.top + r.height / 2, w: r.width, h: r.height / 2, panel };
      this.over = { part: 'pane', container, target, before };
    } else {
      // (the room past the last pane: the views go at the end)
      const r = host.getBoundingClientRect();
      const last = panes.at(-1)?.getBoundingClientRect();
      const from = last ? (across ? last.right : last.bottom) : across ? r.left : r.top;
      box = across
        ? { x: from, y: r.top, w: r.right - from, h: r.height, panel }
        : { x: r.left, y: from, w: r.width, h: r.bottom - from, panel };
      this.over = { part: 'pane', container, before: false };
    }
    box.w = Math.max(box.w, OVERLAY_MIN.w);
    box.h = Math.max(box.h, OVERLAY_MIN.h);
    this.overlay = box;
    document.documentElement.classList.add('drop-here');
  }

  /** Opens a tab the pointer rests on (not the dragged one's own). */
  #restOn(id: string | null, part: ViewPart | undefined) {
    if (id === this.#restingOn) return;
    clearTimeout(this.#rest);
    this.#restingOn = id;
    if (id && part && id !== this.view) this.#rest = window.setTimeout(() => this.onopen(id, part), rules(part).open);
  }
}

/** A copy of `el` that looks as it does where it is: every element's computed style written onto it, so it renders
 * the same anywhere (the browser's picture of an element, for a drag image). Drop lines are left out. */
function snapshot(el: HTMLElement): HTMLElement {
  const copy = el.cloneNode(true) as HTMLElement;
  const from = [el, ...el.querySelectorAll<HTMLElement>('*')];
  const to = [copy, ...copy.querySelectorAll<HTMLElement>('*')];
  const css = (cs: CSSStyleDeclaration) => [...cs].map((p) => `${p}:${cs.getPropertyValue(p)}`).join(';');
  const pseudo: string[] = [];
  from.forEach((f, i) => {
    to[i].removeAttribute('class');
    to[i].style.cssText = css(getComputedStyle(f));
    to[i].style.pointerEvents = 'none'; // (never under the pointer: the strip below is what it's over)
    for (const which of ['::before', '::after']) {
      const cs = getComputedStyle(f, which);
      if (cs.content === 'none') continue;
      to[i].dataset.snap = String(i);
      pseudo.push(`.view-snapshot [data-snap="${i}"]${which}{${css(cs)}}`);
    }
  });
  copy.querySelectorAll('[data-drop-line]').forEach((l) => l.remove());
  for (const a of ['id', 'tabindex', 'role', 'aria-selected', 'data-view-id', 'data-id']) copy.removeAttribute(a);
  copy.style.margin = '0';
  const box = document.createElement('div');
  box.className = 'view-snapshot';
  const style = document.createElement('style');
  style.textContent = pseudo.join('\n');
  box.append(style, copy);
  return box;
}

/** The one tab drag (one pointer, one drag at a time). */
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

/** Which of a part's tabs fit a strip `limit` px wide, in order (compositeBar.ts updateCompositeSwitcher): tabs while
 * they fit; the open one always, in place of the one before it; and when any are left out, room for the "..." item
 * (`overflow` px), made by dropping the last (or the one before the open one). Even the open one goes when nothing else
 * makes room: VS Code then shows the "..." alone. */
export function fitTabs(
  order: string[],
  active: string,
  size: (id: string) => number,
  limit: number,
  overflow: number,
): string[] {
  const show: string[] = [];
  let used = 0;
  for (const id of order) {
    if (used + size(id) > limit) break;
    show.push(id);
    used += size(id);
  }
  if (order.includes(active) && !show.includes(active)) {
    show.push(active);
    used += size(active);
  }
  const drop = (beforeActive: boolean) => {
    const [gone] = show.length > 1 && beforeActive ? show.splice(-2, 1) : show.splice(-1);
    used -= size(gone);
  };
  while (used > limit && show.length) drop(true);
  if (show.length < order.length) used += overflow;
  while (used > limit && show.length) drop(show.at(-1) === active);
  return order.filter((id) => show.includes(id));
}
