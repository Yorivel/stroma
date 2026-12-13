import { describe, expect, it } from 'vitest';
import { placeView } from './viewdrag.svelte';

describe('placeView', () => {
  it('puts a view before or after the tab it was dropped on', () => {
    expect(placeView(['a', 'b'], 'x', { part: 'panel', target: 'b', before: true })).toEqual(['a', 'x', 'b']);
    expect(placeView(['a', 'b'], 'x', { part: 'panel', target: 'a', before: false })).toEqual(['a', 'x', 'b']);
  });

  it('puts it at the end past the last tab, or into an empty part', () => {
    expect(placeView(['a'], 'x', { part: 'panel', before: false })).toEqual(['a', 'x']);
    expect(placeView([], 'x', { part: 'panel', before: false })).toEqual(['x']);
  });

  it('moves a view along its own strip', () => {
    expect(placeView(['a', 'b', 'c'], 'a', { part: 'panel', target: 'c', before: false })).toEqual(['b', 'c', 'a']);
    expect(placeView(['a', 'b', 'c'], 'c', { part: 'panel', target: 'a', before: true })).toEqual(['c', 'a', 'b']);
  });
});
