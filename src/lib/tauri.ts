/**
 * Small bridges to Tauri's API for components.
 */
import type { UnlistenFn } from '@tauri-apps/api/event';
import { log } from './log';

/**
 * A Tauri listener's cleanup, for `$effect`: `$effect(() => unlisten(win.onResized(...)))`. Tauri hands the remover
 * back as a promise; the returned function removes the listener once it is there, also when the effect ends first.
 */
export function unlisten(listening: Promise<UnlistenFn>): () => void {
  let stopped = false;
  let remove: UnlistenFn | undefined;
  listening
    .then((f) => {
      if (stopped) f();
      else remove = f;
    })
    .catch((e) => log.warn(`a window listener couldn't be added: ${e}`));
  return () => {
    stopped = true;
    remove?.();
  };
}
