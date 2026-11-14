// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest';
import { matchesKey, menuEntry, paletteItems, runShortcut, type Command } from './commands';

/** A key press as the window would see it (no DOM needed: only the fields the helpers read). */
const press = (key: string, mods: Partial<Record<'ctrlKey' | 'shiftKey' | 'altKey' | 'metaKey', boolean>> = {}) => {
  let prevented = false;
  return {
    key,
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

describe('shortcuts', () => {
  it('match the key with exactly its modifiers', () => {
    expect(matchesKey(press('b', { ctrlKey: true }), 'Ctrl+B')).toBe(true);
    expect(matchesKey(press('B', { ctrlKey: true, shiftKey: true }), 'Ctrl+B')).toBe(false);
    expect(matchesKey(press('I', { ctrlKey: true, shiftKey: true }), 'Ctrl+Shift+I')).toBe(true);
    expect(matchesKey(press('F12'), 'F12')).toBe(true);
    expect(matchesKey(press('F1'), 'F12')).toBe(false);
  });

  it('run the enabled command they belong to, once', () => {
    const on = vi.fn();
    const off = vi.fn();
    const commands: Command[] = [
      { id: 'off', label: 'Off', keys: ['Ctrl+B'], enabled: () => false, run: off },
      { id: 'on', label: 'On', keys: ['Ctrl+B'], run: on },
    ];
    const e = press('b', { ctrlKey: true });
    expect(runShortcut(e, commands)).toBe(true);
    expect(e.defaultPrevented).toBe(true);
    expect(runShortcut(e, commands)).toBe(false); // (a key already used isn't used again)
    expect(on).toHaveBeenCalledTimes(1);
    expect(off).not.toHaveBeenCalled();
  });
});

describe('commands in menus and the palette', () => {
  const commands: Command[] = [
    { id: 'a', label: 'Toggle A', menuLabel: 'A', keys: ['Ctrl+A'], checked: () => true, run: () => {} },
    { id: 'b', label: 'B', enabled: () => false, run: () => {} },
    { id: 'exit', label: 'Exit', systemKey: 'Alt+F4', run: () => {} },
  ];

  it('show their menu label, shortcut and state', () => {
    expect(menuEntry(commands[0])).toMatchObject({ label: 'A', keybinding: 'Ctrl+A', checked: true, disabled: false });
    expect(menuEntry(commands[1])).toMatchObject({ label: 'B', disabled: true, checked: undefined });
    expect(menuEntry(commands[2])).toMatchObject({ keybinding: 'Alt+F4' });
  });

  it("leave the ones that can't run out of the palette", () => {
    expect(paletteItems(commands).map((i) => i.id)).toEqual(['a', 'exit']);
  });
});
