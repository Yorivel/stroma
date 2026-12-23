import { describe, expect, it } from 'vitest';

import { ListState, type ListOptions } from './list.svelte';

const NAMES = ['Alpha', 'Beta', 'Gamma', 'Delta', 'Echo', 'Bravo'];

function list(options: Partial<ListOptions> = {}) {
  let rows = NAMES;
  const opened: string[] = [];
  const l = new ListState({
    keys: () => rows,
    labels: () => rows,
    multiple: () => true,
    page: () => 3,
    onopen: (key) => void opened.push(key),
    ...options,
  });
  const press = (key: string, with_: Partial<KeyboardEvent> = {}) =>
    l.keydown({ key, preventDefault: () => {}, ...with_ } as KeyboardEvent);
  return {
    l,
    opened,
    press,
    set: (next: string[]) => {
      rows = next;
      l.follow(rows);
    },
    selected: () => [...l.selection],
  };
}

describe('ListState', () => {
  it('moves the active row with the keys and leaves the selection alone', () => {
    const { l, press, selected } = list();
    l.click({} as MouseEvent, 'Beta');
    const at = ['ArrowDown', 'ArrowDown', 'ArrowUp', 'End', 'ArrowDown', 'PageUp', 'Home', 'PageDown'].map((key) => {
      expect(press(key)).toBe(true);
      return l.focused;
    });
    expect(at).toEqual(['Gamma', 'Delta', 'Gamma', 'Bravo', 'Bravo', 'Gamma', 'Alpha', 'Delta']);
    expect(selected()).toEqual(['Beta']);
    expect(press('ArrowDown', { altKey: true })).toBe(false);
  });

  it('finds a row by typing, capitals too', () => {
    const { l, press } = list();
    expect(press('B', { shiftKey: true })).toBe(true);
    expect(l.focused).toBe('Beta');
    press('r');
    expect(l.focused).toBe('Bravo');
    expect(press('z')).toBe(false);
  });

  it('selects several with Ctrl, Shift, Ctrl+A and Shift with the arrows', () => {
    const { l, press, selected } = list();
    l.click({} as MouseEvent, 'Beta');
    expect(l.click({ ctrlKey: true } as MouseEvent, 'Delta')).toBe(false);
    expect(selected()).toEqual(['Beta', 'Delta']);
    l.click({ shiftKey: true } as MouseEvent, 'Echo');
    expect(selected()).toEqual(['Delta', 'Echo']);
    press('ArrowDown', { shiftKey: true });
    expect(selected()).toEqual(['Delta', 'Echo', 'Bravo']);
    press('ArrowUp', { shiftKey: true });
    expect(selected()).toEqual(['Delta', 'Echo']);
    expect([l.picked('Echo'), l.picked('Alpha')]).toEqual([['Delta', 'Echo'], ['Alpha']]);
    press('a', { ctrlKey: true });
    expect(selected()).toEqual(NAMES);
  });

  it('keeps Ctrl+A from the browser where one row is selected at most', () => {
    const { press, selected } = list({ multiple: () => false });
    expect(press('a', { ctrlKey: true })).toBe(true);
    expect(selected()).toEqual([]);
  });

  it('clears several first, then the active row too', () => {
    const { l, press, selected } = list();
    press('a', { ctrlKey: true });
    l.focus('Beta');
    expect(press('Escape')).toBe(true);
    expect([l.focused, selected()]).toEqual(['Beta', []]);
    press('Escape');
    expect(l.focused).toBeNull();
    expect(press('Escape')).toBe(false);
  });

  it('opens the active row on Enter, which selects it', () => {
    const { l, press, opened, selected } = list();
    expect(press('Enter')).toBe(false);
    l.focus('Gamma');
    press('Enter');
    expect([opened, selected()]).toEqual([['Gamma'], ['Gamma']]);
  });

  it('makes the next row the active one when the active row goes, the last one at the end', () => {
    const { l, set, selected } = list();
    l.click({} as MouseEvent, 'Beta');
    set(NAMES.filter((n) => n !== 'Beta'));
    expect([l.focused, selected()]).toEqual(['Gamma', []]);
    l.focus('Gamma');
    set(['Alpha', 'Echo', 'Bravo']); // (several at once: the next that is left)
    expect(l.focused).toBe('Echo');
    l.focus('Bravo');
    set(['Alpha', 'Gamma']);
    expect(l.focused).toBe('Alpha');
    set([]); // (being read)
    set(['Alpha', 'Gamma']);
    expect(l.focused).toBe('Alpha');
  });

  it('keeps hidden rows selected, their group active in their place', () => {
    const { l, set, selected } = list({ hidden: () => NAMES, heir: (gone) => (gone === 'Delta' ? 'Alpha' : null) });
    l.click({} as MouseEvent, 'Delta');
    set(['Alpha', 'Beta']);
    expect([l.focused, selected()]).toEqual(['Alpha', ['Delta']]);
  });

  it('moves by rows and columns in a grid', () => {
    const { l, press } = list({ columns: () => 4 });
    const at = ['ArrowRight', 'ArrowRight', 'ArrowDown', 'ArrowUp', 'ArrowUp', 'ArrowLeft'].map((key) => {
      press(key);
      return l.focused;
    });
    expect(at).toEqual(['Alpha', 'Beta', 'Bravo', 'Beta', 'Beta', 'Alpha']);
  });

  it('selects as it moves where the selected row shows beside the list', () => {
    const { l, press, set, selected } = list({ selectsOnMove: true, multiple: () => false });
    press('ArrowDown');
    press('ArrowDown');
    expect(selected()).toEqual(['Beta']);
    set(['Alpha', 'Gamma']);
    expect([l.focused, selected()]).toEqual(['Gamma', ['Gamma']]);
  });
});
