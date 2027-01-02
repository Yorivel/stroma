import { describe, expect, it } from 'vitest';
import {
  ARRANGEMENTS,
  draggedTo,
  dropSide,
  evened,
  filled,
  groupsOf,
  halfAt,
  laidOut,
  neighbour,
  readLayout,
  resized,
  splitAt,
  turned,
  without,
} from './grouplayout.ts';
import type { Layout, Side } from './grouplayout.ts';

const row = (parts: Layout[], shares = parts.map(() => 1 / parts.length)) => ({ across: true, parts, shares });
const column = (parts: Layout[], shares = parts.map(() => 1 / parts.length)) => ({ across: false, parts, shares });

const ROOM = { x: 0, y: 0, width: 1000, height: 600 };

describe('the layout of groups', () => {
  it('puts a new group at the asked side', () => {
    expect(splitAt(1, 1, 'right', 2)).toEqual(row([1, 2]));
    expect(splitAt(1, 1, 'left', 2)).toEqual(row([2, 1]));
    expect(splitAt(1, 1, 'up', 2)).toEqual(column([2, 1]));
  });

  it('halves only the group that is split the other way', () => {
    expect(splitAt(row([1, 2]), 2, 'down', 3)).toEqual(row([1, column([2, 3])]));
  });

  it('shares evenly among groups of one size, and halves one of uneven ones', () => {
    expect(splitAt(row([1, 2]), 1, 'right', 3)).toEqual(row([1, 3, 2]));
    expect(splitAt(row([1, 2], [0.75, 0.25]), 1, 'right', 3)).toEqual(row([1, 3, 2], [0.375, 0.375, 0.25]));
  });

  it('gives the room of a closed group back, and keeps no branch of one', () => {
    expect(without(row([1, column([2, 3])]), 3)).toEqual(row([1, 2]));
    expect(without(row([1, 2, 3], [0.5, 0.2, 0.3]), 2)).toEqual(row([1, 3], [0.7, 0.3]));
    expect(without(row([1, 2]), 1)).toBe(2);
    expect(without(1, 1)).toBeNull();
  });

  it('joins a branch left over with the one around it', () => {
    const layout = row([1, column([2, row([3, 4])])]);
    expect(without(layout, 2)).toEqual(row([1, 3, 4], [0.5, 0.25, 0.25]));
  });

  it('resizes the branch a line belongs to, and evens all', () => {
    const layout = row([1, column([2, 3])]);
    const uneven = resized(layout, [1], [0.2, 0.8]);
    expect(uneven).toEqual(row([1, column([2, 3], [0.2, 0.8])]));
    expect(evened(uneven)).toEqual(layout);
    expect(turned(layout)).toEqual(column([1, row([2, 3])]));
  });

  it('knows which group lies beside another', () => {
    const layout = row([1, column([2, 3], [0.4, 0.6])]);
    expect(neighbour(layout, 1, 'right')).toBe(3);
    expect(neighbour(layout, 2, 'left')).toBe(1);
    expect(neighbour(layout, 2, 'down')).toBe(3);
    expect(neighbour(layout, 1, 'up')).toBeNull();
  });

  it('keeps every group at its smallest while there is room', () => {
    const { groups } = laidOut(row([1, 2, 3], [0.1, 0.45, 0.45]), ROOM);
    expect([...groups.values()].map((r) => Math.round(r.width))).toEqual([220, 390, 390]);
    const tight = laidOut(row([1, 2, 3]), { ...ROOM, width: 300 }).groups;
    expect([...tight.values()].map((r) => r.width)).toEqual([100, 100, 100]);
  });

  it('has a line before every part but the first', () => {
    const { lines } = laidOut(row([1, column([2, 3])]), ROOM);
    expect(lines.map(({ path, after, across, rect }) => ({ path, after, across, at: [rect.x, rect.y] }))).toEqual([
      { path: [], after: 0, across: true, at: [500, 0] },
      { path: [1], after: 0, across: false, at: [500, 300] },
    ]);
  });

  it('pushes the next part once the one beside the line is at its smallest', () => {
    const line = { sizes: [300, 300, 400], mins: [220, 220, 220], after: 0 };
    expect(draggedTo(line, 350)).toEqual([350, 250, 400]);
    expect(draggedTo(line, 450)).toEqual([450, 220, 330]);
    expect(draggedTo(line, 5000)).toEqual([560, 220, 220]);
    expect(draggedTo(line, 0)).toEqual([220, 380, 400]);
    expect(draggedTo({ ...line, after: 1 }, 400)).toEqual([220, 220, 560]);
  });

  it('fills the ready-made layouts in the order of their places', () => {
    for (const layout of Object.values(ARRANGEMENTS)) {
      const places = groupsOf(layout);
      expect(places).toEqual(places.map((_, i) => i));
      expect(groupsOf(filled(layout, [7, 5, 9, 4]))).toEqual([7, 5, 9, 4].slice(0, places.length));
    }
  });

  it('reads a saved layout only when it holds every group once', () => {
    const known = new Set([1, 2, 3]);
    const layout = row([1, column([2, 3], [0.2, 0.8])]);
    expect(readLayout(JSON.parse(JSON.stringify(layout)), known)).toEqual(layout);
    expect(readLayout(row([1, 2]), known)).toBeNull();
    expect(readLayout(row([1, 1, 2, 3]), known)).toEqual(row([1, 2, 3]));
    expect(readLayout({ across: true, parts: [1, 2, 3], shares: ['x'] }, known)).toEqual(row([1, 2, 3]));
    for (const broken of [null, 'x', {}, { across: true, parts: 4 }]) expect(readLayout(broken, known)).toBeNull();
  });

  it('stays whole through any splits and closings', () => {
    let seed = 7;
    const random = (n: number) => (seed = (seed * 16807) % 2147483647) % n;
    for (let round = 0; round < 200; round++) {
      let layout: Layout = 0;
      const open = new Set([0]);
      for (let step = 1; step < 25; step++) {
        const at = [...open][random(open.size)];
        if (open.size > 1 && random(3) === 0) {
          layout = without(layout, at)!;
          open.delete(at);
        } else {
          layout = splitAt(layout, at, (['left', 'right', 'up', 'down'] as Side[])[random(4)], step);
          open.add(step);
        }
        expect(new Set(groupsOf(layout))).toEqual(open);
        expect(groupsOf(layout)).toHaveLength(open.size);
        const area = [...laidOut(layout, ROOM).groups.values()].reduce((all, p) => all + p.width * p.height, 0);
        expect(area / (ROOM.width * ROOM.height)).toBeCloseTo(1, 6);
      }
    }
  });
});

