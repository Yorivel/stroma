import { describe, expect, it } from 'vitest';
import {
  changeKeybinding,
  keyLabel,
  normalKey,
  pressOf,
  removeKeybinding,
  resetKeybinding,
  resolve,
  searchRows,
  shortcutRows,
} from './keybindings';

const defaults = new Map([
  ['toggle-sidebar', ['Ctrl+B']],
  ['command-palette', ['Ctrl+Shift+P', 'F1']],
  ['keyboard-shortcuts', ['Ctrl+K Ctrl+S']],
  ['refresh', []],
]);
const labels = new Map([
  ['toggle-sidebar', 'Toggle Primary Side Bar'],
  ['command-palette', 'Show All Commands'],
  ['keyboard-shortcuts', 'Preferences: Open Keyboard Shortcuts'],
  ['refresh', 'Refresh'],
]);

describe('keys', () => {
  it('reads every written form into one, and shows it as VS Code does', () => {
    expect(normalKey('Shift+Ctrl+P')).toBe('ctrl+shift+p');
    expect(normalKey(' ctrl+k   Ctrl+S ')).toBe('ctrl+k ctrl+s');
    expect(normalKey('ctrl+,')).toBe('ctrl+,');
    expect(normalKey('ctrl+hyper+p')).toBeNull();
    expect(normalKey('ctrl+')).toBeNull();
    expect(normalKey('a b c')).toBeNull();
    expect(keyLabel('ctrl+k ctrl+s')).toBe('Ctrl+K Ctrl+S');
    expect(keyLabel('alt+up')).toBe('Alt+UpArrow');
  });

  it('takes a press from where the key is', () => {
    const press = (code: string, mods: Partial<KeyboardEvent> = {}) =>
      pressOf({ code, ctrlKey: false, shiftKey: false, altKey: false, metaKey: false, ...mods } as KeyboardEvent);
    expect(press('KeyP', { ctrlKey: true, shiftKey: true })).toBe('ctrl+shift+p');
    expect(press('Comma', { ctrlKey: true })).toBe('ctrl+,');
    expect(press('ArrowUp', { altKey: true })).toBe('alt+up');
    expect(press('ControlLeft', { ctrlKey: true })).toBeNull();
  });
});

describe('resolve', () => {
  it('lays the user entries over the defaults', () => {
    const { bindings, problems } = resolve(defaults, [
      { key: 'ctrl+alt+b', command: 'toggle-sidebar' },
      { key: 'ctrl+b', command: '-toggle-sidebar' },
      { key: 'f5', command: 'refresh' },
      { key: 'f9', command: 'no-such-command' },
      { key: 'ctrl+hyper', command: 'refresh' },
      { key: '', command: '-command-palette' },
    ]);
    expect(bindings).toEqual([
      { key: 'ctrl+k ctrl+s', command: 'keyboard-shortcuts', source: 'System' },
      { key: 'ctrl+alt+b', command: 'toggle-sidebar', source: 'User' },
      { key: 'f5', command: 'refresh', source: 'User' },
    ]);
    expect(problems).toHaveLength(2);
  });
});

describe('the page', () => {
  const user = [{ key: 'ctrl+alt+b', command: 'toggle-sidebar' }];
  const rows = shortcutRows(resolve(defaults, user).bindings, labels);

  it("sorts as VS Code's: with a key first, by label, User before System", () => {
    expect(rows.map((r) => [r.command, r.key, r.source])).toEqual([
      ['keyboard-shortcuts', 'ctrl+k ctrl+s', 'System'],
      ['command-palette', 'ctrl+shift+p', 'System'],
      ['command-palette', 'f1', 'System'],
      ['toggle-sidebar', 'ctrl+alt+b', 'User'],
      ['toggle-sidebar', 'ctrl+b', 'System'],
      ['refresh', '', 'System'],
    ]);
  });

  it("edits Keybindings.toml as VS Code's editing does", () => {
    const system = rows.find((r) => r.key === 'ctrl+b')!;
    const mine = rows.find((r) => r.key === 'ctrl+alt+b')!;
    expect(changeKeybinding(system, 'ctrl+m')).toEqual({
      remove: [],
      add: [
        { key: 'ctrl+m', command: 'toggle-sidebar' },
        { key: 'ctrl+b', command: '-toggle-sidebar' },
      ],
    });
    expect(changeKeybinding(mine, 'ctrl+m')).toEqual({
      remove: [{ key: 'ctrl+alt+b', command: 'toggle-sidebar' }],
      add: [{ key: 'ctrl+m', command: 'toggle-sidebar' }],
    });
    expect(removeKeybinding(system)).toEqual({ remove: [], add: [{ key: 'ctrl+b', command: '-toggle-sidebar' }] });
    const removed = [...user, { key: 'ctrl+b', command: '-toggle-sidebar' }];
    expect(resetKeybinding(mine, removed).remove).toEqual(removed);
  });

  it('searches labels, ids, sources and keys', () => {
    const found = (q: string) => searchRows(rows, q).map((f) => `${f.row.command} ${f.row.key}`);
    expect(found('side bar')).toEqual(['toggle-sidebar ctrl+alt+b', 'toggle-sidebar ctrl+b']);
    expect(found('ctrl+b')).toEqual(['toggle-sidebar ctrl+alt+b', 'toggle-sidebar ctrl+b']);
    expect(found('"ctrl+b"')).toEqual(['toggle-sidebar ctrl+b']);
    expect(found('@source:user')).toEqual(['toggle-sidebar ctrl+alt+b']);
    expect(found('@command:refresh')).toEqual(['refresh ']);
    expect(searchRows(rows, 'side')[0].label).toEqual([{ start: 15, end: 19 }]);
  });
});
