import { describe, expect, it } from 'vitest';
import { InputHistory } from './history.svelte';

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
