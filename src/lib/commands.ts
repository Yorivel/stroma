/**
 * Stroma's commands, as VS Code has them: each action is defined once (its label, shortcut, whether it can run and
 * how) and the menus, the command palette and the keyboard all take it from there (workbench/.../actions, the
 * keybinding service). The table itself lives with the app's state (routes/+page.svelte); this module has the shape
 * and the helpers.
 */
import { fromTextField } from './dom';
import type { MenuEntry, PickItem } from './types';

/** One command. */
export interface Command {
  /** Stable id (also the palette item's id). */
  id: string;
  /** Its name in the command palette. */
  label: string;
  /** Its name in menus, when it differs (VS Code's menus say "Primary Side Bar" for the palette's toggle). */
  menuLabel?: string;
  /** The shortcuts that run it, as VS Code writes them ("Ctrl+B", "F12"); the first is the one shown. */
  keys?: string[];
  /** A shortcut that is shown but handled by Windows itself (Alt+F4 closes the window without Stroma's help). */
  systemKey?: string;
  /** Its shortcuts work while typing in a text field too (VS Code's global ones, like Ctrl+B). */
  inTextFields?: boolean;
  /** Its shortcuts still work while a modal is open (Settings). VS Code holds back the rest there
   *  (modalEditorPart.ts' defaultModalEditorAllowableCommands: settings, quit, zoom and the like). */
  inModal?: boolean;
  /** Whether it can run now; default always. A command that can't is greyed in menus and left out of the palette. */
  enabled?: () => boolean;
  /** A codicon, where it is offered with one (the Welcome page's Start list, the empty editor's shortcuts). */
  icon?: string;
  /** For toggles: whether it is on (a tick in menus). */
  checked?: () => boolean;
  run: () => void;
}

/** Whether a key press is the shortcut `key` ("Ctrl+Shift+I", "F12"): the same key with exactly those modifiers. */
export function matchesKey(e: KeyboardEvent, key: string): boolean {
  const parts = key.split('+');
  const name = parts.pop()?.toLowerCase();
  const mods = new Set(parts.map((p) => p.toLowerCase()));
  return (
    e.key.toLowerCase() === name &&
    e.ctrlKey === mods.has('ctrl') &&
    e.shiftKey === mods.has('shift') &&
    e.altKey === mods.has('alt') &&
    e.metaKey === mods.has('meta')
  );
}

const isEnabled = (c: Command) => c.enabled?.() ?? true;

/** Runs the command whose shortcut `e` is (if it can run now); answers whether one ran. The key is used up then.
 *  While a modal is open (`inModal`), only the commands marked for it. */
export function runShortcut(e: KeyboardEvent, commands: Command[], inModal = false): boolean {
  if (e.defaultPrevented) return false;
  const typing = fromTextField(e);
  const command = commands.find(
    (c) =>
      (c.inTextFields || !typing) && (c.inModal || !inModal) && c.keys?.some((k) => matchesKey(e, k)) && isEnabled(c),
  );
  if (!command) return false;
  e.preventDefault();
  command.run();
  return true;
}

/** A command as a menu entry. */
export function menuEntry(c: Command): MenuEntry {
  return {
    label: c.menuLabel ?? c.label,
    keybinding: c.keys?.[0] ?? c.systemKey,
    disabled: !isEnabled(c),
    checked: c.checked?.(),
    run: c.run,
  };
}

/** The commands that can run now, as command palette items (with their shortcut as keycaps). */
export function paletteItems(commands: Command[]): PickItem[] {
  return commands.filter(isEnabled).map((c) => ({ id: c.id, label: c.label, keybinding: c.keys?.[0] }));
}
