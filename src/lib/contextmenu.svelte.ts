/**
 * Context menus, as VS Code opens them (contextMenuHandler.ts, contextview.ts): `{@attach contextmenu((target) => entries)}`
 * on a part opens its menu at the pointer on a right-click, or under the focused element (a list's focused row) on
 * Shift+F10 or the Menu key (with its first item highlighted); entries `null` or empty: no menu. One menu at a time, drawn by the page
 * (`Workbench.svelte` renders {@link contextMenu}'s `open`), and the focus goes back where it was when it closes.
 */
import { attachment } from './attach';
import { copyText } from './dom';
import { log } from './log';
import type { MenuEntry } from './types';

/** An open context menu: where, and whether the keyboard opened it. */
export interface OpenContextMenu {
  entries: MenuEntry[];
  x: number;
  y: number;
  keyboard: boolean;
  /** The button it belongs to. */
  from?: string;
}

class ContextMenuState {
  open = $state<OpenContextMenu | null>(null);

  show(entries: MenuEntry[], x: number, y: number, keyboard: boolean, from?: string) {
    this.open = { entries, x, y, keyboard, from };
  }

  /** The menu of a button (`from`: its name), under it; pressed while its menu is open, it closes it. */
  toggle(from: string, button: HTMLElement, keyboard: boolean, entries: () => MenuEntry[]) {
    if (this.open?.from === from) return this.close();
    const r = button.getBoundingClientRect();
    this.show(entries(), r.left, r.bottom, keyboard, from);
  }

  close() {
    this.open = null;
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

/** Whether `target` is a view's empty space: no row, header or control. */
export const isBlank = (target: Element): boolean =>
  !target.closest('[role="treeitem"], [role="option"], .pane-header, .title, button, a, input, textarea, .log-place');

type TextBox = HTMLInputElement | HTMLTextAreaElement;
/** The text box `target` is, but for the code editor's own (Monaco has its menu). */
function textBoxOf(target: EventTarget | null): TextBox | null {
  if (!(target instanceof Element) || target.closest('.monaco-editor')) return null;
  return target.closest<TextBox>(
    'textarea, input:not([type="checkbox"], [type="radio"], [type="range"], [type="button"])',
  );
}

/** A text box's menu (textInputActions.ts): Undo, Redo, Cut, Copy, Paste, Select All. */
function textEntries(box: TextBox): MenuEntry[] {
  const [from, to] = [box.selectionStart ?? 0, box.selectionEnd ?? 0];
  const fixed = box.readOnly || box.disabled;
  // (a hidden key can't be taken out)
  const none = from === to || box.type === 'password';
  // (execCommand: the one way that keeps the box's own undo history)
  const act = (command: string, text?: string) => () => {
    box.focus();
    document.execCommand(command, false, text);
  };
  const paste = async () => {
    try {
      act('insertText', await navigator.clipboard.readText())();
    } catch (e) {
      log.warn(`pasting failed: ${e}`);
    }
  };
  const copy = () => void copyText(box.value.slice(from, to));
  return [
    { label: 'Undo', keybinding: 'Ctrl+Z', disabled: fixed, run: act('undo') },
    { label: 'Redo', keybinding: 'Ctrl+Y', disabled: fixed, run: act('redo') },
    'separator',
    { label: 'Cut', keybinding: 'Ctrl+X', disabled: none || fixed, run: () => (copy(), act('delete')()) },
    { label: 'Copy', keybinding: 'Ctrl+C', disabled: none, run: copy },
    { label: 'Paste', keybinding: 'Ctrl+V', disabled: fixed, run: () => void paste() },
    'separator',
    { label: 'Select All', keybinding: 'Ctrl+A', disabled: !box.value, run: () => (box.focus(), box.select()) },
  ];
}

/** Every text box's menu, for the whole window (its events before their targets': the part around a box has a menu of
 *  its own). The cleanup. */
export function textBoxMenus(): () => void {
  const show = (e: Event, at: (box: TextBox) => [number, number], keyboard: boolean) => {
    const box = textBoxOf(e.target);
    if (!box) return;
    e.preventDefault();
    e.stopPropagation();
    contextMenu.show(textEntries(box), ...at(box), keyboard);
  };
  const pointer = (e: MouseEvent) => show(e, () => [e.clientX, e.clientY], false);
  const key = (e: KeyboardEvent) => {
    if (!isMenuKey(e)) return;
    show(e, (box) => [box.getBoundingClientRect().left, box.getBoundingClientRect().bottom], true);
  };
  window.addEventListener('contextmenu', pointer, true);
  window.addEventListener('keydown', key, true);
  return () => {
    window.removeEventListener('contextmenu', pointer, true);
    window.removeEventListener('keydown', key, true);
  };
}
