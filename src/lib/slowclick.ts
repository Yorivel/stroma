/**
 * Renaming with a second click, as Windows' File Explorer does (VS Code's has no such thing): a click on the name of
 * the item already selected, in a list that already had the focus, renames it once Windows' double-click time is over.
 * A second click within it, any other press or key, or the window losing the focus drops it.
 */
import { invoke } from '@tauri-apps/api/core';

/** Windows' own default, until the user's is read. */
let doubleClickMs = 500;
let asked = false;

/** Calls `rename` unless something else happens before the double-click time is over. */
export function slowClick(rename: () => void): void {
  const stop = new AbortController();
  const timer = setTimeout(() => {
    stop.abort();
    rename();
  }, doubleClickMs);
  const drop = () => {
    clearTimeout(timer);
    stop.abort();
  };
  for (const event of ['pointerdown', 'keydown', 'blur', 'wheel'])
    window.addEventListener(event, (e) => (e.type !== 'blur' || e.target === window) && drop(), {
      capture: true,
      signal: stop.signal,
    });
}

/** Reads the user's double-click time, once (a list that renames so asks as it shows). */
export function readDoubleClickTime(): void {
  if (asked) return;
  asked = true;
  invoke<number>('double_click_time').then(
    (ms) => (doubleClickMs = ms),
    () => {},
  );
}
