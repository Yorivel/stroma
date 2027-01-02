/**
 * What Find (Ctrl+F) does in each part of the window, as VS Code's parts each have their own on that key: a list with a
 * search box puts the keyboard in it, a page opens a find box. `{@attach finds(run)}` on a part says so; the one command
 * asks {@link findHere}.
 */
import { attachment } from './attach';
import { OTHER_GROUP } from './focus';

/** What a part's Find does: opens it, and with matches to go through goes to the next (1) or the one before (-1). */
type Finds = (() => void) | { open: () => void; next: (by: -1 | 1) => void };

const parts = new Map<HTMLElement, Finds>();

/** `{@attach finds(run)}`: Find with the keyboard in this part does `run`. */
export const finds = attachment((node: HTMLElement, run: Finds) => {
  parts.set(node, run);
  return { update: (next) => void parts.set(node, next), destroy: () => void parts.delete(node) };
});

/** The part Find is for now (`steps`: of those with matches to go through): in the part that has the keyboard, else in
 *  the open tab, else in a view that shows. Behind an open window nothing is searched. Null: nothing here can be. */
function partHere(steps: boolean): Finds | null {
  const at = document.activeElement;
  const modal = [...document.querySelectorAll('[aria-modal="true"]')].at(-1);
  const shown = [...parts].filter(
    ([part, finds]) =>
      part.checkVisibility() && (!modal || modal.contains(part)) && (!steps || typeof finds !== 'function'),
  );
  const found =
    shown.find(([part]) => part.contains(at)) ??
    shown.find(([part]) => part.closest('main') && !part.closest(OTHER_GROUP)) ??
    shown.at(0);
  return found?.[1] ?? null;
}

/** What Find does now (null: nothing here can be searched). */
export function findHere(): (() => void) | null {
  const part = partHere(false);
  return typeof part === 'function' ? part : (part?.open ?? null);
}

/** Find Next (1) or Find Previous (-1) there (F3, Shift+F3); null: nothing here has matches to go through. */
export function findNextHere(by: -1 | 1): (() => void) | null {
  const part = partHere(true);
  return part && typeof part !== 'function' ? () => part.next(by) : null;
}
