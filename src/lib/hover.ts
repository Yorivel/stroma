/**
 * Tooltips as VS Code's workbench hovers, as an attachment: `<button {@attach hover({ text: 'Mods', placement: 'right' })}>`.
 *
 * Taken from VS Code (platform/hover/browser/hover.css, base/browser/ui/hover/hoverWidget.*, contrib/modernUI/.../
 * frostedGlass.css): a compact box (12 px, 2 px 8 px, 3 px corners) on frosted glass with a 6 px pointer whose centre
 * sits on the box's edge, 3 px from the element (the pointer's size); every workbench hover has it, the status bar's
 * too (checked live). It shows after {@link SHOW_DELAY} ms; while another shows, or within {@link WARM_FOR} ms of one
 * hiding, at once and without the 100 ms fade (hoverService.ts isInstantlyHovering). It hides {@link LEAVE_GRACE} ms
 * after the pointer leaves the element unless it comes back (hoverWidget.ts CompositeMouseTracker), at once when the
 * pointer presses, and on a key, except a modifier alone or a key a shortcut used (hoverService.ts:554-572). One
 * tooltip element is shared by the whole window; styles: `.workbench-hover` in app.css.
 */
import type { Action } from 'svelte/action';
import { attachment } from './attach';

/** Which side of the element the tooltip appears on. */
export type Placement = 'right' | 'top' | 'bottom';

/** What the tooltip says and where it goes. */
export interface HoverOptions {
  text: string;
  placement?: Placement;
  /** Only while its text, or some in it, is cut off by the room it has (the three dots). */
  whenCut?: boolean;
  /** No pointer: the box touches the element, aligned to its start (VS Code's plain delayed hover, as on the empty
   * editor's shortcuts: checked live, 0 px above, left edges aligned). */
  plain?: boolean;
}

/** workbench.hover.delay's default on Windows (workbench.contribution.ts:757-763). */
const SHOW_DELAY = 500;
/** After a hover hides, the next one shows at once for this long (hover.ts, isInstantlyHovering). */
const WARM_FOR = 200;
/** How long the pointer may be off the element before the tooltip hides (hoverWidget.ts CompositeMouseTracker). */
const LEAVE_GRACE = 200;
/** The pointer's size, which is also the gap between the element and the box (hoverWidget.ts, Constants.PointerSize). */
const POINTER = 3;
/** Closest a tooltip comes to the window's edge. */
const MARGIN = 4;

let container: HTMLDivElement | null = null;
let box: HTMLDivElement;
let pointer: HTMLDivElement;
/** The element whose tooltip shows. */
let owner: HTMLElement | null = null;
/** The element whose tooltip is about to show (its delay is running). */
let pending: HTMLElement | null = null;
let timer = 0;
let leaveTimer = 0;
let hiddenAt = -Infinity;

function element(): HTMLDivElement {
  if (!container) {
    container = document.createElement('div');
    container.className = 'workbench-hover-container';
    container.hidden = true;
    box = document.createElement('div');
    box.className = 'workbench-hover glass';
    box.setAttribute('role', 'tooltip');
    pointer = document.createElement('div');
    pointer.className = 'workbench-hover-pointer';
    container.append(box, pointer);
    document.body.append(container);
  }
  return container;
}

const isCut = (target: HTMLElement): boolean =>
  [target, ...target.querySelectorAll('*')].some(
    (e) => e.scrollWidth > e.clientWidth && getComputedStyle(e).textOverflow === 'ellipsis',
  );

