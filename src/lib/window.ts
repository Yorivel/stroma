/** Window commands the core carries out (src-tauri/src/desktop.rs). */
import { invoke } from '@tauri-apps/api/core';
import { log } from '$lib/log';

/** Windows' window menu at the pointer (a right-click on the title bar). */
export function showWindowMenu(): void {
  invoke('show_system_menu').catch((e) => log.warn(`window menu: ${e}`));
}