describe('where a drop on a group goes', () => {
  const room = { x: 100, y: 50, width: 1000, height: 500 };
  const at = (across: number, down: number, group = false) =>
    dropSide(room, 100 + 1000 * across, 50 + 500 * down, group);

  it('at an edge to that side, the corners left and right, else into it (as VS Code: measured 2027-01-02)', () => {
    expect([at(0.05, 0.5), at(0.95, 0.5), at(0.5, 0.05), at(0.5, 0.95)]).toEqual(['left', 'right', 'up', 'down']);
    expect([at(0.11, 0.5), at(0.5, 0.5), at(0.5, 0.11), at(0.89, 0.89)]).toEqual([null, null, null, null]);
    expect([at(0.32, 0.05), at(0.35, 0.05), at(0.68, 0.95)]).toEqual(['left', 'up', 'right']);
  });

  it('a whole group from 30 % on, left and right', () => {
    expect([at(0.28, 0.5, true), at(0.32, 0.5, true), at(0.72, 0.5, true)]).toEqual(['left', null, 'right']);
    expect([at(0.5, 0.05, true), at(0.5, 0.2, true)]).toEqual(['up', null]);
  });

  it('covers that half', () => {
    expect(halfAt(room, 'right')).toEqual({ x: 600, y: 50, width: 500, height: 500 });
    expect(halfAt(room, 'down')).toEqual({ x: 100, y: 300, width: 1000, height: 250 });
    expect(halfAt(room, null)).toBe(room);
  });
});
