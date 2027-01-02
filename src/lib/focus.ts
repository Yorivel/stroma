/**
 * Where the keyboard is. Whatever opens over the window (a dialog, a window, a menu, a quick pick, the notifications)
 * takes the focus and gives it back through {@link holdFocus}, as VS Code's do (quickInputController.ts
 * previousFocusElement); with nothing left to give it to, it goes to the open tab's content
 * (notificationsCenter.ts:370 `activeGroup.focus()`), which says what takes it with {@link takesFocus}.
 */
import { tick } from 'svelte';
import { attachment } from './attach';

/** The mark {@link takesFocus} leaves. */
const TAKES = 'data-takes-focus';
const GROUP = '[data-group]';
/** A group of tabs that isn't the active one: the keyboard goes there only when the user does. */
export const OTHER_GROUP = '[data-group]:not([data-active])';
/** What holds a view or a window: focused itself while what is in it is still being read. */
const FRAME = '[aria-modal="true"], [data-view-frame]';

/** Whether `at` can have the keyboard: hidden in its place (the title bar's search box) it can't either. */
const canFocus = (at: Element) => at.checkVisibility({ visibilityProperty: true });

/** Whether no part of the window has the keyboard: what had it is gone or hidden, or it waits in an empty group. */
export function nothingFocused(): boolean {
  const at = document.activeElement;
  return !at || at === document.body || at.matches(GROUP) || !canFocus(at);
}

/** Puts the focus into the open tab: on what its content marked with {@link takesFocus}. A window that is open over it
 *  (but `closing`, on its way out) keeps the keyboard instead. */
export function focusContent(closing?: Element | null): void {
  const modal = [...document.querySelectorAll<HTMLElement>('[aria-modal="true"]')].findLast((m) => m !== closing);
  if (modal?.contains(document.activeElement)) return;
  const content = [...(modal ?? document).querySelectorAll<HTMLElement>(`[${TAKES}]`)].find(
    (e) => e.checkVisibility() && (modal || !e.closest(`${FRAME}, ${OTHER_GROUP}`)),
  );
  // (a group with nothing for it yet has it itself: no keys go to the one before)
  (content ?? modal ?? document.querySelector<HTMLElement>(`${GROUP}[data-active]`))?.focus({ preventScroll: true });
}

/** Puts the focus on what takes it in the view `inside` is in; on the view itself while that is still being read. */
export function focusFrame(inside: Element | null | undefined): void {
  const frame = inside?.closest<HTMLElement>(FRAME);
  const takes = [...(frame?.querySelectorAll<HTMLElement>(`[${TAKES}]`) ?? [])].find(canFocus);
  (takes ?? frame)?.focus({ preventScroll: true });
}

/**
 * Remembers what has the focus; the answer gives it back when what opened (`own`) closes. Not when the focus is
 * elsewhere by then (a click took it, or what a menu's entry opened).
 */
export function holdFocus(): (own?: Element | null) => void {
  const before = document.activeElement;
  return (own) => {
    if (!nothingFocused() && !own?.contains(document.activeElement)) return;
    if (before instanceof HTMLElement && before !== document.body && before.isConnected && canFocus(before))
      before.focus();
    else focusContent(own);
  };
}

/** How many windows and dialogs are open over Stroma's window. */
let over = 0;

/** Marks that one of them is open (`:root[data-modal]`: the title bar's buttons dim); the answer, that it has closed.
 *  A question may lie over a dialog: the mark goes with the last. */
export function holdWindow(): () => void {
  over += 1;
  document.documentElement.dataset.modal = '';
  return () => {
    over -= 1;
    if (!over) delete document.documentElement.dataset.modal;
  };
}

/** Puts the dialogs that are open below a card that comes over the whole window, which has the keyboard from then on; the
 *  answer brings them back up. One that opens later lies over the card, as always. */
export function coverDialogs(): () => void {
  const open = [...document.querySelectorAll<HTMLElement>('.monaco-dialog-modal-block')];
  const count = (dialog: HTMLElement, by: number) => {
    const covers = Number(dialog.dataset.covered ?? 0) + by;
    if (covers) dialog.dataset.covered = String(covers);
    else delete dialog.dataset.covered;
  };
  for (const dialog of open) count(dialog, 1);
  return () => open.forEach((dialog) => count(dialog, -1));
}

/** `{@attach takesFocus()}`: this is what the keyboard uses in what a tab, a window or a view shows (its list, or the page
 *  to scroll). It takes the focus as it shows: in a window or a view when that has it itself, in a tab when nothing has. */
export const takesFocus = attachment((node: HTMLElement) => {
  node.setAttribute(TAKES, '');
  void tick().then(() => {
    if (!node.isConnected) return;
    const frame = node.closest(FRAME);
    if (!frame) {
      if (nothingFocused()) focusContent();
    } else if (document.activeElement === frame) node.focus({ preventScroll: true });
  });
});

/**
 * `{@attach keepsFocus()}` on a list: a press anywhere in it puts the focus on the list itself, not on the row pressed,
 * so a drag, or a row that goes, leaves the keyboard in the list (listWidget.ts MouseController.onMouseDown: domFocus).
 */
export const keepsFocus = attachment((node: HTMLElement) => {
  const press = (e: MouseEvent) => {
    if (e.target instanceof Element && e.target.closest('input, textarea, [contenteditable="true"]')) return;
    e.preventDefault();
    node.focus({ preventScroll: true });
  };
  node.addEventListener('mousedown', press);
  return { destroy: () => node.removeEventListener('mousedown', press) };
});
