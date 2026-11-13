/**
 * Tooltips in VS Code's style, as a Svelte action: `<button use:hover={{ text: 'Mods', placement: 'right' }}>`.
 *
 * One tooltip element is shared by the whole window. It appears after {@link SHOW_DELAY} ms over an element; once
 * one has shown, moving straight to the next element shows its tooltip at once (as VS Code does along the activity
 * bar). It hides when the pointer leaves or presses. Styles: `.hover` in app.css.
 */
import type { Action } from 'svelte/action';

/** Which side of the element the tooltip appears on. */
export type Placement = 'right' | 'top' | 'bottom';

/** What the tooltip says and where it goes. */
export interface HoverOptions {
  text: string;
  placement?: Placement;
}

/** How long the pointer rests on an element before its tooltip shows. */
const SHOW_DELAY = 500;
/** After a tooltip hides, the next one shows without delay for this long. */
const WARM_FOR = 300;
/** Space between the element and the tooltip (the pointer sits in it). */
const GAP = 6;
/** Closest a tooltip comes to the window's edge. */
const MARGIN = 4;

let box: HTMLDivElement | null = null;
let owner: HTMLElement | null = null;
let timer = 0;
let hiddenAt = 0;

function tooltip(): HTMLDivElement {
  if (!box) {
    box = document.createElement('div');
    box.className = 'hover';
    box.setAttribute('role', 'tooltip');
    box.hidden = true;
    document.body.append(box);
  }
  return box;
}

function show(target: HTMLElement, options: HoverOptions) {
  const el = tooltip();
  const placement = options.placement ?? 'bottom';
  el.textContent = options.text;
  el.dataset.placement = placement;
  el.hidden = false;

  const t = target.getBoundingClientRect();
  const b = el.getBoundingClientRect();
  let x: number;
  let y: number;
  if (placement === 'right') {
    x = t.right + GAP;
    y = t.top + (t.height - b.height) / 2;
  } else {
    x = t.left + (t.width - b.width) / 2;
    y = placement === 'top' ? t.top - b.height - GAP : t.bottom + GAP;
  }
  x = Math.max(MARGIN, Math.min(x, window.innerWidth - b.width - MARGIN));
  y = Math.max(MARGIN, Math.min(y, window.innerHeight - b.height - MARGIN));
  el.style.left = `${Math.round(x)}px`;
  el.style.top = `${Math.round(y)}px`;
  // The pointer keeps aiming at the element's centre when the box was pushed off-centre by the window edge.
  el.style.setProperty('--arrow-x', `${Math.round(t.left + t.width / 2 - x)}px`);
  owner = target;
}

function hide() {
  clearTimeout(timer);
  if (box && !box.hidden) {
    box.hidden = true;
    hiddenAt = performance.now();
  }
  owner = null;
}

/** Shows a tooltip for the element; see the module comment. */
export const hover: Action<HTMLElement, HoverOptions> = (node, initial) => {
  let options = initial;

  const enter = () => {
    clearTimeout(timer);
    const warm = performance.now() - hiddenAt < WARM_FOR;
    timer = window.setTimeout(() => show(node, options), warm ? 0 : SHOW_DELAY);
  };
  node.addEventListener('pointerenter', enter);
  node.addEventListener('pointerleave', hide);
  node.addEventListener('pointerdown', hide);

  return {
    update(next) {
      options = next;
      if (owner === node && box) box.textContent = next.text;
    },
    destroy() {
      node.removeEventListener('pointerenter', enter);
      node.removeEventListener('pointerleave', hide);
      node.removeEventListener('pointerdown', hide);
      if (owner === node) hide();
    },
  };
};
