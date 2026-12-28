/*
 * Closing Stroma while something runs: asked first, as VS Code asks before it ends a running terminal
 * (terminalService.ts onBeforeShutdown).
 */
import { confirm } from '#lib/tauri.ts';
import type { Operation } from './operations.svelte';

/** What of `all` closing would stop: one that is paused has stopped already, a step is part of work that is asked
 *  about. */
export const stillRunning = (all: Operation[]) => all.filter((o) => !o.paused && !o.step);

/** Whether Stroma may close with `all` running. */
export async function leaveRunning(all: Operation[]): Promise<boolean> {
  const running = stillRunning(all);
  if (!running.length) return true;
  const one = running.length === 1;
  return confirm(
    one
      ? 'Do you want to close Stroma while it is still working?'
      : `Do you want to close Stroma while ${running.length} things are still running?`,
    `${running.map((o) => o.title).join('\n')}\n\n${one ? 'It stops' : 'They stop'} where ${one ? 'it is' : 'they are'}.`,
    '&Close',
    'warning',
  );
}
