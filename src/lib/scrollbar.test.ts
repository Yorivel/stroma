import { describe, expect, it } from 'vitest';
import { wheelDistance } from './scrollbar';

/** A wheel event as WebView2 sends one: a notch is wheelDelta 120 (deltaY 100), down is negative wheelDelta. */
function wheel(notchesDown: number, init: { sideways?: number; shift?: boolean; alt?: boolean } = {}): WheelEvent {
  const sideways = init.sideways ?? 0;
  return {
    deltaMode: 0,
    deltaY: notchesDown * 100,
    deltaX: sideways * 100,
    wheelDeltaY: -notchesDown * 120,
    wheelDeltaX: -sideways * 120,
    shiftKey: init.shift ?? false,
    altKey: init.alt ?? false,
  } as unknown as WheelEvent;
}

describe('the wheel, as VS Code scrolls (scrollableElement.ts)', () => {
  it('moves 50 px per notch, whatever the browser would', () => {
    expect(wheelDistance(wheel(1), false)).toBe(50);
    expect(wheelDistance(wheel(-2), false)).toBe(-100);
  });

  it('rounds a fraction of a notch away from zero, so it always moves', () => {
    expect(wheelDistance(wheel(1 / 120), false)).toBe(1);
  });

  it('takes the stronger axis only', () => {
    expect(wheelDistance(wheel(1, { sideways: 0.4 }), false)).toBe(50);
    expect(wheelDistance(wheel(0.4, { sideways: 1 }), false)).toBe(0);
  });

  it('goes sideways with Shift, or on a horizontal bar (the tab strip)', () => {
    expect(wheelDistance(wheel(1, { shift: true }), false)).toBe(0);
    expect(wheelDistance(wheel(1, { shift: true }), true)).toBe(50);
    expect(wheelDistance(wheel(1), true)).toBe(50);
  });

  it('goes five times as far with Alt', () => {
    expect(wheelDistance(wheel(1, { alt: true }), false)).toBe(250);
  });
});
