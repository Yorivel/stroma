/**
 * Keyboard shortcuts as VS Code keeps them (platform/keybinding: keybindingResolver.ts, keybindingLabels.ts; the
 * keybindings editor's model, keybindingsEditorModel.ts, and its edits, keybindingEditing.ts). Keys are written in
 * one form here and in Keybindings.toml - VS Code's keybindings.json form: lower case, modifiers in the order ctrl,
 * shift, alt, meta, joined by "+", a chord's two presses by a space ("ctrl+shift+p", "ctrl+k ctrl+s") - and shown as
 * VS Code's labels ("Ctrl+Shift+P"). Presses are read from the key's place (`KeyboardEvent.code`), so a shortcut is
 * the same key whatever the keyboard layout. Pure: no UI.
 */
import type { Match } from './filters';

/** One entry of Keybindings.toml (the core's `Keybinding`): `command` with a "-" in front removes the key. */
export interface UserKeybinding {
  key: string;
  command: string;
}

/** A shortcut in force: a command's key, from the command table (System) or Keybindings.toml (User). */
export interface Binding {
  key: string;
  command: string;
  source: 'System' | 'User';
}

const MODIFIERS = ['ctrl', 'shift', 'alt', 'meta'] as const;

/** The keys by their VS Code names (keyCodes.ts' user settings names), with their labels where they differ from the
 *  name with a capital. */
const NAMED: Record<string, string> = {
  escape: 'Escape',
  enter: 'Enter',
  tab: 'Tab',
  space: 'Space',
  backspace: 'Backspace',
  delete: 'Delete',
  insert: 'Insert',
  home: 'Home',
  end: 'End',
  pageup: 'PageUp',
  pagedown: 'PageDown',
  up: 'UpArrow',
  down: 'DownArrow',
  left: 'LeftArrow',
  right: 'RightArrow',
  contextmenu: 'ContextMenu',
  numpad_add: 'NumPad_Add',
  numpad_subtract: 'NumPad_Subtract',
};
const PUNCTUATION = ";=,-./`[\\]'";

/** A press's key from its place on the keyboard (`KeyboardEvent.code`): VS Code's name, or null (a modifier alone,
 *  or a key Stroma doesn't bind). */
function codeName(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3).toLowerCase();
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1[0-9])$/.test(code)) return code.toLowerCase();
  if (/^Numpad[0-9]$/.test(code)) return `numpad${code.slice(6)}`;
  const byCode: Record<string, string> = {
    Semicolon: ';',
    Equal: '=',
    Comma: ',',
    Minus: '-',
    Period: '.',
    Slash: '/',
    Backquote: '`',
    BracketLeft: '[',
    Backslash: '\\',
    BracketRight: ']',
    Quote: "'",
    ArrowUp: 'up',
    ArrowDown: 'down',
    ArrowLeft: 'left',
    ArrowRight: 'right',
    ContextMenu: 'contextmenu',
    NumpadAdd: 'numpad_add',
    NumpadSubtract: 'numpad_subtract',
  };
  if (code in byCode) return byCode[code];
  const lower = code.toLowerCase();
  return lower in NAMED ? lower : null;
}

/** Whether `name` is a key name Stroma knows. */
function isKeyName(name: string): boolean {
  return (
    /^[a-z0-9]$/.test(name) ||
    /^f([1-9]|1[0-9])$/.test(name) ||
    /^numpad[0-9]$/.test(name) ||
    (name.length === 1 && PUNCTUATION.includes(name)) ||
    name in NAMED
  );
}

/** A press as one part of a key ("ctrl+shift+p"), or null for a modifier on its own. */
export function pressOf(e: KeyboardEvent): string | null {
  const name = codeName(e.code);
  if (!name) return null;
  const mods = [e.ctrlKey && 'ctrl', e.shiftKey && 'shift', e.altKey && 'alt', e.metaKey && 'meta'].filter(Boolean);
  return [...mods, name].join('+');
}

/** Any written key ("Ctrl+Shift+P", "shift+ctrl+p", "ctrl+k  ctrl+s") in the one form, or null when it isn't a key
 *  (an unknown name, no key, more than two presses). */
export function normalKey(text: string): string | null {
  const presses = text.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!presses.length || presses.length > 2) return null;
  const out: string[] = [];
  for (const press of presses) {
    // ("ctrl++" is Ctrl and the "+" key: not a key Stroma binds; a trailing "+" is a mistake)
    const parts = press.split('+');
    const name = parts.pop() ?? '';
    if (!isKeyName(name) || parts.some((p) => !(MODIFIERS as readonly string[]).includes(p))) return null;
    out.push([...MODIFIERS.filter((m) => parts.includes(m)), name].join('+'));
  }
  return out.join(' ');
}