function show(target: HTMLElement, options: HoverOptions, warm: boolean) {
  if (!target.isConnected) return; // (gone while its delay ran)
  if (document.documentElement.classList.contains('dragging-view')) return; // (none mid-drag)
  if (!options.text) return; // (nothing to say, for now)
  if (options.whenCut && !isCut(target)) return;
  const el = element();
  const placement = options.placement ?? 'bottom';
  box.textContent = options.text;
  el.classList.toggle('fade-in', !warm);
  el.hidden = false;
  // (the pointer is named after the box's side it sits on: right of the element = the box's left side)
  pointer.className = `workbench-hover-pointer ${placement === 'right' ? 'left' : placement === 'top' ? 'bottom' : 'top'}`;

  const plain = options.plain ?? false;
  pointer.hidden = plain;
  const t = target.getBoundingClientRect();
  el.style.left = el.style.top = '0'; // (measured at the window's start: the last spot can narrow a wrapping box)
  const b = el.getBoundingClientRect();
  const gap = plain ? 0 : POINTER;
  let x: number;
  let y: number;
  if (placement === 'right') {
    x = t.right + gap;
    y = t.top + (t.height - b.height) / 2;
  } else {
    x = plain ? t.left : t.left + (t.width - b.width) / 2;
    y = placement === 'top' ? t.top - b.height - gap : t.bottom + gap;
  }
  x = Math.max(MARGIN, Math.min(x, window.innerWidth - b.width - MARGIN));
  y = Math.max(MARGIN, Math.min(y, window.innerHeight - b.height - MARGIN));
  el.style.left = `${Math.round(x)}px`;
  el.style.top = `${Math.round(y)}px`;
  // The pointer aims at the element's centre, even when the window's edge pushed the box off-centre.
  if (placement === 'right') pointer.style.cssText = `top: ${Math.round(t.top + t.height / 2 - y - POINTER)}px`;
  else pointer.style.cssText = `left: ${Math.round(t.left + t.width / 2 - x - POINTER)}px`;
  owner = target;
}

/** Hides the tooltip showing or about to (a view's drag starting: VS Code shows none mid-drag). */
export function hide() {
  clearTimeout(timer);
  clearTimeout(leaveTimer);
  pending = null;
  if (container && !container.hidden) {
    container.hidden = true;
    hiddenAt = performance.now();
  }
  owner = null;
}

// A key hides it, unless it is a modifier alone or a shortcut used it (it marks the key: commands.ts ShortcutDispatcher).
// (Bubbling, so shortcuts and focused widgets have had the key first.)
const MODIFIERS = new Set(['Shift', 'Control', 'Alt', 'Meta']);
if (typeof window !== 'undefined') {
  window.addEventListener('keydown', (e) => {
    if (!MODIFIERS.has(e.key) && !e.defaultPrevented) hide();
  });
}

/** Shows a tooltip for the element; see the module comment. */
const hoverAction: Action<HTMLElement, HoverOptions> = (node, initial) => {
  let options = initial;

  const enter = () => {
    clearTimeout(leaveTimer);
    if (owner === node) return; // (back within the grace: it stays)
    clearTimeout(timer);
    const warm = owner !== null || performance.now() - hiddenAt < WARM_FOR;
    pending = node;
    timer = window.setTimeout(
      () => {
        pending = null;
        show(node, options, warm);
      },
      warm ? 0 : SHOW_DELAY,
    );
  };
  const leave = () => {
    if (pending === node) {
      clearTimeout(timer);
      pending = null;
    }
    if (owner === node) leaveTimer = window.setTimeout(hide, LEAVE_GRACE);
  };
  // (the keyboard's focus shows it as the pointer does, but in a text box: hoverService.ts setupManagedHover onFocus)
  const focused = () => {
    if (node.matches(':focus-visible') && !node.matches('input, textarea')) enter();
  };
  const blurred = () => {
    if (owner === node || pending === node) hide();
  };
  node.addEventListener('focus', focused);
  node.addEventListener('blur', blurred);
  node.addEventListener('pointerenter', enter);
  node.addEventListener('pointerleave', leave);
  node.addEventListener('pointerdown', hide);

  return {
    update(next) {
      options = next;
      if (owner === node) box.textContent = next.text;
    },
    destroy() {
      node.removeEventListener('focus', focused);
      node.removeEventListener('blur', blurred);
      node.removeEventListener('pointerenter', enter);
      node.removeEventListener('pointerleave', leave);
      node.removeEventListener('pointerdown', hide);
      if (owner === node || pending === node) hide();
    },
  };
};

export const hover = attachment(hoverAction);
