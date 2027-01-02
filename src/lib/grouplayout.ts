/*
 * How the editor's groups of tabs lie beside and below each other (#165): a tree, as VS Code's grid
 * (base/browser/ui/grid/gridview.ts). A branch lays its parts out in one direction; a part is a group or a branch of
 * the other direction. Sizes are shares of the branch's room, so that the window can change its size.
 * Every function gives a new layout and leaves the one it got as it is.
 */

export type Side = 'left' | 'right' | 'up' | 'down';
/** Parts beside each other (`across`) or below each other. */
export interface Branch {
  across: boolean;
  parts: Layout[];
  /** Each part's share of the room, 1 together. */
  shares: number[];
}
/** A group's id, or a branch of them. */
export type Layout = number | Branch;

const isAcross = (side: Side) => side === 'left' || side === 'right';
const isBefore = (side: Side) => side === 'left' || side === 'up';
const evenly = (n: number) => Array.from({ length: n }, () => 1 / n);
/** Whether the shares are all the same (but for rounding). */
const isEven = (shares: number[]) => shares.every((s) => Math.abs(s - 1 / shares.length) < 0.005);

/** The groups in the order they lie: left to right, top to bottom (VS Code's grid order; Ctrl+1, Ctrl+2...). */
export const groupsOf = (layout: Layout): number[] =>
  typeof layout === 'number' ? [layout] : layout.parts.flatMap(groupsOf);

/** Tidies a branch: a branch of one part is that part, and one that runs as its parent does is part of the parent. */
function tidy({ across, parts, shares }: Branch): Layout {
  if (parts.length === 1) return parts[0];
  const flat = parts.map((part, i) =>
    typeof part !== 'number' && part.across === across
      ? { parts: part.parts, shares: part.shares.map((s) => s * shares[i]) }
      : { parts: [part], shares: [shares[i]] },
  );
  return { across, parts: flat.flatMap((f) => f.parts), shares: flat.flatMap((f) => f.shares) };
}

/** Puts the group `added` at a side of the group `at`. Groups of the same size share the room evenly again, else the
 *  new one gets half of `at`'s (workbench.editor.splitSizing "auto"). */
export function splitAt(layout: Layout, at: number, side: Side, added: number): Layout {
  const across = isAcross(side);
  if (typeof layout === 'number')
    return layout === at
      ? { across, parts: isBefore(side) ? [added, layout] : [layout, added], shares: [0.5, 0.5] }
      : layout;
  const i = layout.parts.indexOf(at);
  if (i < 0 || layout.across !== across)
    return tidy({ ...layout, parts: layout.parts.map((part) => splitAt(part, at, side, added)) });
  const parts = layout.parts.toSpliced(isBefore(side) ? i : i + 1, 0, added);
  const half = layout.shares[i] / 2;
  const shares = isEven(layout.shares) ? evenly(parts.length) : layout.shares.toSpliced(i, 1, half, half);
  return { across, parts, shares };
}

/** Takes a group out; null: it was the only one. Its room goes as {@link splitAt} gave it: to all, or to the one
 *  beside it. */
export function without(layout: Layout, gone: number): Layout | null {
  if (typeof layout === 'number') return layout === gone ? null : layout;
  const i = layout.parts.indexOf(gone);
  if (i < 0) return tidy({ ...layout, parts: layout.parts.map((part) => without(part, gone) ?? part) });
  const parts = layout.parts.toSpliced(i, 1);
  const shares = layout.shares.toSpliced(i, 1);
  shares[Math.max(0, i - 1)] += layout.shares[i];
  return tidy({ ...layout, parts, shares: isEven(layout.shares) ? evenly(parts.length) : shares });
}

/** Gives the branch at `path` (the places of the parts that lead to it) these shares: a line was dragged. */
export function resized(layout: Layout, path: number[], shares: number[]): Layout {
  if (typeof layout === 'number') return layout;
  if (!path.length) return { ...layout, shares };
  const [i, ...rest] = path;
  return { ...layout, parts: layout.parts.map((part, at) => (at === i ? resized(part, rest, shares) : part)) };
}

/** All groups of a branch the same size, in every branch (Reset Editor Group Sizes). */
export const evened = (layout: Layout): Layout =>
  typeof layout === 'number'
    ? layout
    : { ...layout, parts: layout.parts.map(evened), shares: evenly(layout.parts.length) };

