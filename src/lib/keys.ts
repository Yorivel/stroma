/**
 * Keyboard movement through a row or column of items, as VS Code's lists, action bars and menus do it (listWidget.ts
 * focusNext / focusPrevious, actionbar.ts, menu.ts). {@link navigate} is pure: which item a key moves to. {@link rove}
 * moves the focus among a container's items with it.
 */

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
  const items = [...(container?.querySelectorAll<HTMLElement>(selector) ?? [])];
  const at = items.findIndex((item) => item === document.activeElement);
  const to = navigate(e.key, at, items.length, options);
  if (to === null) return false;
  e.preventDefault();
  items[to].focus();
  return true;
}
