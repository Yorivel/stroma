/**
 * Small bridges to Tauri's API for components.
 */
import { invoke } from '@tauri-apps/api/core';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { log } from './log';

/**
 * Asks before something that can't simply be undone, in Windows' own dialog, as VS Code's native dialogs: `message`
 * as the question, `detail` under it, `primary` (its `&` marks the mnemonic: '&Delete') and Cancel. Whether `primary`
 * was chosen. The only blocking dialog (CONTRIBUTING.md, "Errors and feedback").
 */
export async function confirm(
  message: string,
  detail: string,
  primary: string,
  kind: 'info' | 'warning' = 'info',
): Promise<boolean> {
  return (await choose(message, detail, [primary], kind)) === 0;
}

/** {@link confirm} with several `buttons` before Cancel (the first is the default): which was chosen, or null. */
export async function choose(
  message: string,
  detail: string,
  buttons: string[],
  kind: 'info' | 'warning' = 'info',
): Promise<number | null> {
  try {
    return await invoke<number | null>('ask', { kind, message, detail, buttons });
  } catch (e) {
    log.error(`dialog: ${e}`);
    return null;
  }
}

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

/**
 * The page has drawn its content: the window, built hidden, shows now (handoff.rs), and a window taken over from
 * (setup, updates) closes. After the next frame, so what shows is drawn: never the page half-built.
 */
export function windowReady(): void {
  requestAnimationFrame(() =>
    requestAnimationFrame(() => invoke('window_ready').catch((e) => log.warn(`window ready: ${e}`))),
  );
}
