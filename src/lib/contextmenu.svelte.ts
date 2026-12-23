/**
 * Context menus, as VS Code opens them (contextMenuHandler.ts, contextview.ts): `{@attach contextmenu((target) => entries)}`
 * on a part opens its menu at the pointer on a right-click, or under the focused element (a list's focused row) on
 * Shift+F10 or the Menu key (with its first item highlighted); entries `null` or empty: no menu. One menu at a time, drawn by the page
 * (`Workbench.svelte` renders {@link contextMenu}'s `open`), and the focus goes back where it was when it closes.
 */
import { attachment } from './attach';
import { holdFocus } from './focus';
import type { MenuEntry } from './types';

/** An open context menu: where, and whether the keyboard opened it. */
export interface OpenContextMenu {
  entries: MenuEntry[];
  x: number;
  y: number;
  keyboard: boolean;
  /** Gives the focus back to what had it. */
  giveBack: ReturnType<typeof holdFocus>;
}

class ContextMenuState {
  open = $state<OpenContextMenu | null>(null);

  show(entries: MenuEntry[], x: number, y: number, keyboard: boolean) {
    // (one menu in another's place: what had the focus before the first gets it)
    const giveBack = this.open?.giveBack ?? holdFocus();
    this.open = { entries, x, y, keyboard, giveBack };
  }

  close() {
    const giveBack = this.open?.giveBack;
    this.open = null;
    giveBack?.(document.activeElement?.closest('.monaco-menu-container'));
  }
}

export const contextMenu = new ContextMenuState();

/** Whether `e` is the keyboard's context menu key: Shift+F10 or the Menu key (VS Code's). */
export const isMenuKey = (e: KeyboardEvent) => (e.shiftKey && e.key === 'F10') || e.key === 'ContextMenu';

/** Answers the menu for `target`: the element right-clicked, or (`keyboard`) the focused one, which in a list is the
 *  list itself: the menu is then its active row's. */
type Entries = (target: Element, keyboard: boolean) => MenuEntry[] | null;

function contextmenuAction(node: HTMLElement, entries: Entries) {
  let current = entries;

  function pointer(e: MouseEvent) {
    if (!(e.target instanceof Element)) return;
    const list = current(e.target, false);
    e.preventDefault();
    if (!list?.length) return;
    e.stopPropagation(); // (a part inside another: the inner one's menu)
    contextMenu.show(list, e.clientX, e.clientY, false);
  }

  function key(e: KeyboardEvent) {
    if (!isMenuKey(e) || !(e.target instanceof Element)) return;
    const list = current(e.target, true);
    e.preventDefault();
    if (!list?.length) return;
    e.stopPropagation();
    // (a list that keeps the focus itself names its focused row: the menu opens under that row, as VS Code's lists')
    const active = e.target.getAttribute('aria-activedescendant');
    const r = ((active && document.getElementById(active)) || e.target).getBoundingClientRect();
    contextMenu.show(list, r.left, r.bottom, true);
  }

  node.addEventListener('contextmenu', pointer);
  node.addEventListener('keydown', key);
  return {
    update(next: Entries) {
      current = next;
    },
    destroy() {
      node.removeEventListener('contextmenu', pointer);
      node.removeEventListener('keydown', key);
    },
  };
}

/** The attachment: `{@attach contextmenu((target) => entries)}` (lib/attach.ts). */
export const contextmenu = attachment(contextmenuAction);
