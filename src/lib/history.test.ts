import { describe, expect, it } from 'vitest';
import { InputHistory, TabHistory, type Place } from './history.svelte';

describe('InputHistory (VS Code HistoryInputBox)', () => {
  it('walks back to the oldest and stays there, then forward to an empty input', () => {
    const h = new InputHistory();
    h.add('one');
    h.add('two');
    let v = '';
    v = h.showPrevious(v);
    expect(v).toBe('two');
    v = h.showPrevious(v);
    expect(v).toBe('one');
    v = h.showPrevious(v);
    expect(v).toBe('one');
    v = h.showNext(v);
    expect(v).toBe('two');
    v = h.showNext(v);
    expect(v).toBe('');
  });

  it('keeps typed text that is not in it yet', () => {
    const h = new InputHistory();
    h.add('one');
    expect(h.showPrevious('typed')).toBe('one');
    expect(h.showNext('one')).toBe('typed');
  });

  it('moves a value added again to the end, and keeps the newest within the limit', () => {
    const h = new InputHistory(2);
    h.add('a');
    h.add('b');
    h.add('a');
    expect(h.showPrevious('')).toBe('a');
    h.add('c');
    expect(h.size).toBe(2);
    expect(h.showPrevious('')).toBe('c');
    expect(h.showPrevious('c')).toBe('a');
    expect(h.showPrevious('a')).toBe('a');
  });

  it('ignores empty values', () => {
    const h = new InputHistory();
    h.add('');
    expect(h.size).toBe(0);
    expect(h.showPrevious('')).toBe('');
  });

  it('gives its values back and restores them, telling when one is added', () => {
    const h = new InputHistory();
    let changes = 0;
    h.onchange = () => changes++;
    h.restore(['a', 'b', 'a', '']);
    expect(h.values()).toEqual(['a', 'b']);
    expect(h.showPrevious('')).toBe('b');
    h.add('c');
    expect(changes).toBe(1);
    expect(h.values()).toEqual(['a', 'b', 'c']);
  });
});

describe('TabHistory (the tabs, and the mods beside them)', () => {
  const there = () => true;
  const back = (h: TabHistory) => {
    const place = h.step(-1, there);
    return place && `${place.tab} ${place.mod}`;
  };
  const visited = (...places: [string, string | null, boolean?][]) => {
    const h = new TabHistory();
    for (const [tab, mod, passing] of places) h.visit({ tab, mod }, passing);
    return h;
  };

  it('goes back through the mods shown beside a tab, then to how it was without one', () => {
    const h = visited(['list', ''], ['conflicts', ''], ['conflicts', 'A'], ['conflicts', 'B']);
    expect([back(h), back(h), back(h), back(h)]).toEqual(['conflicts A', 'conflicts ', 'list ', null]);
    expect(h.step(1, there)).toMatchObject({ tab: 'conflicts', mod: '' });
  });

  it('leaves the history as it is while another view is in front of the mod', () => {
    const h = visited(['a', ''], ['b', ''], ['b', 'X']);
    expect(back(h)).toBe('b ');
    h.visit({ tab: 'b', mod: '' }, false, true);
    expect(back(h)).toBe('a ');
    h.visit({ tab: 'a', mod: '' }, false, true);
    expect(h.step(1, there)).toMatchObject({ tab: 'b', mod: '' });
    expect(h.step(1, there)).toMatchObject({ tab: 'b', mod: 'X' });
    // (put behind a download, and another tab opened: the mod wasn't seen there)
    h.visit({ tab: 'b', mod: '' }, false, true);
    h.visit({ tab: 'c', mod: '' }, false, true);
    expect([back(h), h.step(1, there)?.mod]).toEqual(['b X', '']);
  });

  it('keeps the tabs of a mod that was deleted', () => {
    const h = visited(['a', ''], ['a', 'X'], ['b', 'X']);
    h.forget('X');
    expect([back(h), back(h)]).toEqual(['a ', null]);
  });

  it('comes back to the tab and its mod from the mod list', () => {
    const h = visited(['conflicts', 'A'], ['list', 'A']);
    expect(back(h)).toBe('conflicts A');
  });

  it('comes back in one step, also when another mod was selected in the mod list', () => {
    const h = visited(['conflicts', 'A'], ['list', 'A'], ['list', 'B', true]);
    expect(back(h)).toBe('conflicts A');
    expect(h.step(1, there)).toMatchObject({ tab: 'list', mod: 'B' });
  });

  it('keeps only the last of the mods the selection passed', () => {
    const h = visited(['list', 'A'], ['list', 'B', true], ['list', 'C', true], ['list', 'D', true]);
    expect(back(h)).toBe('list A');
    expect(h.can(-1, there)).toBe(false);
  });

  it('forgets the mods as their view closes, but not the way back between the tabs', () => {
    const h = visited(['list', ''], ['conflicts', 'A'], ['conflicts', 'B'], ['conflicts', '']);
    expect(back(h)).toBe('list ');
    expect(h.step(1, there)).toMatchObject({ tab: 'conflicts', mod: '' });
  });

  it('waits for a tab whose mod is not known yet, and does not lose the way forward', () => {
    const h = visited(['a', 'A'], ['b', null], ['b', 'B']);
    expect(back(h)).toBe('a A');
    h.visit({ tab: 'a', mod: null });
    expect(h.can(1, there)).toBe(true);
    expect(h.step(1, there)).toMatchObject({ tab: 'b', mod: 'B' });
  });

  it('follows a renamed mod and skips what is gone', () => {
    const h = visited(['t', 'A'], ['t', 'B'], ['t', 'C']);
    h.rename('A', 'Z');
    const place = h.step(-1, (p: Place) => p.mod !== 'B');
    expect(place?.mod).toBe('Z');
  });
});