/** A key's label, as VS Code shows it on Windows: "Ctrl+Shift+P", "Ctrl+K Ctrl+S". */
export function keyLabel(key: string): string {
  return keyPresses(key)
    .map((press) => press.join('+'))
    .join(' ');
}

/** A key's presses, each as its labels ([["Ctrl", "K"], ["Ctrl", "S"]]): for key caps. */
function keyPresses(key: string): string[][] {
  return key
    .split(' ')
    .filter(Boolean)
    .map((press) =>
      press.split('+').map((part) => {
        if (part === 'ctrl') return 'Ctrl';
        if (part === 'shift') return 'Shift';
        if (part === 'alt') return 'Alt';
        if (part === 'meta') return 'Windows';
        if (part in NAMED) return NAMED[part];
        if (/^numpad[0-9]$/.test(part)) return `NumPad${part.slice(6)}`;
        return part.toUpperCase();
      }),
    );
}

/**
 * The shortcuts in force (keybindingResolver.ts): the command table's (`defaults`: command id -> its keys, written
 * in any form) then Keybindings.toml's entries. A "-command" entry takes away the earlier shortcuts of that command
 * on its key (all of them when it has none). Later ones win when a key is pressed. Entries whose key isn't a key are
 * left out (`problems` names them).
 */
export function resolve(
  defaults: Map<string, string[]>,
  user: UserKeybinding[],
): { bindings: Binding[]; problems: string[] } {
  const bindings: Binding[] = [];
  const problems: string[] = [];
  for (const [command, keys] of defaults)
    for (const key of keys) {
      const normal = normalKey(key);
      if (normal) bindings.push({ key: normal, command, source: 'System' });
    }
  for (const entry of user) {
    const remove = entry.command.startsWith('-');
    const command = entry.command.replace(/^-/, '').trim();
    const key = entry.key.trim() ? normalKey(entry.key) : '';
    if (key === null) {
      problems.push(`Keybindings.toml: "${entry.key}" isn't a key Stroma knows: that shortcut is left out.`);
      continue;
    }
    if (!defaults.has(command)) {
      problems.push(`Keybindings.toml: there is no command "${command}": that shortcut is left out.`);
      continue;
    }
    if (remove) {
      for (let i = bindings.length - 1; i >= 0; i--)
        if (bindings[i].command === command && (!key || bindings[i].key === key)) bindings.splice(i, 1);
    } else if (key) bindings.push({ key, command, source: 'User' });
  }
  return { bindings, problems };
}

/** A row of the Keyboard Shortcuts page: a command and one of its shortcuts (none: a row of its own). */
export interface ShortcutRow {
  command: string;
  label: string;
  /** Its key, or '' for a command with none. */
  key: string;
  /** Where its key comes from; a command with none: System. */
  source: 'System' | 'User';
}

/**
 * The page's rows (keybindingsEditorModel.ts resolve): every shortcut in force, in precedence order, then a row for
 * each command with none. `byPrecedence` false sorts them as VS Code's page does: those with a key first, then by
 * label, a command's own shortcuts User before System.
 */
export function shortcutRows(bindings: Binding[], labels: Map<string, string>, byPrecedence = false): ShortcutRow[] {
  const rows: ShortcutRow[] = bindings.map((b) => ({ ...b, label: labels.get(b.command) ?? b.command }));
  for (const [command, label] of labels)
    if (!bindings.some((b) => b.command === command)) rows.push({ command, label, key: '', source: 'System' });
  if (byPrecedence) return rows;
  return [...rows].sort(
    (a, b) =>
      Number(!a.key) - Number(!b.key) ||
      a.label.localeCompare(b.label) ||
      (a.command === b.command ? Number(a.source === 'System') - Number(b.source === 'System') : 0) ||
      a.command.localeCompare(b.command),
  );
}

/** What a page action changes in Keybindings.toml (keybindingEditing.ts): entries to take out, entries to add. */
export interface KeybindingEdit {
  remove: UserKeybinding[];
  add: UserKeybinding[];
}

/** Change Keybinding: a User shortcut gets the new key; a System one gets a User copy on the new key, and its own
 *  key is taken away ("-command"). */
