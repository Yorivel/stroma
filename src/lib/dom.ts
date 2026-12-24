/**
 * Small DOM helpers the components share.
 */
import { tick } from 'svelte';
import { log } from './log';
import { attachment } from './attach';

/**
 * `{@attach fadeIn(src)}` on a picture: hidden until it has loaded, then it fades in (app.css `img.fade-in`), and a
 * `.fade-placeholder` beside it fades out, so a placeholder never gives way to an empty box first. One from the
 * cache shows at once, without the fade; a new address hides it again until that one has loaded.
 */
function fadeInAction(img: HTMLImageElement, _src?: string | null) {
  img.classList.add('fade-in');
  const loaded = () => img.classList.add('loaded');
  const check = () => {
    img.classList.toggle('loaded', img.complete && img.naturalWidth > 0);
  };
  img.addEventListener('load', loaded);
  check();
  return {
    update: check,
    destroy: () => img.removeEventListener('load', loaded),
  };
}

/** The one observer behind [`inView`] (made on first use). */
let viewObserver: IntersectionObserver | undefined;

/**
 * `{@attach inView()}`: the element has the class `in-view` while any of it is on screen (scrolled into its list's view), so
 * what only matters when seen, as the skeletons' shimmer, runs for those alone: a list of hundreds kept them all
 * running before.
 */
function inViewAction(node: Element) {
  viewObserver ??= new IntersectionObserver((entries) => {
    for (const e of entries) e.target.classList.toggle('in-view', e.isIntersecting);
  });
  viewObserver.observe(node);
  return { destroy: () => viewObserver?.unobserve(node) };
}

/** Scrolls the element in `container` that matches `selector` into view (as little as needed), after the DOM updates. */
export async function reveal(container: ParentNode | null | undefined, selector: string): Promise<void> {
  await tick();
  container?.querySelector(selector)?.scrollIntoView({ block: 'nearest' });
}

/**
 * Whether a key press comes from a text field, where the app's shortcuts are left alone. A field inside an element
 * marked `data-shortcuts` takes them anyway (the find box: Ctrl+F there selects its text again).
 */
export function fromTextField(e: Event): boolean {
  const target = e.target;
  return (
    target instanceof Element &&
    target.closest('input, textarea, [contenteditable="true"]') !== null &&
    target.closest('[data-shortcuts]') === null
  );
}

/** Puts `text` on the clipboard (the menus' Copy entries); a failure is only logged, as VS Code's is. */
export async function copyText(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
  } catch (e) {
    log.warn(`copying failed: ${e}`);
  }
}

/** What can take focus (VS Code's modalEditorPart.ts MODAL_FOCUSABLE_SELECTOR). */
const FOCUSABLE =
  'a[href], area[href], button, input, select, textarea, iframe, object, embed, [contenteditable="true"], [tabindex]';

/** What Tab stops at inside `root`, in Tab order (modalEditorPart.ts' getModalTabbableElements). */
export function tabbable(root: HTMLElement): HTMLElement[] {
  const visible = (e: HTMLElement) => {
    for (let at: HTMLElement | null = e; at && at !== root; at = at.parentElement) {
      const style = getComputedStyle(at);
      if (at.hidden || at.ariaHidden === 'true' || style.display === 'none' || style.visibility === 'hidden')
        return false;
    }
    return true;
  };
  const all = [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
    (e) => e.tabIndex >= 0 && !e.matches(':disabled') && !e.closest('[inert]') && visible(e),
  );
  // (positive tabindex first, in its order; then the rest in document order)
  return [
    ...all.filter((e) => e.tabIndex > 0).sort((a, b) => a.tabIndex - b.tabIndex),
    ...all.filter((e) => !e.tabIndex),
  ];
}

/**
 * Keeps Tab inside `root` (a modal): past the last stop to the first, Shift+Tab before the first to the last. Also
 * from `root` itself or from outside it (focused on opening: Shift+Tab there would leave).
 */
export function trapTab(e: KeyboardEvent, root: HTMLElement): void {
  if (e.key !== 'Tab' || e.ctrlKey || e.altKey || e.metaKey) return;
  const stops = tabbable(root);
  const target = e.shiftKey ? stops.at(-1) : stops[0];
  const boundary = e.shiftKey ? stops[0] : stops.at(-1);
  const at = document.activeElement as HTMLElement | null;
  if (target && (at === boundary || !at || !stops.includes(at))) {
    e.preventDefault();
    target.focus();
  }
}

export const fadeIn = attachment(fadeInAction);

export const inView = attachment(inViewAction);

/** Ctrl+A outside a text field: the text of the page or log the keyboard is in, never that of the whole window
 *  (editorExtensions.ts SelectAllCommand). Whether it was for this. */
export function selectAllHere(): boolean {
  const at = document.activeElement;
  if (at?.matches('input, textarea, [contenteditable="true"]')) return false; // (its own)
  if (at && at !== document.body && getComputedStyle(at).userSelect === 'text') getSelection()?.selectAllChildren(at);
  return true;
}
