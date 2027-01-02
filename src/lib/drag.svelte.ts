/**
 * Dragging rows, cards and files into lists: one contract between what is dragged and what takes it, as VS Code's lists
 * have (base/browser/ui/list/list.ts IListDragAndDrop: a label, and a reaction to being dragged over). A source calls
 * {@link Drag.press} with what it is ({@link Dragged}); an element that takes drops has {@link takesDrops}. The label at the
 * pointer, the cursor, Escape, scrolling at an edge and opening what is rested on are here, the same for all. Views and
 * tabs have their own (viewdrag.svelte.ts: their strips and overlays), and HTML5 drags are dead in this window (there too).
 * Files from Windows come in through {@link Drag.enter} (Tauri's onDragDropEvent), to the same targets.
 */
import type { Attachment } from 'svelte/attachments';
import { hide as hideHover } from './hover';
import { DRAG_THRESHOLD, swallowClick, trackPointer } from './pointer';
import type { Entry, LibraryView, ListPlace } from './types';

/** What is dragged. */
export type Dragged =
  /** Mods and separators of a mod list, which only that one takes (`of`: two can show side by side). */
  | { kind: 'entries'; of: object; entries: Entry[] }
  /** Mods from elsewhere for the list of `game` (downloads, cards, archives): `put` installs them there, or moves those
   *  that are installed. `files`: the paths of files from Windows (not only archives: `game` is empty without one), which
   *  the whole window takes, and a mod's files. */
  | { kind: 'mods'; game: string; put: (place: ListPlace) => void; files?: string[] }
  /** A game of the Storage page: `move` moves it to another library. */
  | { kind: 'game'; library: string; move: (to: LibraryView) => void; refuses: (to: LibraryView) => string | undefined }
  /** A row of a tree or a list, which only that one takes (`of`). */
  | { kind: 'row'; of: object; key: string };

/** What a target says to a drag over it (list.ts IListDragOverReaction). */
export interface Reaction {
  accept: boolean;
  /** Shown under the label: where it would land, or why it can't. */
  says?: string;
  /** What opens when the pointer rests on it (a folded group; `key` tells one from another): after `after` ms, 500 unless
   *  given (abstractTree.ts autoExpand). */
  open?: { key: string; run: () => void; after?: number };
  /** Written over the editor, which is all that takes it then (VS Code's drop overlay). */
  sheet?: string;
}

/** An element that takes drops. */
export interface DropPlace {
  /** The pointer is over it, at `at`: what would happen; null: it has nothing to say to this drag (nor does one that
   *  refuses without a word), and what it lies in is asked. */
  over: (dragged: Dragged, at: { x: number; y: number; element: Element }) => Reaction | null;
  drop: (dragged: Dragged) => void;
  /** The drag went elsewhere, or ended (after `drop`). */
  leave?: () => void;
  /** It scrolls by itself with the pointer near its edge, this way. */
  scrolls?: 'x' | 'y';
}

const REFUSED: Reaction = { accept: false };
const OPENS_AFTER = 500;

/** How far a list scrolls in a frame with the pointer `at` px into its `size`: 30 % of how far it is into the 35 px band
 *  at an edge, at most 14 px (listView.ts:1556-1595). */
export function edgeScroll(at: number, size: number): number {
  const EDGE = 35;
  if (at < EDGE) return Math.max(-14, Math.floor(0.3 * (at - EDGE)));
  if (at > size - EDGE) return Math.min(14, Math.floor(0.3 * (at - (size - EDGE))));
  return 0;
}

const places = new WeakMap<Element, DropPlace>();

/** The element takes drops. */
export const takesDrops =
  (place: DropPlace): Attachment =>
  (element) => {
    places.set(element, place);
    return () => {
      places.delete(element);
      drag.gone(element);
    };
  };

class Drag {
  /** What is dragged, once a press has become a drag. */
  dragged = $state.raw<Dragged | null>(null);
  /** What the label at the pointer says (empty: Windows draws its own). */
  label = $state('');
  x = $state(0);
  y = $state(0);
  /** What the target under the pointer says. */
  reaction = $state.raw<Reaction | null>(null);

  /** Before `target` takes what is dropped on it: its group of tabs becomes the active one. */
  onbeforedrop: (target: Element) => void = () => {};

  #stop: (() => void) | null = null;
  /** The innermost target under the pointer. */
  #over: Element | null = null;
  /** It, or one it lies in: the one that takes the drop. */
  #takes: Element | null = null;
  #frame = 0;
  /** How far the target was scrolled when it was last looked at. */
  #scrolled = '';
  #rest = 0;
  #restingOn: string | undefined;

