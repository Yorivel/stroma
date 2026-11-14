import { describe, expect, it } from 'vitest';
import { navigate } from './keys';

describe('navigate', () => {
  const menu = { orientation: 'vertical' } as const;
  const list = { orientation: 'vertical', wrap: false, start: 'first' } as const;

  it('wraps in menus and starts from the ends', () => {
    expect(navigate('ArrowDown', 2, 3, menu)).toBe(0);
    expect(navigate('ArrowUp', 0, 3, menu)).toBe(2);
    expect(navigate('ArrowDown', -1, 3, menu)).toBe(0);
    expect(navigate('ArrowUp', -1, 3, menu)).toBe(2);
    expect(navigate('Home', 1, 3, menu)).toBe(0);
    expect(navigate('End', 1, 3, menu)).toBe(2);
  });

  it('stops at the ends of lists and starts at the first', () => {
    expect(navigate('ArrowDown', 2, 3, list)).toBe(2);
    expect(navigate('ArrowUp', 0, 3, list)).toBe(0);
    expect(navigate('ArrowUp', -1, 3, list)).toBe(0);
  });

  it('only takes the keys of its orientation', () => {
    expect(navigate('ArrowRight', 0, 3, menu)).toBeNull();
    expect(navigate('ArrowRight', 0, 3, { orientation: 'horizontal' })).toBe(1);
    expect(navigate('ArrowDown', 0, 3, { orientation: 'both' })).toBe(1);
    expect(navigate('Home', 2, 3, { orientation: 'vertical', homeEnd: false })).toBeNull();
    expect(navigate('a', 0, 3, menu)).toBeNull();
    expect(navigate('ArrowDown', -1, 0, menu)).toBeNull();
  });
});
