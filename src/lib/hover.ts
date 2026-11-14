/**
 * Tooltips as VS Code's workbench hovers, as a Svelte action: `<button use:hover={{ text: 'Mods', placement: 'right' }}>`.
 *
 * Taken from VS Code (platform/hover/browser/hover.css, base/browser/ui/hover/hoverWidget.*, contrib/modernUI/.../
 * frostedGlass.css): a compact box (12 px, 2 px 8 px) on frosted glass with a 6 px pointer whose centre sits on the
 * box's edge, 3 px from the element (the pointer's size). It shows after {@link SHOW_DELAY} ms; within
 * {@link WARM_FOR} ms of the last one hiding it shows at once and without the 100 ms fade. It hides when the pointer
 * leaves or presses, and on any key. One tooltip element is shared by the whole window; styles: `.workbench-hover` in
 * app.css.
 */
import type { Action } from 'svelte/action';

/** Which side of the element the tooltip appears on. */
export type Placement = 'right' | 'top' | 'bottom';

/** What the tooltip says and where it goes. */
export interface HoverOptions {
  text: string;
  placement?: Placement;
  /** Draw the pointer (status bar items have none). */
  pointer?: boolean;
}

/** workbench.hover.delay's default on Windows (workbench.contribution.ts:757-763). */
const SHOW_DELAY = 500;
/** After a hover hides, the next one shows at once for this long (hover.ts, isInstantlyHovering). */
const WARM_FOR = 200;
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

function show(target: HTMLElement, options: HoverOptions, warm: boolean) {
  if (!target.isConnected) return; // (gone while its delay ran)
  const el = element();
  const placement = options.placement ?? 'bottom';
  const withPointer = options.pointer ?? true;
  box.textContent = options.text;
  box.classList.toggle('with-pointer', withPointer);
  el.classList.toggle('fade-in', !warm);
  el.hidden = false;
  pointer.hidden = !withPointer;
  // (the pointer is named after the box's side it sits on: right of the element = the box's left side)
  pointer.className = `workbench-hover-pointer ${placement === 'right' ? 'left' : placement === 'top' ? 'bottom' : 'top'}`;

  const t = target.getBoundingClientRect();
  const b = el.getBoundingClientRect();
  const gap = withPointer ? POINTER : 0;
  let x: number;
  let y: number;
  if (placement === 'right') {
    x = t.right + gap;
    y = t.top + (t.height - b.height) / 2;
  } else {
    x = t.left + (t.width - b.width) / 2;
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

function hide() {
  clearTimeout(timer);
  pending = null;
  if (container && !container.hidden) {
    container.hidden = true;
    hiddenAt = performance.now();
  }
  owner = null;
}

// Any key hides the hover (hoverWidget.ts).
if (typeof window !== 'undefined') window.addEventListener('keydown', hide, true);

/** Shows a tooltip for the element; see the module comment. */
export const hover: Action<HTMLElement, HoverOptions> = (node, initial) => {
  let options = initial;

  const enter = () => {
    clearTimeout(timer);
    const warm = performance.now() - hiddenAt < WARM_FOR;
    pending = node;
    timer = window.setTimeout(
      () => {
        pending = null;
        show(node, options, warm);
      },
      warm ? 0 : SHOW_DELAY,
    );
  };
  node.addEventListener('pointerenter', enter);
  node.addEventListener('pointerleave', hide);
  node.addEventListener('pointerdown', hide);

  return {
    update(next) {
      options = next;
      if (owner === node) box.textContent = next.text;
    },
    destroy() {
      node.removeEventListener('pointerenter', enter);
      node.removeEventListener('pointerleave', hide);
      node.removeEventListener('pointerdown', hide);
      if (owner === node || pending === node) hide();
    },
  };
};
