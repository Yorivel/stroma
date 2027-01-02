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
 *
 * An editor's tab goes to other groups of tabs too, and so does a whole group by the empty end of its strip (editorDropTarget.ts;
 * the strips and groups have `data-group`): along a strip between its tabs, or over what a group shows, where a sheet covers
 * the half it would split off, or all of it. Ctrl copies, Alt keeps it from splitting; both count while the pointer rests.
 * A file or profile dragged from the side bar opens there in the same way.
 */
import { edgeScroll } from './drag.svelte';
import { dropSide, halfAt, type Side } from './grouplayout';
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
  /** For 'editor': the group of tabs it lands in, or at which side of it a new one is made. */
  group?: number;
  side?: Side | null;
  copy?: boolean;
}

/** What is dragged: a container (its tab or activity bar item; an editor's tab) or one view (its pane's header), a whole
 *  group of tabs, or what `open` opens in the group active then (these two without an id). */
export interface ViewDragged {
  kind: 'container' | 'view' | 'group' | 'new';
  id: string;
  /** The group of tabs it comes from. */
  group?: number;
  open?: () => void;
}

/** VS Code's drop overlay over a container's content: where it is (in the window) and whose colour it takes. */
export interface DropOverlay {
  x: number;
  y: number;
  w: number;
  h: number;
  /** The colour: panelSection.dropBackground, sideBar.dropBackground or editorGroup.dropBackground. */
  of: 'panel' | 'side' | 'editor';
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
  onopen: (view: string, part: ViewPart, group?: number) => void = () => {};
  takes: (dragged: ViewDragged, part: ViewPart, container?: string) => boolean = () => true;
  /** Whether a group of tabs takes it (`copy`: as a copy). */
  groupTakes: (dragged: ViewDragged, group: number, copy: boolean) => boolean = () => true;

  /** What that is, and the part it comes from. */
  #dragged: ViewDragged = { kind: 'container', id: '' };
  #from: ViewPart = 'panel';
  /** The keys held: Ctrl copies an editor's tab, Alt keeps it from splitting a group. */
  #copy = false;
  #whole = false;

  #rest = 0;
  #frame = 0;
  #restingOn: string | null = null;

  /** A press on a view's tab (or activity bar item, or pane header: `kind` 'view'): a drag once it moves far enough. */
  press(
    e: PointerEvent,
    dragged: ViewDragged,
    /** What follows the pointer: a picture of this, or this text on a label. */
    tab: HTMLElement | string,
    from: ViewPart,
  ) {
    if (e.button !== 0) return;
    this.#from = from;
    this.#dragged = dragged;
    const start = { x: e.clientX, y: e.clientY };
    let moving = false;
    let node: HTMLElement | null = null;
    const keys = new AbortController();
    /** A key pressed or let go while the pointer rests (a browser's drag hears of it in the same way, and the page
     *  doesn't). */
    const key = (ev: KeyboardEvent) => {
      if (!moving || from !== 'editor' || (ev.key !== 'Control' && ev.key !== 'Alt')) return;
      ev.preventDefault();
      ev.stopPropagation();
      this.#held(ev);
      this.#track(this.image!.x, this.image!.y);
    };
    window.addEventListener('keydown', key, { capture: true, signal: keys.signal });
    window.addEventListener('keyup', key, { capture: true, signal: keys.signal });
    trackPointer(e, {
      move: (ev) => {
        if (!moving && Math.hypot(ev.clientX - start.x, ev.clientY - start.y) <= DRAG_THRESHOLD) return;
        if (!moving) {
          moving = true;
          this.view = dragged.id;
          document.documentElement.classList.add('dragging-view');
          hideHover();
          node = typeof tab === 'string' ? label(tab) : snapshot(tab);
        }
        this.image = { node: node!, x: ev.clientX, y: ev.clientY };
        this.#held(ev);
        this.#track(ev.clientX, ev.clientY);
        this.#frame ||= requestAnimationFrame(this.#scrollStrip);
      },
      end: (_, released) => {
        keys.abort();
        const { over } = this;
        if (moving) swallowClick(); // (a pane's header dragged isn't folded by its release)
        this.#end();
        if (moving && released && over) this.onmove(dragged, over);
      },
      cancel: () => {
        keys.abort();
        if (moving) this.#end();
        return moving;
      },
    });
  }