  /** A press that becomes a drag of `what()` once it moves far enough. */
  press(e: PointerEvent, what: () => { dragged: Dragged; label: string } | null) {
    if (e.button !== 0) return;
    let moving = false;
    this.#stop = trackPointer(e, {
      move: (m) => {
        if (!moving && Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) <= DRAG_THRESHOLD) return;
        if (!moving) {
          const source = what();
          if (!source) return this.#stop?.();
          moving = true;
          hideHover();
          this.#start(source.dragged, source.label);
        }
        this.move(m.clientX, m.clientY);
      },
      end: (_, released) => {
        if (moving) swallowClick(); // (it would select or open what was dragged)
        if (moving) this.end(released);
      },
      cancel: () => {
        if (moving) this.end(false);
        return moving;
      },
    });
  }

  /** Files from Windows came over the window. */
  enter(dragged: Dragged, label: string) {
    this.end(false);
    this.#start(dragged, label);
  }

  #start(dragged: Dragged, label: string) {
    this.dragged = dragged;
    this.label = label;
    // (Windows' drag cursors, as a dragged view's: app.css)
    document.documentElement.classList.add('dragging-view');
  }

  move(x: number, y: number) {
    if (!this.dragged) return;
    this.x = x;
    this.y = y;
    this.again();
    this.#frame ||= requestAnimationFrame(this.#each);
  }

  /** Looks again at what is under the pointer: something changed there. */
  again() {
    const { dragged, x, y } = this;
    if (!dragged) return;
    const element = document.elementFromPoint(x, y);
    let over = element;
    while (over && !places.has(over)) over = over.parentElement;
    if (over !== this.#over) this.#leave();
    this.#over = over;
    this.reaction = this.#ask(dragged, { x, y, element });
    document.documentElement.classList.toggle('drop-here', this.reaction.accept);
    this.#restOn(this.reaction.open);
  }

  /** What the targets under the pointer say, from the innermost out. */
  #ask(dragged: Dragged, at: { x: number; y: number; element: Element | null }): Reaction {
    let open: Reaction['open'];
    this.#takes = null;
    for (let place = this.#over; place; place = place.parentElement) {
      const says = places.get(place)?.over(dragged, { ...at, element: at.element! });
      open ??= says?.open;
      if (!says?.accept && !says?.says) continue;
      if (says.accept) this.#takes = place;
      return { ...says, open };
    }
    return { ...REFUSED, open };
  }

  /** Each frame of a drag: the target scrolls near its edge, and what the wheel or that brought under the pointer is
   *  looked at. */
  #each = () => {
    this.#frame = 0;
    if (!this.dragged) return;
    const over = this.#over;
    const way = over && places.get(over)?.scrolls;
    if (over && way) {
      const box = over.getBoundingClientRect();
      if (way === 'y') over.scrollTop += edgeScroll(this.y - box.top, box.height);
      else over.scrollLeft += edgeScroll(this.x - box.left, box.width);
      const at = `${over.scrollLeft} ${over.scrollTop}`;
      if (at !== this.#scrolled) this.again();
      this.#scrolled = at;
    }
    this.#frame = requestAnimationFrame(this.#each);
  };

  #restOn(open: Reaction['open']) {
    if (open?.key === this.#restingOn) return;
    clearTimeout(this.#rest);
    this.#restingOn = open?.key;
    if (open) this.#rest = window.setTimeout(open.run, open.after ?? OPENS_AFTER);
  }

  #leave() {
    if (this.#over) places.get(this.#over)?.leave?.();
    this.#over = null;
  }

  /** The target `element` isn't there any more. */
  gone(element: Element) {
    if (this.#over === element) this.#over = null;
    if (this.#takes === element) this.#takes = null;
  }

  /** Ends the drag; `drop`: into what is under the pointer, if that takes it. */
  end(drop: boolean) {
    this.#stop?.();
    this.#stop = null;
    cancelAnimationFrame(this.#frame);
    this.#frame = 0;
    this.#restOn(undefined);
    const { dragged } = this;
    if (!dragged) return;
    this.dragged = null; // (what a drop opens isn't dragged over)
    document.documentElement.classList.remove('dragging-view', 'drop-here');
    if (drop && this.#takes) {
      this.onbeforedrop(this.#takes);
      places.get(this.#takes)?.drop(dragged);
    }
    this.#takes = null;
    this.#leave();
    this.reaction = null;
  }
}

/** The one drag (one pointer, one drag at a time). */
export const drag = new Drag();
