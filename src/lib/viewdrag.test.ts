import { describe, expect, it } from 'vitest';
import { fitTabs, placeView } from './viewdrag.svelte';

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

describe('fitTabs', () => {
  // (VS Code 1.146's panel, 548 wide, measured live: Problems 86, Terminal 80 and the "..." item)
  const widths: Record<string, number> = { problems: 86, output: 74, debug: 110, terminal: 80, ports: 60, chat: 58 };
  const size = (id: string) => widths[id];
  const panel = ['problems', 'output', 'debug', 'terminal', 'ports'];

  it('shows every tab when they all fit', () => {
    expect(fitTabs(panel, 'terminal', size, 500, 44)).toEqual(panel);
  });

  it('keeps the open tab, dropping the one before it and making room for the "..." item', () => {
    expect(fitTabs(panel, 'terminal', size, 260, 44)).toEqual(['problems', 'terminal']);
    expect(fitTabs(panel, 'output', size, 260, 44)).toEqual(['problems', 'output']);
  });

  it('leaves only the "..." item when even the open tab has no room (VS Code\'s narrow secondary side bar)', () => {
    expect(fitTabs(['chat', 'output'], 'output', size, 94, 40)).toEqual([]);
  });
});