  #held(e: PointerEvent | KeyboardEvent) {
    this.#copy = e.ctrlKey;
    this.#whole = e.altKey;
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
    if (!strip && this.#from === 'editor') {
      this.#restOn(null, undefined);
      this.#trackGroup(at, x, y);
      return;
    }
    if (!strip) {
      this.#restOn(null, undefined);
      this.#trackPanes(at, x, y);
      return;
    }
    this.overlay = null;
    const part = strip?.dataset.viewPart as ViewPart | undefined;
    const dragged = this.#dragged;
    const group = part === 'editor' ? groupOf(strip) : undefined;
    const takes =
      !!part &&
      (part === 'editor') === (this.#from === 'editor') &&
      (group === undefined
        ? this.takes(dragged, part)
        : // (a tab moves along its own strip, also the only one of it)
          (dragged.kind !== 'group' && group === dragged.group) || this.groupTakes(dragged, group, this.#copy));
    document.documentElement.classList.toggle('drop-here', takes);
    if (!strip || !part || !takes) {
      this.#restOn(null, part);
      this.over = null;
      return;
    }
    const tab = at?.closest<HTMLElement>('[data-view-id]');
    const inGroup = group === undefined ? undefined : { group, copy: this.#copy };
    this.#restOn(tab?.dataset.viewId ?? null, part, group);
    if (!tab) {
      // (past the last tab, or an empty part: at the end)
      this.over = { part, ...inGroup, before: false };
      return;
    }
    const target = tab.dataset.viewId!;
    if (target === this.view && part !== 'editor') {
      this.over = null;
      return;
    }
    const r = tab.getBoundingClientRect();
    const same = this.over?.part === part && this.over.group === group && this.over.target === target;
    const was = same ? this.over!.before : null;
    const { edge } = rules(part);
    // (the activity bar's items stack: top and bottom, compositeBarActions.ts updateFromDragging)
    const [at0, size, pos] = part === 'activity' ? [r.top, r.height, y] : [r.left, r.width, x];
    const before =
      pos <= at0 + size * edge ? true : pos > at0 + size * (1 - edge) ? false : (was ?? pos <= at0 + size / 2);
    this.over = { part, ...inGroup, target, before };
  }

  /** Over what a group of tabs shows, under its strip: the sheet over the half that would be split off, or over all. */
  #trackGroup(at: Element | null, x: number, y: number) {
    const host = at?.closest<HTMLElement>('[data-group]');
    const title = host?.querySelector(':scope > .title');
    const group = host && !title?.contains(at) ? groupOf(host) : undefined;
    const takes = group !== undefined && this.groupTakes(this.#dragged, group, this.#copy);
    document.documentElement.classList.toggle('drop-here', takes);
    if (!host || !takes) {
      this.over = null;
      this.overlay = null;
      return;
    }
    const { left, right, top, bottom } = host.getBoundingClientRect();
    const from = title?.getBoundingClientRect().bottom ?? top;
    const room = { x: left, y: from, width: right - left, height: bottom - from };
    const side = this.#whole ? null : dropSide(room, x, y, this.#dragged.kind === 'group');
    const half = halfAt(room, side);
    this.over = { part: 'editor', group, side, copy: this.#copy, before: false };
    this.overlay = { x: half.x, y: half.y, w: half.width, h: half.height, of: 'editor' };
  }

  /** Over a container's content: the pane under the pointer and the half it is in, or the room past the last pane
   *  (viewPaneContainer.ts ViewPaneDropOverlay.positionOverlay, getOverlayBounds). */
  #trackPanes(at: Element | null, x: number, y: number) {
    const host = at?.closest<HTMLElement>('[data-drop-container]');
    const container = host?.dataset.dropContainer;
    const dragged = this.#dragged;
    if (!host || !container || !this.takes(dragged, 'pane', container)) {
      document.documentElement.classList.remove('drop-here');
      this.over = null;
      this.overlay = null;
      return;
    }
    const across = host.dataset.orientation === 'horizontal';
    const of = host.dataset.location === 'panel' ? 'panel' : 'side';
    const pane = at?.closest<HTMLElement>('[data-drop-pane]');
    const panes = [...host.querySelectorAll<HTMLElement>('[data-drop-pane]')].filter(
      (p) => p.closest('[data-drop-container]') === host,
    );
    let box: DropOverlay;
    if (pane && host.contains(pane)) {
      const target = pane.dataset.dropPane!;
      if (dragged.kind === 'view' && target === this.view) {
        this.over = null;
        this.overlay = null;
        document.documentElement.classList.remove('drop-here');
        return;
      }
      const r = pane.getBoundingClientRect();
      const before = across ? x < r.left + r.width / 2 : y < r.top + r.height / 2;
      box = across
        ? { x: before ? r.left : r.left + r.width / 2, y: r.top, w: r.width / 2, h: r.height, of }
        : { x: r.left, y: before ? r.top : r.top + r.height / 2, w: r.width, h: r.height / 2, of };
      this.over = { part: 'pane', container, target, before };
    } else {
      // (the room past the last pane: the views go at the end)
      const r = host.getBoundingClientRect();
      const last = panes.at(-1)?.getBoundingClientRect();
      const from = last ? (across ? last.right : last.bottom) : across ? r.left : r.top;
      box = across
        ? { x: from, y: r.top, w: r.right - from, h: r.height, of }
        : { x: r.left, y: from, w: r.width, h: r.bottom - from, of };
      this.over = { part: 'pane', container, before: false };
    }
    box.w = Math.max(box.w, OVERLAY_MIN.w);
    box.h = Math.max(box.h, OVERLAY_MIN.h);
    this.overlay = box;
    document.documentElement.classList.add('drop-here');
  }

  /** Opens a tab the pointer rests on (not the dragged one's own). */
  #restOn(id: string | null, part: ViewPart | undefined, group?: number) {
    const on = id && `${group ?? ''} ${id}`;
    if (on === this.#restingOn) return;
    clearTimeout(this.#rest);
    this.#restingOn = on;
    if (id && part && (id !== this.view || group !== this.#dragged.group))
      this.#rest = window.setTimeout(() => this.onopen(id, part, group), rules(part).open);
  }
}

const groupOf = (el: Element): number | undefined => {
  const group = el.closest<HTMLElement>('[data-group]')?.dataset.group;
  return group === undefined ? undefined : Number(group);
};

/** A label to follow the pointer (base/browser/ui/dnd/dnd.css). */
function label(text: string): HTMLElement {
  const box = document.createElement('div');
  box.className = 'monaco-drag-image';
  box.style.position = 'static'; // (what it lies in follows the pointer)
  box.textContent = text;
  return box;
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
