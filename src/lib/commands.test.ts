// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest';
import { menuEntry, paletteItems, ShortcutDispatcher, type Command } from './commands';
import { resolve } from './keybindings';

/** A key press as the window would see it (no DOM needed: only the fields the helpers read). */
const press = (code: string, mods: Partial<Record<'ctrlKey' | 'shiftKey' | 'altKey' | 'metaKey', boolean>> = {}) => {
  let prevented = false;
  return {
    code,
    ctrlKey: false,
    shiftKey: false,
    altKey: false,
    metaKey: false,
    ...mods,
    target: null,
    get defaultPrevented() {
      return prevented;
    },
    preventDefault() {
      prevented = true;
    },
  } as unknown as KeyboardEvent;
};

const bindingsOf = (commands: Command[], user: { key: string; command: string }[] = []) =>
  resolve(new Map(commands.map((c) => [c.id, c.keys ?? []])), user).bindings;

describe('shortcuts', () => {
  it('run the enabled command in force on the key, once', () => {
    const on = vi.fn();
    const off = vi.fn();
    const commands: Command[] = [
      { id: 'on', label: 'On', keys: ['Ctrl+B'], run: on },
      { id: 'off', label: 'Off', keys: ['Ctrl+B'], enabled: () => false, run: off },
    ];
    const dispatcher = new ShortcutDispatcher(() => {});
    const e = press('KeyB', { ctrlKey: true });
    expect(dispatcher.dispatch(e, commands, bindingsOf(commands))).toBe(true);
    expect(e.defaultPrevented).toBe(true);
    expect(dispatcher.dispatch(e, commands, bindingsOf(commands))).toBe(false); // (a key already used isn't used again)
    expect(on).toHaveBeenCalledTimes(1);
    expect(off).not.toHaveBeenCalled();
    expect(dispatcher.dispatch(press('KeyB', { ctrlKey: true, shiftKey: true }), commands, bindingsOf(commands))).toBe(
      false,
    );
  });

  it("follow Keybindings.toml over the table's keys", () => {
    const run = vi.fn();
    const commands: Command[] = [{ id: 'a', label: 'A', keys: ['Ctrl+B'], run }];
    const bindings = bindingsOf(commands, [
      { key: 'ctrl+m', command: 'a' },
      { key: 'ctrl+b', command: '-a' },
    ]);
    const dispatcher = new ShortcutDispatcher(() => {});
    expect(dispatcher.dispatch(press('KeyB', { ctrlKey: true }), commands, bindings)).toBe(false);
    expect(dispatcher.dispatch(press('KeyM', { ctrlKey: true }), commands, bindings)).toBe(true);
    expect(run).toHaveBeenCalledTimes(1);
  });

  it("wait for a chord's second key, and say when it makes no shortcut", () => {
    const run = vi.fn();
    const status = vi.fn();
    const commands: Command[] = [{ id: 'k', label: 'K', keys: ['Ctrl+K Ctrl+S'], run }];
    const dispatcher = new ShortcutDispatcher(status);
    const bindings = bindingsOf(commands);
    expect(dispatcher.dispatch(press('KeyK', { ctrlKey: true }), commands, bindings)).toBe(true);
    expect(status).toHaveBeenLastCalledWith('(Ctrl+K) was pressed. Waiting for second key of chord...');
    expect(dispatcher.dispatch(press('ControlLeft', { ctrlKey: true }), commands, bindings)).toBe(false);
    expect(dispatcher.waiting).toBe(true);
    dispatcher.dispatch(press('KeyS', { ctrlKey: true }), commands, bindings);
    expect(dispatcher.waiting).toBe(false);
    expect(run).toHaveBeenCalledTimes(1);
    dispatcher.dispatch(press('KeyK', { ctrlKey: true }), commands, bindings);
    expect(dispatcher.dispatch(press('KeyX'), commands, bindings)).toBe(true);
    expect(status).toHaveBeenLastCalledWith('The key combination (Ctrl+K, X) is not a command.', 10_000);
    expect(run).toHaveBeenCalledTimes(1);
  });
});

describe('commands in menus and the palette', () => {
  const commands: Command[] = [
    { id: 'a', label: 'Toggle A', menuLabel: 'A', keys: ['Ctrl+A'], checked: () => true, run: () => {} },
    { id: 'b', label: 'B', enabled: () => false, run: () => {} },
    { id: 'exit', label: 'Exit', systemKey: 'Alt+F4', run: () => {} },
  ];
  const bindings = bindingsOf(commands);

  it('show their menu label, shortcut in force and state', () => {
    expect(menuEntry(commands[0], bindings)).toMatchObject({
      label: 'A',
      keybinding: 'Ctrl+A',
      checked: true,
      disabled: false,
    });
    expect(menuEntry(commands[1], bindings)).toMatchObject({ label: 'B', disabled: true, checked: undefined });
    expect(menuEntry(commands[2], bindings)).toMatchObject({ keybinding: 'Alt+F4' });
    expect(menuEntry(commands[0], bindingsOf(commands, [{ key: 'ctrl+q', command: 'a' }]))).toMatchObject({
      keybinding: 'Ctrl+Q',
    });
  });

  it("leave the ones that can't run out of the palette", () => {
    expect(paletteItems(commands, bindings).map((i) => i.id)).toEqual(['exit', 'a']); // (by name)
  });

  it('puts the commands used last on top of the palette, the others by name', () => {
    const commands: Command[] = ['Beta', 'Alpha', 'Gamma'].map((label) => ({ id: label, label, run: () => {} }));
    commands.push({ id: 'index', label: 'By Index', hidden: true, run: () => {} });
    const items = paletteItems(commands, [], ['Gamma', 'gone']);
    expect(items.map((i) => [i.id, i.separator])).toEqual([
      ['Gamma', 'recently used'],
      ['Alpha', 'other commands'],
      ['Beta', undefined],
    ]);
  });

  it('works while typing, but for the keys that edit the text', () => {
    const run = vi.fn();
    const keys = ['Ctrl+N', 'F6', 'Alt+Left', 'Ctrl+A', 'Delete', 'Ctrl+Left', 'N'];
    const commands: Command[] = [{ id: 'a', label: 'A', keys, run }];
    const field = document.createElement('input');
    const typed = (code: string, mods = {}) => {
      const e = Object.assign(press(code, mods), {});
      Object.defineProperty(e, 'target', { value: field });
      return new ShortcutDispatcher(() => {}).dispatch(e, commands, bindingsOf(commands));
    };
    const ctrl = { ctrlKey: true };
    expect([typed('KeyN', ctrl), typed('F6'), typed('ArrowLeft', { altKey: true })]).toEqual([true, true, true]);
    expect([typed('KeyA', ctrl), typed('Delete'), typed('ArrowLeft', ctrl), typed('KeyN')]).toEqual(
      Array(4).fill(false),
    );
  });
});
