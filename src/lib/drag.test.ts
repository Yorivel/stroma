// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest';
import { drag, edgeScroll, takesDrops, type DropPlace, type Dragged } from './drag.svelte';

describe('edgeScroll', () => {
  it('scrolls faster the nearer the edge, at most 14 px a frame, and not in between', () => {
    expect([0, 20, 34, 35, 200, 365].map((at) => edgeScroll(at, 400))).toEqual([-11, -5, -1, 0, 0, 0]);
    expect([370, 400, 480].map((at) => edgeScroll(at, 400))).toEqual([1, 10, 14]);
    expect(edgeScroll(-60, 400)).toBe(-14);
  });
});

describe('drag', () => {
  it('asks the innermost target first, then what it lies in', () => {
    const outer = document.createElement('div');
    const inner = outer.appendChild(document.createElement('div'));
    document.elementFromPoint = () => inner;
    const dropped: string[] = [];
    let inside: ReturnType<DropPlace['over']> = null;
    const dragged: Dragged = { kind: 'row', of: {}, key: 'a' };
    takesDrops({ over: () => ({ accept: true, sheet: 'here' }), drop: () => dropped.push('outer') })(outer);
    takesDrops({ over: () => inside, drop: () => dropped.push('inner') })(inner);
    const goes = (reaction: typeof inside) => {
      inside = reaction;
      drag.enter(dragged, '');
      drag.move(1, 1);
      const { sheet, says } = drag.reaction!;
      drag.end(true);
      return sheet ?? says;
    };
    expect(goes(null)).toBe('here');
    expect(goes({ accept: true, says: 'in' })).toBe('in');
    expect(goes({ accept: false, says: 'no' })).toBe('no');
    expect(goes({ accept: false })).toBe('here');
    expect(dropped).toEqual(['outer', 'inner', 'outer']);
  });
});
