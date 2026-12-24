/**
 * Keyboard movement through a row or column of items, as VS Code's lists, action bars and menus do it (listWidget.ts
 * focusNext / focusPrevious, actionbar.ts, menu.ts). {@link navigate} is pure: which item a key moves to. {@link rove}
 * moves the focus among a container's items with it.
 */
import { attachment } from './attach';

/** Which arrow keys move: Up / Down, Left / Right, or both pairs. */
export type Orientation = 'vertical' | 'horizontal' | 'both';

/** How a row or column of items moves. */
export interface NavigateOptions {
  orientation: Orientation;
  /** Past the last item comes the first and the other way round (menus, action bars); default true. */
  wrap?: boolean;
  /** Home / End go to the first / last item; default true. (Off where they belong to a text field.) */
  homeEnd?: boolean;
  /**
   * From no item: `ends` (menus: forward keys start at the first item, backward keys at the last) or `first` (lists:
   * both start at the first). Default `ends`.
   */
  start?: 'ends' | 'first';
}

/** Where `key` moves from item `at` (-1: none yet) among `count` items, or null when the key doesn't move. */
export function navigate(key: string, at: number, count: number, options: NavigateOptions): number | null {
  const { orientation, wrap = true, homeEnd = true, start = 'ends' } = options;
  if (count === 0) return null;
  if (homeEnd && key === 'Home') return 0;
  if (homeEnd && key === 'End') return count - 1;
  const vertical = orientation !== 'horizontal';
  const horizontal = orientation !== 'vertical';
  const forward = (vertical && key === 'ArrowDown') || (horizontal && key === 'ArrowRight');
  const backward = (vertical && key === 'ArrowUp') || (horizontal && key === 'ArrowLeft');
  if (!forward && !backward) return null;
  if (at < 0) return forward || start === 'first' ? 0 : count - 1;
  const to = at + (forward ? 1 : -1);
  return wrap ? (to + count) % count : Math.max(0, Math.min(count - 1, to));
}

/**
 * Moves the focus among the items in `container` that match `selector` when `e` is a key that moves (see
 * {@link navigate}); the key's default action is prevented then. Answers whether it moved.
 */
export function rove(
  e: KeyboardEvent,
  container: ParentNode | null | undefined,
  selector: string,
  options: NavigateOptions,
): boolean {
  return roveItems(e, [...(container?.querySelectorAll<HTMLElement>(selector) ?? [])], options);
}

/** Arrow keys in a group of radio buttons or checkboxes, which is one Tab stop when only one can be on (radio.ts):
 *  they move the focus, and with `picks` pick what they come to, as Windows' radio buttons. */
export function choiceKeys(e: KeyboardEvent, group: ParentNode, picks: boolean) {
  const moved = rove(e, group, ':is([role="radio"], [role="checkbox"])', { orientation: 'both', homeEnd: false });
  if (moved && picks && document.activeElement instanceof HTMLElement) document.activeElement.click();
}

/** {@link rove} among the given items. */
export function roveItems(e: KeyboardEvent, items: HTMLElement[], options: NavigateOptions): boolean {
  const at = items.findIndex((item) => item === document.activeElement);
  const to = navigate(e.key, at, items.length, options);
  if (to === null) return false;
  e.preventDefault();
  items[to].focus();
  return true;
}

/** A {@link toolbar}'s options. */
export interface ToolbarOptions {
  /** Its name for screen readers ("Search actions" in VS Code: the view's title and "actions"). */
  label?: string;
  /** Which arrow keys move; default horizontal. */
  orientation?: 'horizontal' | 'vertical';
  /** Whether Tab stops in it; default true. Off for pane headers' actions, which VS Code leaves to the pointer. */
  tabStop?: boolean;
  /** The button with the Tab stop until one is focused (a selector; default the first): a page's open tab. */
  start?: string;
}

/** A toolbar's buttons: not those of a toolbar, list or menu inside it. */
function toolbarButtons(node: HTMLElement): HTMLElement[] {
  return [...node.querySelectorAll<HTMLElement>('button, [role="button"], [role="checkbox"]')].filter(
    (item) => item.closest('[role="toolbar"], [role="listbox"], [role="menu"], [role="dialog"]') === node,
  );
}

/** What a toolbar moves through: its enabled, shown buttons. */
const toolbarItems = (node: HTMLElement) =>
  toolbarButtons(node).filter((item) => !(item as HTMLButtonElement).disabled && item.getClientRects().length > 0);

/**
 * VS Code's action bar as an attachment (`{@attach toolbar()}`; actionbar.ts): the toolbar is one Tab stop, the arrow keys move
 * through its buttons (wrapping; Home / End to the ends), and the stop stays on the button used last. Checked live:
 * the panel's, the side bar's and the title bar's toolbars.
 */
function toolbarAction(node: HTMLElement, options: ToolbarOptions = {}) {
  let current = options;
  let stop: HTMLElement | undefined;

  /** One button gets the Tab stop (the last one focused, else the first); the rest -1. */
  function settle() {
    const items = toolbarItems(node);
    if (!stop || !items.includes(stop))
      stop = (current.start ? items.find((item) => item.matches(current.start!)) : undefined) ?? items[0];
    // (hidden ones too: a button shown on hover must not be a Tab stop of its own once it shows)
    for (const item of toolbarButtons(node)) item.tabIndex = current.tabStop !== false && item === stop ? 0 : -1;
  }

  function focusin(e: FocusEvent) {
    const items = toolbarItems(node);
    if (e.target instanceof HTMLElement && items.includes(e.target)) {
      stop = e.target;
      settle();
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    roveItems(e, toolbarItems(node), { orientation: current.orientation ?? 'horizontal' });
  }

  function apply() {
    node.setAttribute('role', 'toolbar');
    if (current.label) node.setAttribute('aria-label', current.label);
    else node.removeAttribute('aria-label');
    if (current.orientation === 'vertical') node.setAttribute('aria-orientation', 'vertical');
    settle();
  }

  apply();
  // (buttons come and go, and get enabled or hidden: the stop follows)
  const observer = new MutationObserver(settle);
  observer.observe(node, { childList: true, subtree: true, attributes: true, attributeFilter: ['disabled', 'class'] });
  node.addEventListener('focusin', focusin);
  node.addEventListener('keydown', keydown);
  return {
    update(options: ToolbarOptions = {}) {
      current = options;
      apply();
    },
    destroy() {
      observer.disconnect();
      node.removeEventListener('focusin', focusin);
      node.removeEventListener('keydown', keydown);
    },
  };
}

export const toolbar = attachment(toolbarAction);
