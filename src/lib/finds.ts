/**
 * What Find (Ctrl+F) does in each part of the window, as VS Code's parts each have their own on that key: a list with a
 * search box puts the keyboard in it, a page opens a find box. `{@attach finds(run)}` on a part says so; the one command
 * asks {@link findHere}.
 */
import { attachment } from './attach';

const parts = new Map<HTMLElement, () => void>();

/** `{@attach finds(run)}`: Find with the keyboard in this part does `run`. */
export const finds = attachment((node: HTMLElement, run: () => void) => {
  parts.set(node, run);
  return { update: (next) => void parts.set(node, next), destroy: () => void parts.delete(node) };
});

/** What Find does now: in the part that has the keyboard, else in the open tab, else in a view that shows. Behind an
 *  open window nothing is searched. Null: nothing here can be. */
export function findHere(): (() => void) | null {
  const at = document.activeElement;
  const modal = [...document.querySelectorAll('[aria-modal="true"]')].at(-1);
  const shown = [...parts].filter(([part]) => part.checkVisibility() && (!modal || modal.contains(part)));
  const found =
    shown.find(([part]) => part.contains(at)) ?? shown.find(([part]) => part.closest('main')) ?? shown.at(0);
  return found?.[1] ?? null;
}
