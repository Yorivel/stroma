import { describe, expect, it } from 'vitest';
import { cubicBezier, easeOut } from './easing';

describe('cubicBezier', () => {
  it('matches CSS ease-out', () => {
    expect(easeOut(0)).toBe(0);
    expect(easeOut(1)).toBe(1);
    expect(easeOut(0.25)).toBeCloseTo(0.3781, 3);
    expect(easeOut(0.5)).toBeCloseTo(0.6846, 3);
    expect(easeOut(0.75)).toBeCloseTo(0.9065, 3);
  });

  it('is the identity for linear control points', () => {
    const linear = cubicBezier(1 / 3, 1 / 3, 2 / 3, 2 / 3);
    expect(linear(0.3)).toBeCloseTo(0.3, 5);
  });
});
