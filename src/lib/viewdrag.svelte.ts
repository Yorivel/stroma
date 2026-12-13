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
 */
import { trackPointer } from './pointer';

/** Where a view can be; 'editor': the editor's own tabs. */
export type ViewPart = 'panel' | 'secondary' | 'editor';
/** The parts views move between. */
export type PanePart = Exclude<ViewPart, 'editor'>;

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
/** How a strip takes a tab: the share of each side that forces that side, and how long the pointer rests on a tab
 * before it opens (base/browser/dnd.ts DelayedDragHandler; multiEditorTabsControl.ts DRAG_OVER_OPEN_TAB_THRESHOLD). */
const RULES = { pane: { edge: 0.4, open: 800 }, editor: { edge: 0.5, open: 1500 } };
const rules = (part: ViewPart) => (part === 'editor' ? RULES.editor : RULES.pane);

class ViewDrag {
  /** The view being dragged, once the press has become a drag. */
  view = $state<string | null>(null);
  /** Where it would land now; null over nowhere that takes it. */
  over = $state<ViewDrop | null>(null);
  /** The tab's picture following the pointer, its top-left corner on the pointer: VS Code hands the browser the tab
   * itself (`setDragImage(element, 0, 0)`, `CompositeDragAndDropObserver.registerDraggable`, dnd.ts). */
  image = $state<{ node: HTMLElement; x: number; y: number } | null>(null);

  /** Moves the view (`onmove`) and opens a tab rested on (`onopen`): set by the workbench. */
  onmove: (view: string, drop: ViewDrop) => void = () => {};
  onopen: (view: string, part: ViewPart) => void = () => {};

  /** The part the dragged tab comes from. */
  #from: ViewPart = 'panel';

  #rest = 0;
  #restingOn: string | null = null;

  /** A press on a view's tab: a drag once it moves far enough. */
  press(e: PointerEvent, view: string, tab: HTMLElement, from: ViewPart) {
    if (e.button !== 0) return;
    this.#from = from;
    const start = { x: e.clientX, y: e.clientY };
    let moving = false;
    let node: HTMLElement | null = null;
    const stop = trackPointer(e, {
      move: (ev) => {
        if (!moving && Math.hypot(ev.clientX - start.x, ev.clientY - start.y) <= DRAG_THRESHOLD) return;
        if (!moving) {
          moving = true;
          this.view = view;
          document.documentElement.classList.add('dragging-view');
          node = snapshot(tab);
        }
        this.image = { node: node!, x: ev.clientX, y: ev.clientY };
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
    document.documentElement.classList.remove('dragging-view', 'drop-here');
  }

  #track(x: number, y: number) {
    const at = document.elementFromPoint(x, y);
    const strip = at?.closest<HTMLElement>('[data-view-part]');
    const part = strip?.dataset.viewPart as ViewPart | undefined;
    const takes = !!part && (part === 'editor') === (this.#from === 'editor');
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
    const was = this.over?.target === target ? this.over.before : null;
    const { edge } = rules(part);
    const before =
      x <= r.left + r.width * edge ? true : x > r.right - r.width * edge ? false : (was ?? x <= r.left + r.width / 2);
    this.over = { part, target, before };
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
export function snapshot(el: HTMLElement): HTMLElement {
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