/** Beside each other becomes below each other, and the other way round (Toggle Vertical/Horizontal Editor Layout). */
export const turned = (layout: Layout): Layout =>
  typeof layout === 'number' ? layout : { ...layout, across: !layout.across, parts: layout.parts.map(turned) };

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}
type Size = Pick<Rect, 'width' | 'height'>;
/** The smallest a group gets, in pixels (editor.ts DEFAULT_EDITOR_MIN_DIMENSIONS). */
export const GROUP_MIN: Size = { width: 220, height: 70 };

/** A line between two parts of a branch, which can be dragged. */
export interface GroupLine {
  /** The branch it belongs to (the places of the parts that lead to it), and the part before it. */
  path: number[];
  after: number;
  /** Between parts beside each other: it stands upright. */
  across: boolean;
  /** Where the part after it starts, and how long the line is. */
  rect: Rect;
  /** The branch's parts along it, in pixels, and the smallest they get. */
  sizes: number[];
  mins: number[];
}

/** The smallest a layout gets with every group at its own smallest. */
function smallest(layout: Layout, min: Size): Size {
  if (typeof layout === 'number') return min;
  const parts = layout.parts.map((part) => smallest(part, min));
  const sum = (of: number[]) => of.reduce((all, n) => all + n, 0);
  const [widths, heights] = [parts.map((p) => p.width), parts.map((p) => p.height)];
  return layout.across
    ? { width: sum(widths), height: Math.max(...heights) }
    : { width: Math.max(...widths), height: sum(heights) };
}

/** The parts' sizes in `room`: by their shares, but none under its smallest while there is room for all. */
function sizesIn(room: number, shares: number[], mins: number[]): number[] {
  if (mins.reduce((all, n) => all + n, 0) >= room) return shares.map((s) => s * room);
  const small = new Set<number>();
  for (;;) {
    const left = shares.reduce((all, _, i) => (small.has(i) ? all - mins[i] : all), room);
    const of = shares.reduce((all, s, i) => (small.has(i) ? all : all + s), 0);
    const sizes = shares.map((s, i) => (small.has(i) ? mins[i] : (s / of) * left));
    const under = sizes.findIndex((size, i) => !small.has(i) && size < mins[i]);
    if (under < 0) return sizes;
    small.add(under);
  }
}

/** Where each group lies in `room`, and the lines between them. */
export function laidOut(
  layout: Layout,
  room: Rect,
  min: Size = GROUP_MIN,
): { groups: Map<number, Rect>; lines: GroupLine[] } {
  const groups = new Map<number, Rect>();
  const lines: GroupLine[] = [];
  const lay = (part: Layout, room: Rect, path: number[]) => {
    if (typeof part === 'number') return void groups.set(part, room);
    const { across } = part;
    const mins = part.parts.map((p) => smallest(p, min)[across ? 'width' : 'height']);
    const sizes = sizesIn(across ? room.width : room.height, part.shares, mins);
    let from = across ? room.x : room.y;
    part.parts.forEach((p, i) => {
      const its = across ? { ...room, x: from, width: sizes[i] } : { ...room, y: from, height: sizes[i] };
      if (i) lines.push({ path, after: i - 1, across, rect: its, sizes, mins });
      lay(p, its, [...path, i]);
      from += sizes[i];
    });
  };
  lay(layout, room, []);
  return { groups, lines };
}

/** The sizes after the line behind part `after` was dragged to `to`, from the start of its branch: the part beside it
 *  gives way first, then the ones behind that (splitview.ts resize). */
export function draggedTo({ sizes, mins, after }: Pick<GroupLine, 'sizes' | 'mins' | 'after'>, to: number): number[] {
  const now = [...sizes];
  const before = sizes.slice(0, after + 1).reduce((all, n) => all + n, 0);
  const grows = to > before;
  const giving = grows
    ? sizes.slice(after + 1).map((_, i) => after + 1 + i)
    : sizes.slice(0, after + 1).map((_, i) => after - i);
  let left = Math.abs(to - before);
  for (const i of giving) {
    const gives = Math.min(left, Math.max(0, now[i] - mins[i]));
    now[i] -= gives;
    now[grows ? after : after + 1] += gives;
    left -= gives;
  }
  return now;
}

/** A layout whose groups are numbered by their place, with these groups in it ({@link groupsOf} its order). */
export const filled = (layout: Layout, groups: number[]): Layout =>
  typeof layout === 'number' ? groups[layout] : { ...layout, parts: layout.parts.map((part) => filled(part, groups)) };

