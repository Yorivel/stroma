/**
 * A button that opens a menu, as VS Code's dropdowns do (base/browser/ui/dropdown/dropdown.ts BaseDropdown: the "..."
 * buttons, Manage and Accounts, Settings' gear and filter, Output's gear, the notification centre's): the menu opens on
 * the press, not the click (a click comes only when the button is let go, a press's length later), and a press on the
 * button while its menu is open closes it. The press doesn't move the focus (EventHelper.stop); Enter and Space still
 * open it, with its first item highlighted. `{@attach menuButton((button, keyboard) => toggle)}`.
 *
 * The press is taken on the window before anything else sees it: a menu closes itself on a press outside it
 * (Menu.svelte, on the document), so the button finds its menu still open and closes it rather than opening it again.
 */
import type { Action } from 'svelte/action';
import { attachment } from './attach';

type Toggle = (button: HTMLElement, keyboard: boolean) => void;

const menuButtonAction: Action<HTMLElement, Toggle> = (node, initial) => {
  let toggle = initial;
  const press = (e: PointerEvent) => {
    if (e.button !== 0 || !(e.target instanceof Node) || !node.contains(e.target)) return;
    if (node.hasAttribute('disabled')) return;
    toggle(node, false);
  };
  const mousedown = (e: MouseEvent) => e.button === 0 && e.preventDefault();
  const click = (e: MouseEvent) => {
    if (e.detail === 0) toggle(node, true); // (Enter / Space; the pointer's press has opened it already)
  };
  window.addEventListener('pointerdown', press, { capture: true });
  node.addEventListener('mousedown', mousedown);
  node.addEventListener('click', click);
  return {
    update(next: Toggle) {
      toggle = next;
    },
    destroy() {
      window.removeEventListener('pointerdown', press, { capture: true });
      node.removeEventListener('mousedown', mousedown);
      node.removeEventListener('click', click);
    },
  };
};

export const menuButton = attachment(menuButtonAction);