export function changeKeybinding(row: ShortcutRow, key: string): KeybindingEdit {
  if (row.source === 'User')
    return { remove: [{ key: row.key, command: row.command }], add: [{ key, command: row.command }] };
  return {
    remove: [],
    add: [{ key, command: row.command }, ...(row.key ? [{ key: row.key, command: `-${row.command}` }] : [])],
  };
}

/** Add Keybinding: one more key for the command, the others staying. */
export function addKeybinding(row: ShortcutRow, key: string): KeybindingEdit {
  return { remove: [], add: [{ key, command: row.command }] };
}

/** Remove Keybinding: a User entry goes; a System shortcut is taken away by a "-command" entry. */
export function removeKeybinding(row: ShortcutRow): KeybindingEdit {
  if (row.source === 'User') return { remove: [{ key: row.key, command: row.command }], add: [] };
  return { remove: [], add: [{ key: row.key, command: `-${row.command}` }] };
}

/** Reset Keybinding (User shortcuts only): the entry goes, and every "-command" entry of the command, so its System
 *  shortcuts are back. */
export function resetKeybinding(row: ShortcutRow, user: UserKeybinding[]): KeybindingEdit {
  return {
    remove: [{ key: row.key, command: row.command }, ...user.filter((u) => u.command.trim() === `-${row.command}`)],
    add: [],
  };
}

/** Where each of `words` starts a word of `text` (any case), or null when one doesn't (VS Code's matchesWords). */
function matchWords(words: string[], text: string): Match[] | null {
  const lower = text.toLowerCase();
  const out: Match[] = [];
  for (const word of words) {
    let at = -1;
    for (let i = lower.indexOf(word); i >= 0; i = lower.indexOf(word, i + 1))
      if (i === 0 || !/[a-z0-9]/i.test(lower[i - 1]) || /[a-z][A-Z]/.test(text.slice(i - 1, i + 1))) {
        at = i;
        break;
      }
    if (at < 0) return null;
    out.push({ start: at, end: at + word.length });
  }
  // (in order, overlaps joined: as highlight pieces want them)
  const merged: Match[] = [];
  for (const m of out.sort((a, b) => a.start - b.start)) {
    const last = merged.at(-1);
    if (last && m.start <= last.end) last.end = Math.max(last.end, m.end);
    else merged.push({ ...m });
  }
  return merged;
}

/** A row the search kept, with what to highlight in its label and command id. */
export interface FoundRow {
  row: ShortcutRow;
  label: Match[];
  command: Match[];
  /** The key matched (its caps highlighted). */
  key: boolean;
}

/**
 * The page's search (keybindingsEditorModel.ts fetch): `@command:id` shows that command's rows; `@source:user` /
 * `@source:system` keep those; the words left must all be in the label, all in the command id or all in the
 * source, or name the key (a key written as a key, "ctrl+b", or its words: "ctrl b"); in quotes, only that key.
 */
export function searchRows(rows: ShortcutRow[], query: string): FoundRow[] {
  let text = query.trim();
  const command = /@command:\s*(\S+)/i.exec(text);
  if (command)
    return rows.filter((r) => r.command === command[1]).map((row) => ({ row, label: [], command: [], key: false }));
  const source = /@source:\s*(user|system|default)\b/i.exec(text);
  if (source) {
    const want = source[1].toLowerCase() === 'user' ? 'User' : 'System';
    rows = rows.filter((r) => r.source === want);
    text = text.replace(source[0], '').trim();
  }
  if (!text) return rows.map((row) => ({ row, label: [], command: [], key: false }));
  const quoted = /^".*"$/.test(text);
  if (quoted) text = text.slice(1, -1).trim();
  const exactKey = normalKey(text);
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  const keyWords = words.flatMap((w) => w.split('+')).filter(Boolean);
  const found: FoundRow[] = [];
  for (const row of rows) {
    const key = !!row.key && (exactKey === row.key || (!quoted && keyMatches(row.key, keyWords)));
    if (quoted) {
      if (key) found.push({ row, label: [], command: [], key });
      continue;
    }
    const label = matchWords(words, row.label);
    const id = matchWords(words, row.command);
    const src = matchWords(words, row.source);
    if (label || id || src || key) found.push({ row, label: label ?? [], command: id ?? [], key });
  }
  return found;
}

/** Whether every word names a part of the key ("ctrl", "shift", "b"; "UpArrow" or "up"). */
function keyMatches(key: string, words: string[]): boolean {
  const parts = key.split(/[ +]/);
  const labels = keyPresses(key)
    .flat()
    .map((l) => l.toLowerCase());
  return words.every((w) => parts.includes(w) || labels.includes(w));
}
