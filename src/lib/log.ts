/**
 * Logging for the interface. Messages go to the same log as the core (the console in dev, `stroma.log` in the app's
 * log folder), tagged `[ui]` so the two sides are easy to tell apart.
 *
 * Use these instead of `console.*`. The rules are in CONTRIBUTING.md: log what happened and with what; never log
 * the user's name, account details or sign-in tokens.
 */
import * as plugin from '@tauri-apps/plugin-log';

const tag = (message: string) => `[ui] ${message}`;

/** The interface's log: `log.info('profile switched')`. Each level goes to the shared log, tagged `[ui]`. */
export const log = {
  debug: (message: string) => void plugin.debug(tag(message)),
  info: (message: string) => void plugin.info(tag(message)),
  warn: (message: string) => void plugin.warn(tag(message)),
  error: (message: string) => void plugin.error(tag(message)),
};

/**
 * Sends errors nothing caught to the log, so a broken interface leaves a trace in the file a user can send us.
 * Called once at start-up.
 */
export function logUncaughtErrors(): void {
  window.addEventListener('error', (e) => log.error(`uncaught: ${e.message} (${e.filename}:${e.lineno})`));
  window.addEventListener('unhandledrejection', (e) => log.error(`unhandled rejection: ${String(e.reason)}`));
}