const halves = (across: boolean, ...parts: Layout[]): Branch => ({ across, parts, shares: evenly(parts.length) });
/** VS Code's ready-made layouts (editorActions.ts EditorLayout*Action), groups numbered from 0. */
export const ARRANGEMENTS = {
  single: 0,
  columns2: halves(true, 0, 1),
  columns3: halves(true, 0, 1, 2),
  rows2: halves(false, 0, 1),
  rows3: halves(false, 0, 1, 2),
  grid: halves(true, halves(false, 0, 1), halves(false, 2, 3)),
  rows2Right: halves(true, 0, halves(false, 1, 2)),
  columns2Bottom: halves(false, 0, halves(true, 1, 2)),
} satisfies Record<string, Layout>;
export type Arrangement = keyof typeof ARRANGEMENTS;

/** The group beside `of` at that side: of several the one that `of`'s middle lies at; null: none is there. */
export function neighbour(layout: Layout, of: number, side: Side): number | null {
  const all = laidOut(layout, { x: 0, y: 0, width: 1, height: 1 }, { width: 0, height: 0 }).groups;
  const own = all.get(of);
  if (!own) return null;
  const near = (a: number, b: number) => Math.abs(a - b) < 1e-6;
  const middle = isAcross(side) ? own.y + own.height / 2 : own.x + own.width / 2;
  for (const [group, place] of all) {
    const touches =
      side === 'left'
        ? near(place.x + place.width, own.x)
        : side === 'right'
          ? near(place.x, own.x + own.width)
          : side === 'up'
            ? near(place.y + place.height, own.y)
            : near(place.y, own.y + own.height);
    const [from, size] = isAcross(side) ? [place.y, place.height] : [place.x, place.width];
    if (group !== of && touches && middle >= from - 1e-6 && middle < from + size - 1e-6) return group;
  }
  return null;
}

/** A layout as it was saved, with the groups of `known` and no others; null: it can't be used. */
export function readLayout(saved: unknown, known: ReadonlySet<number>): Layout | null {
  const seen = new Set<number>();
  const read = (part: unknown): Layout | null => {
    if (typeof part === 'number') {
      if (!known.has(part) || seen.has(part)) return null;
      seen.add(part);
      return part;
    }
    if (typeof part !== 'object' || part === null) return null;
    const { across, parts, shares } = part as Partial<Branch>;
    if (typeof across !== 'boolean' || !Array.isArray(parts)) return null;
    const there = parts.flatMap((p, i) => {
      const layout = read(p);
      const share = Array.isArray(shares) ? Number(shares[i]) : NaN;
      return layout === null ? [] : [{ layout, share }];
    });
    if (!there.length) return null;
    const sum = there.reduce((all, { share }) => all + share, 0);
    const usable = there.every(({ share }) => share > 0 && Number.isFinite(share));
    return tidy({
      across,
      parts: there.map((t) => t.layout),
      shares: usable ? there.map((t) => t.share / sum) : evenly(there.length),
    });
  };
  const layout = read(saved);
  return layout !== null && seen.size === known.size ? layout : null;
}

/** Where a drop on a group goes, the pointer at `x`, `y` of its `room` (editorDropTarget.ts positionOverlay; measured live,
 *  1.150): at the outer 10 % to a new group at that side, left and right counting for a third of the top and bottom edge too;
 *  else into the group itself (null). A whole `group` dragged goes to the side from 30 % on, left and right. */
export function dropSide(room: Rect, x: number, y: number, group = false): Side | null {
  const across = (x - room.x) / room.width;
  const down = (y - room.y) / room.height;
  const edge = group ? 0.3 : 0.1;
  if (across > edge && across < 1 - edge && down > 0.1 && down < 0.9) return null;
  if (across < 1 / 3) return 'left';
  if (across > 2 / 3) return 'right';
  return down < 0.5 ? 'up' : 'down';
}

/** The half of `room` at that side; the whole of it without one. */
export function halfAt(room: Rect, side: Side | null): Rect {
  const { x, y, width, height } = room;
  switch (side) {
    case null:
      return room;
    case 'left':
    case 'right':
      return { x: side === 'left' ? x : x + width / 2, y, width: width / 2, height };
    case 'up':
    case 'down':
      return { x, y: side === 'up' ? y : y + height / 2, width, height: height / 2 };
  }
}
