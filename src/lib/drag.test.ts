import { describe, expect, it } from 'vitest';
import { edgeScroll } from './drag.svelte';

describe('edgeScroll', () => {
  it('scrolls faster the nearer the edge, at most 14 px a frame, and not in between', () => {
    expect([0, 20, 34, 35, 200, 365].map((at) => edgeScroll(at, 400))).toEqual([-11, -5, -1, 0, 0, 0]);
    expect([370, 400, 480].map((at) => edgeScroll(at, 400))).toEqual([1, 10, 14]);
    expect(edgeScroll(-60, 400)).toBe(-14);
  });
});
