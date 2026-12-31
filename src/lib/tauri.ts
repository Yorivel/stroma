/**
 * Small bridges to Tauri's API for components.
 */
import { invoke } from '@tauri-apps/api/core';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow, UserAttentionType } from '@tauri-apps/api/window';
import { log } from './log';
import { questions } from './questions.svelte';

/**
 * Asks before something that can't simply be undone, in a card over the window (questions.svelte.ts): `message` as the
 * question, `detail` under it, `primary` (its `&` marks the letter Alt picks it with: '&Delete') and Cancel. Whether
 * `primary` was chosen. The only thing that keeps the user from going on (docs/RULES.md, "Errors and feedback").
 * `enter`: what Enter picks, 0 for `primary`; null for Cancel, where a yes can't be taken back at all.
 */
export async function confirm(
  message: string,
  detail: string,
  primary: string,
  kind: 'info' | 'warning' = 'info',
  enter: 0 | null = 0,
): Promise<boolean> {
  return (await choose(message, detail, [primary], kind, enter)) === 0;
}

/** {@link confirm} with several `buttons` before Cancel (the first is the default): which was chosen, or null. */
export async function choose(
  message: string,
  detail: string,
  buttons: string[],
  kind: 'info' | 'warning' = 'info',
  enter: number | null = 0,
): Promise<number | null> {
  return (await questions.ask({ kind, message, detail, buttons, default: enter, cancel: true, checkbox: null })).chosen;
}

/** Lights up the window's taskbar button while another program has the focus, as Windows does it for a dialog: never in
 *  front by itself, a game may be played there. */
export function seekAttention(): void {
  if (document.hasFocus()) return;
  getCurrentWindow()
    .requestUserAttention(UserAttentionType.Informational)
    .catch((e) => log.warn(`the taskbar button couldn't be lit: ${e}`));
}

/** Brings the window to the front, out of the taskbar if it is minimized: it was asked to close, and has a question. */
export async function comeForward(): Promise<void> {
  const own = getCurrentWindow();
  try {
    await own.unminimize();
    await own.setFocus();
  } catch (e) {
    log.warn(`the window couldn't come forward: ${e}`);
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
 * (setup, updates) closes. After the next frame, so what shows is drawn: never the page half-built. `again`: the page
 * had stopped working and was loaded again (web_view.rs); whether work that was running was stopped for that.
 */
export function windowReady(again: (stopped: boolean) => void): void {
  const ready = () =>
    invoke<boolean | null>('window_ready').then(
      (stopped) => stopped !== null && again(stopped),
      (e) => log.warn(`window ready: ${e}`),
    );
  requestAnimationFrame(() => requestAnimationFrame(() => void ready()));
}
