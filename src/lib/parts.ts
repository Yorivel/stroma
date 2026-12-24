/**
 * The window's parts, for F6 (navigationActions.ts FocusNextPart / FocusPreviousPart): each says which it is with
 * `data-part`. Those that don't show are passed over.
 */
import { focusContent } from './focus';

/** In VS Code's order (findVisibleNeighbour). */
const ORDER = ['editor', 'panel', 'secondary', 'status', 'activity', 'sidebar'];

/** The part to go to from `from` (null: from none, so to the editor), of those that show. */
export function nextPart(from: string | null, shown: string[], by: -1 | 1): string | undefined {
  const parts = ORDER.filter((p) => shown.includes(p));
  if (from === null || !parts.includes(from)) return parts[0];
  return parts[(parts.indexOf(from) + by + parts.length) % parts.length];
}

/** The lists, which a view is focused at before its sections' headers (viewPaneContainer.ts focus). */
const LIST = ':is([role="tree"], [role="listbox"])[tabindex="0"]';

/** Puts the keyboard in the next part of the window (1), the one before (-1), or the one named. */
export function focusPart(to: -1 | 1 | 'secondary') {
  const parts = [...document.querySelectorAll<HTMLElement>('[data-part]')].filter((p) => p.checkVisibility());
  const from = document.activeElement?.closest<HTMLElement>('[data-part]')?.dataset.part ?? null;
  const shown = parts.map((p) => p.dataset.part ?? '');
  const name = typeof to === 'string' ? to : nextPart(from, shown, to);
  const part = parts.find((p) => p.dataset.part === name);
  if (!part) return;
  if (name === 'editor') {
    focusContent();
    if (part.contains(document.activeElement)) return;
  }
  // (what the part's own content marks as the keyboard's, else the first thing Tab reaches: a view's before its title's)
  const first = (selector: string, of: ParentNode = part) =>
    [...of.querySelectorAll<HTMLElement>(selector)].find((e) => e.checkVisibility() && !e.closest('[inert]'));
  const content = first('.content, .panes');
  const tabbable = 'button:not([tabindex="-1"], :disabled), input, [tabindex="0"]';
  const target =
    part.tabIndex >= 0
      ? part
      : (first('[data-takes-focus]') ??
        (content && (first(LIST, content) ?? first(tabbable, content))) ??
        first(tabbable));
  target?.focus({ preventScroll: true });
}
