/**
 * Stroma's commands, as VS Code has them: each action is defined once (its label, default shortcuts, whether it can
 * run and how) and the menus, the command palette and the keyboard all take it from there (workbench/.../actions, the
 * keybinding service). The table itself lives with the app's state (lib/components/Workbench.svelte); this module has the shape,
 * the helpers, and the dispatcher that runs the shortcuts in force (lib/keybindings.ts: the table's keys with
 * Keybindings.toml over them), two-press chords included (abstractKeybindingService.ts).
 */
import { fromTextField } from './dom';
import { keyLabel, pressOf, type Binding } from './keybindings';
import type { MenuEntry, PickItem } from './types';

/**
 * An action on a thing (a game, a profile, a mod) that several menus offer: its name, when it can run and how, once. As
 * VS Code's actions, whose handler is given what it acts on (actions.ts registerAction2). A menu takes it with
 * {@link entryOf}; the table's command for the open thing with {@link onTarget}.
 */
export interface TargetCommand<T> {
  label: string | ((target: T) => string);
  enabled?: (target: T) => boolean;
  run: (target: T) => void;
}

/** A target's command as a menu entry (`keybinding`: the key that does it where the menu is). */
export const entryOf = <T>(c: TargetCommand<T>, target: T, keybinding?: string): MenuEntry & object => ({
  label: typeof c.label === 'string' ? c.label : c.label(target),
  keybinding,
  disabled: !(c.enabled?.(target) ?? true),
  run: () => c.run(target),
});

/** Groups of menu entries with a line between them; those with nothing in them are left out. */
export const grouped = (...groups: MenuEntry[][]): MenuEntry[] =>
  groups.filter((group) => group.length).flatMap((group, i) => (i ? ['separator', ...group] : group));

/** What a command of the table that acts on the open thing (`target`; null: none is open) runs on, and when it can. */
export const onTarget = <T>(c: TargetCommand<T>, target: () => T | null | undefined) => ({
  enabled: () => {
    const on = target();
    return on != null && (c.enabled?.(on) ?? true);
  },
  run: () => {
    const on = target();
    if (on != null) c.run(on);
  },
});

/** One command. */
export interface Command {
  /** Stable id (also the palette item's id, and Keybindings.toml's name for it). */
  id: string;
  /** Its name in the command palette. */
  label: string;
  /** Its name in menus, when it differs (VS Code's menus say "Primary Side Bar" for the palette's toggle). */
  menuLabel?: string;
  /** Words the palette finds it by besides its name: what it was called before, or is called elsewhere. */
  also?: string;
  /** Its default shortcuts, as VS Code writes them ("Ctrl+B", "F12", "Ctrl+K Ctrl+S"); the first is the one shown.
   *  Keybindings.toml can change them. */
  keys?: string[];
  /** A shortcut that is shown but handled by Windows itself (Alt+F4 closes the window without Stroma's help). */
  systemKey?: string;
  /** Its shortcuts still work while a modal is open (Settings). VS Code holds back the rest there
   *  (modalEditorPart.ts' defaultModalEditorAllowableCommands: settings, quit, zoom and the like). */
  inModal?: boolean;
  /** Left out of the palette (VS Code's commands without a title there: Open Editor at Index 1). */
  hidden?: boolean;
  /** Whether it can run now; default always. A command that can't is greyed in menus and left out of the palette. */
  enabled?: () => boolean;
  /** A codicon, where it is offered with one (Home's shortcuts). */
  icon?: string;
  /** For toggles: whether it is on (a tick in menus). */
  checked?: () => boolean;
  run: () => void;
}

const isEnabled = (c: Command) => c.enabled?.() ?? true;

/**
 * The shortcut shown for a command (keybindingResolver.ts lookupPrimaryKeybinding: the last one in force): its
 * newest User shortcut, else its first System one. Undefined when it has none.
 */
export function shownKey(bindings: Binding[], id: string): string | undefined {
  const own = bindings.filter((b) => b.command === id);
  const key = own.findLast((b) => b.source === 'User')?.key ?? own[0]?.key;
  return key === undefined ? undefined : keyLabel(key);
}

/** A command as a menu entry, with the shortcut in force (`label`: a menu's own name for it, as the Manage menu's
 *  "Settings"). */
export function menuEntry(c: Command, bindings: Binding[], label = c.menuLabel ?? c.label): MenuEntry {
  return {
    label,
    keybinding: shownKey(bindings, c.id) ?? c.systemKey,
    disabled: !isEnabled(c),
    checked: c.checked?.(),
    run: c.run,
  };
}

/** The commands that can run now, as command palette items (commandsQuickAccess.ts): those used last first
 *  (`recent`, newest first), then the others by name, each with its shortcut as keycaps and the gear to change it. */
export function paletteItems(commands: Command[], bindings: Binding[], recent: string[] = []): PickItem[] {
  const item = (c: Command): PickItem => ({
    id: c.id,
    label: c.label,
    also: c.also,
    keybinding: shownKey(bindings, c.id),
    button: { icon: 'gear', tooltip: 'Configure Keybinding' },
  });
  const can = commands.filter((c) => !c.hidden && isEnabled(c));
  const used = recent.flatMap((id) => can.find((c) => c.id === id) ?? []);
  const others = can.filter((c) => !used.includes(c)).sort((a, b) => a.label.localeCompare(b.label));
  const [first, second] = [used.map(item), others.map(item)];
  if (first.length) {
    first[0].separator = 'recently used';
    if (second.length) second[0].separator = 'other commands';
  }
  return [...first, ...second];
}

/** Whether a press types or edits text: a text field keeps it (VS Code's keys go to the command everywhere unless its
 *  `when` says otherwise, which these do). */
function editsText(press: string): boolean {
  const parts = press.split('+');
  const key = parts.pop() ?? '';
  if (parts.includes('alt') || parts.includes('meta')) return false;
  if (!parts.includes('ctrl')) return !/^f\d+$/.test(key);
  if (/^(left|right|home|end|backspace|delete|insert)$/.test(key)) return true;
  // (with Shift only Redo and Paste as Plain Text edit: Ctrl+Shift+X is a view's)
  return (parts.includes('shift') ? /^[vz]$/ : /^[acvxyz]$/).test(key);
}

/** How long a chord waits for its second press (abstractKeybindingService.ts: 5 s since the last key). */
const CHORD_WAIT_MS = 5000;
/** How long "is not a command" stays in the status bar (10 s, as VS Code's). */
const MISS_SHOWN_MS = 10_000;

/**
 * Runs the shortcuts in force from key presses (abstractKeybindingService.ts _dispatch). A press runs the last
 * command in force on it that can run here (typing in a text field, a modal open: the command says whether it
 * works there); a press that starts a chord waits for the second, saying so in the status bar, and a second press
 * that makes no shortcut says that instead. A key used is used up (`preventDefault`), and a key something else
 * already used is left alone.
 */
export class ShortcutDispatcher {
  private first: string | null = null;
  private timer = 0;

  /** `status`: shows a status bar message ('' clears it), for `ms` when given. */
  constructor(private status: (message: string, ms?: number) => void) {}

  /** Whether a chord waits for its second press: that is the chord's, whatever has the focus (keybindingService: a list's
   *  type to jump doesn't get it). */
  get waiting(): boolean {
    return this.first !== null;
  }

  /** Handles a key press; answers whether it was a shortcut (or a chord's first or second press). */
  dispatch(e: KeyboardEvent, commands: Command[], bindings: Binding[], inModal = false): boolean {
    if (e.defaultPrevented) return false;
    const press = pressOf(e);
    if (!press) return false; // (a modifier alone: a chord keeps waiting)
    const typing = !this.first && fromTextField(e) && editsText(press);
    const byId = new Map(commands.map((c) => [c.id, c]));
    const runnable = (b: Binding) => {
      const c = byId.get(b.command);
      return c && !typing && (c.inModal || !inModal) && isEnabled(c) ? c : undefined;
    };
    if (this.first) {
      const key = `${this.first} ${press}`;
      const first = this.first;
      this.leave();
      e.preventDefault();
      const found = bindings.findLast((b) => b.key === key && runnable(b));
      if (found) runnable(found)?.run();
      else this.status(`The key combination (${keyLabel(first)}, ${keyLabel(press)}) is not a command.`, MISS_SHOWN_MS);
      return true;
    }
    if (bindings.some((b) => b.key.startsWith(`${press} `) && runnable(b))) {
      e.preventDefault();
      this.first = press;
      this.status(`(${keyLabel(press)}) was pressed. Waiting for second key of chord...`);
      this.timer = window.setTimeout(() => this.leave(), CHORD_WAIT_MS);
      return true;
    }
    const found = bindings.findLast((b) => b.key === press && runnable(b));
    if (!found) return false;
    e.preventDefault();
    runnable(found)?.run();
    return true;
  }

  /** Ends a chord waiting for its second press. */
  private leave() {
    clearTimeout(this.timer);
    if (this.first) this.status('');
    this.first = null;
  }
}
