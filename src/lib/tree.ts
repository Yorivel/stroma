/**
 * The trees (components/ModList.svelte, Tree.svelte): which rows show, which of them are in the page (both are
 * virtual, as VS Code's listView), and where a dragged mod lands. Pure functions, tested without a window
 * (tree.test.ts).
 */
import { bytes, nameLines, plural } from './format';
import { pageRuns, type PageGroup } from './pagegroups';
import { ruleInWords } from './rules';
import type {
  Contest,
  Entry,
  FileView,
  GameMod,
  LocatedFolder,
  ModConflicts,
  Part,
  Place,
  Arriving,
  ListPlace,
} from './types';

/** A row's height (list.css:34-39). */
export const ROW_HEIGHT = 22;
/** A table's row height (the Keyboard Shortcuts editor's: keybindingsEditor.ts), the mod list's. */
export const TABLE_ROW_HEIGHT = 24;
/** A mod's row with its picture in front. */
export const PICTURE_ROW_HEIGHT = 30;
/** Rows kept in the page above and below the view, so a quick scroll shows no gap. */
const OVERSCAN = 10;
/** Each tree level's indent, after the first level's own 8 px (abstractTree.ts:349, 444: workbench.tree.indent 8). */
export const INDENT = 8;
/** Letters typed within this long make one prefix to jump to (TypeNavigationController: listWidget.ts:517). */
const TYPE_AHEAD_MS = 800;

/** The rows in the page for a list of `count` rows scrolled to `scrollTop` in a view `viewHeight` high: those in view
 *  and {@link OVERSCAN} either side, `first` .. `last` (`last` not included). */
export function shownRange(
  scrollTop: number,
  viewHeight: number,
  count: number,
  rowHeight = ROW_HEIGHT,
): { first: number; last: number } {
  // (at most `count`: a list scrolled past, one of several in a scroller, would otherwise grow its spacer as it goes)
  const first = Math.min(count, Math.max(0, Math.floor(scrollTop / rowHeight) - OVERSCAN));
  const last = Math.min(count, Math.ceil((scrollTop + viewHeight) / rowHeight) + OVERSCAN);
  return { first, last: Math.max(first, last) };
}

/** Where to scroll so row `index` is in view, as little as needed (listView.ts reveal); `covered`: how much of the
 *  view's top a sticky row covers. */
export function revealTop(
  index: number,
  scrollTop: number,
  viewHeight: number,
  rowHeight = ROW_HEIGHT,
  covered = 0,
): number {
  return spanTop({ top: index * rowHeight, bottom: (index + 1) * rowHeight }, scrollTop, viewHeight, covered);
}

/** The same for what stands from `top` to `bottom`. */
function spanTop(
  { top, bottom }: { top: number; bottom: number },
  scrollTop: number,
  viewHeight: number,
  covered: number,
): number {
  if (top - covered < scrollTop) return Math.max(0, top - covered);
  return bottom > scrollTop + viewHeight ? bottom - viewHeight : scrollTop;
}

/** Rows that stand together, `first` .. `last` (`last` not included): from where to where, with the room around them. */
export interface Block {
  first: number;
  last: number;
  top: number;
  bottom: number;
}
/** Where the rows of a list in blocks stand (the mod list's: a separator with its mods). */
export interface Layout {
  /** Each row's top. */
  tops: number[];
  /** Each row's own height. */
  heights: number[];
  blocks: Block[];
  height: number;
  /** The room in a block above its first row and below its last. */
  pad: number;
}

/** Lays rows of these `heights` out in the blocks that begin at `starts`, `gap` between two of them. */
export function layOut(starts: number[], heights: number[], { pad, gap }: { pad: number; gap: number }): Layout {
  const tops: number[] = [];
  const blocks: Block[] = [];
  let height = 0;
  starts.forEach((first, n) => {
    const last = starts[n + 1] ?? heights.length;
    const top = n ? height + gap : 0;
    height = top + pad;
    for (let i = first; i < last; i++) {
      tops.push(height);
      height += heights[i];
    }
    height += pad;
    blocks.push({ first, last, top, bottom: height });
  });
  return { tops, heights, blocks, height, pad };
}

/** Where the tiles of a grid in blocks stand (the mod list's, #157): each row's place from the left as well. */
export interface TileLayout extends Layout {
  lefts: number[];
  widths: number[];
  /** How many tiles stand side by side. */
  columns: number;
}

/** The room between two tiles, and between a separator and its tiles. */
const TILE_GAP = 8;
const TILE_PAD = 4;
/** The least a tile is wide, and what stands under its 16:9 picture: the name, and a line of the rest. */
const TILE_WIDTH = 156;
export const TILE_CAPTION = 48;

/**
 * {@link layOut} for a grid `width` wide, which begins `left` from the edge: rows that are no tile (`isTile`: separators) go
 * across it, the tiles after them fill lines from left to right.
 */
export function layOutTiles(
  starts: number[],
  isTile: boolean[],
  { left, width, pad, gap }: { left: number; width: number; pad: number; gap: number },
): TileLayout {
  const columns = Math.max(1, Math.floor((width + TILE_GAP) / (TILE_WIDTH + TILE_GAP)));
  const tile = Math.max(0, (width - (columns - 1) * TILE_GAP) / columns);
  const tall = Math.round((tile * 9) / 16) + TILE_CAPTION;
  const out: TileLayout = { tops: [], heights: [], lefts: [], widths: [], blocks: [], height: 0, pad, columns };
  starts.forEach((first, n) => {
    const last = starts[n + 1] ?? isTile.length;
    const top = n ? out.height + gap : 0;
    let y = top + pad;
    let column = 0;
    for (let i = first; i < last; i++) {
      if (isTile[i] && column === columns) [y, column] = [y + tall + TILE_GAP, 0];
      out.tops.push(y);
      out.heights.push(isTile[i] ? tall : TABLE_ROW_HEIGHT);
      out.lefts.push(isTile[i] ? left + column * (tile + TILE_GAP) : left);
      out.widths.push(isTile[i] ? tile : width);
      if (isTile[i]) column++;
      else y += TABLE_ROW_HEIGHT + (isTile[i + 1] && i + 1 < last ? TILE_PAD : 0);
    }
    out.height = y + (column ? tall + TILE_PAD : 0) + pad;
    out.blocks.push({ first, last, top, bottom: out.height });
  });
  return out;
}

/** The row of the line `by` lines from row `at`'s that is at `x`, or the last one of it; at the grid's edge `at` itself. */
export function lineStep({ tops, lefts }: TileLayout, at: number, by: -1 | 1, x: number): number {
  const line = by > 0 ? tops.findIndex((top) => top > tops[at]) : tops.findLastIndex((top) => top < tops[at]);
  if (line < 0) return at;
  let to = tops.indexOf(tops[line]);
  while (tops[to + 1] === tops[to] && lefts[to + 1] <= x) to++;
  return to;
}
/** The same, as many lines on as `height` shows (Page Up and Page Down). */
export function pageStep(layout: TileLayout, at: number, by: -1 | 1, x: number, height: number): number {
  let to = at;
  for (let next; (next = lineStep(layout, to, by, x)) !== to; to = next) {
    const far = Math.abs(layout.tops[next] - layout.tops[at]);
    if (to !== at && far + layout.heights[next] > height) break;
  }
  return to;
}
/** The row at `x`, `y`, also in the room beside it (-1: `y` is above all). */
export function tileAt(layout: TileLayout, x: number, y: number): number {
  let i = rowAt(layout, y);
  while (i > 0 && layout.tops[i - 1] === layout.tops[i] && layout.lefts[i] > x) i--;
  return i;
}

/** The last of `count` whose `top` is at `y` or above it (-1: none). */
function lastAt(count: number, y: number, top: (i: number) => number): number {
  let [low, high] = [0, count];
  while (low < high) {
    const middle = (low + high) >> 1;
    if (top(middle) <= y) low = middle + 1;
    else high = middle;
  }
  return low - 1;
}
/** The row at `y`, or the last one above it (-1: `y` is above all). */
export const rowAt = ({ tops }: Layout, y: number): number => lastAt(tops.length, y, (i) => tops[i]);
/** The block at `y`, or the last one above it. */
export const blockAt = ({ blocks }: Layout, y: number): Block | undefined =>
  blocks[lastAt(blocks.length, y, (i) => blocks[i].top)];

/** {@link shownRange} for rows laid out in blocks. */
export function shownIn(
  layout: Layout,
  scrollTop: number,
  viewHeight: number,
  overscan = OVERSCAN,
): { first: number; last: number } {
  const count = layout.tops.length;
  const first = Math.min(count, Math.max(0, rowAt(layout, scrollTop) - overscan));
  const last = Math.min(count, rowAt(layout, scrollTop + viewHeight) + 1 + overscan);
  return { first, last: Math.max(first, last) };
}

/** {@link revealTop} for rows laid out in blocks: the first and the last of one with the block's edge. */
export function revealIn(layout: Layout, index: number, scrollTop: number, viewHeight: number, covered = 0): number {
  const at = layout.tops[index];
  const block = blockAt(layout, at)!;
  const top = index === block.first ? block.top : at;
  const bottom = index === block.last - 1 ? block.bottom : at + layout.heights[index];
  return spanTop({ top, bottom }, scrollTop, viewHeight, covered);
}

/** Where to scroll so row `index`, which the user came to from elsewhere, is in the middle with what is around it; it stays
 *  where it is when it shows already (the Explorer's reveal: explorerView.ts selectResource, 0.5). */
export function centredTop(index: number, scrollTop: number, viewHeight: number, rowHeight = ROW_HEIGHT): number {
  if (revealTop(index, scrollTop, viewHeight, rowHeight) === scrollTop) return scrollTop;
  return Math.max(0, index * rowHeight - (viewHeight - rowHeight) / 2);
}

/** Type to jump (TypeNavigationController): letters typed within {@link TYPE_AHEAD_MS} make a prefix. */
export class TypeAhead {
  private typed = '';
  private typedAt = 0;

  /** The row to jump to after `letter`, from the focused row `from` (-1: none): the next whose label starts with what
   *  was typed (one letter: after the focused row, so pressing it again moves on); -1 when none does. */
  find(letter: string, from: number, labels: string[], now = performance.now()): number {
    this.typed = now - this.typedAt < TYPE_AHEAD_MS ? this.typed + letter.toLowerCase() : letter.toLowerCase();
    this.typedAt = now;
    const n = labels.length;
    for (let k = 0; k < n; k++) {
      const i = (Math.max(from, 0) + (this.typed.length === 1 ? 1 : 0) + k) % n;
      if (labels[i].toLowerCase().startsWith(this.typed)) return i;
    }
    return -1;
  }
}

/** A row of a read-only tree (components/Tree.svelte). */
export interface TreeRow {
  key: string;
  /** How deep it is: 0 at the top. */
  depth: number;
  label: string;
  /** Its codicon, and whether it says that a mod wins or loses, in the mod list's colours. */
  icon?: string;
  as?: 'wins' | 'loses';
  /** Dimmer text after the label. */
  description?: string;
  /** A count at its end. */
  badge?: number;
  /** Dimmer text at its end. */
  aside?: string;
  /** In a narrow list the text at the end gives way first, then the label and the description alike. */
  asideYields?: boolean;
  /** What it names isn't there. */
  missing?: boolean;
  /** Its tooltip, when not its label. */
  title?: string;
  /** Dimmed (a file kept from the game). */
  dim?: boolean;
  /** A button at its end, shown while the pointer is on the row (`always`: the whole time): an icon, or its `text`. */
  action?: { icon?: string; text?: boolean; label: string; always?: boolean };
  /** Its checkbox (`mixed`: some of what is in it); `none`: only the checkbox's room. */
  check?: 'on' | 'off' | 'mixed' | 'none';
  /** What is wrong with it (`warning`, `error`), or what the user did to it, at its end in its colour as Git's in VS Code's Explorer; a folder with such files in it
   *  has a dot. */
  mark?: { letter: string; kind: 'edited' | 'new' | 'warning' | 'error'; title: string };
  /** A word in a badge after its label. */
  tag?: string;
  foldable: boolean;
}

/** A row of the Conflicts tree: a mod (with a count), its Winning or Losing group (with a count), or one of the group's
 *  files (its folder after the name, its other mods at the end: "over A, B" or "to C"). */
export interface ConflictRow extends TreeRow {
  /** The mod it belongs to. */
  mod: string;
  /** A file's whole path. */
  path?: string;
  /** The path the game gets the file at, when that is another mod's (it finds files by name): the row's own isn't in the
   *  game's folder. */
  shownAt?: string;
  /** The mods the file is shared with. */
  others?: string[];
  /** A file its mod loses, to the first of them. */
  loses?: boolean;
  /** The mod that wins the file, where the mod list's order says who does (no rule). */
  losesTo?: string;
  /** Losing inside an archive that loads with a plugin: that plugin, and the one it has to load after to win. */
  loadAfter?: { own: string; winner: string; cannot?: string };
  /** A file outside archives that all of them have at this path: they can be compared, and a rule can name it. */
  onePath?: boolean;
  /** Of a merged file: a rule changes nothing there. */
  merged?: boolean;
  /** A file's conflict, to ignore (#84): the path that names it (its own, or the one inside its archive), the mods it
   *  is with, and whether it is ignored with all of them. None for files the archive doesn't name. */
  conflict?: { file: string; others: string[]; ignored: boolean };
}

/** Whether any conflict is ignored (#84). */
export const anyIgnored = (mods: ModConflicts[]): boolean =>
  mods.some((m) => [...m.wins, ...m.loses].some((c) => c.ignored?.length));

/** The first mod that loses a file only because it stands further up the list than the winner: no rule, no merging, no
 *  plugin and not the game's own output decides it. */
export function losesByOrder(mods: ModConflicts[], output: string): string | undefined {
  const byOrder = ({ decided, merged, mods: [winner] }: Contest) =>
    !merged && (!decided || decided.by === 'list') && winner !== output;
  return mods.find((m) => m.name !== output && m.loses.some(byOrder))?.name;
}

/** The conflicts without the ignored ones (#84): a file ignored with some of its mods stays for the others, and a mod
 *  with none left goes. */
export function withoutIgnored(mods: ModConflicts[]): ModConflicts[] {
  if (!anyIgnored(mods)) return mods;
  const kept = (contests: Contest[]) =>
    contests.flatMap((c) => {
      if (!c.ignored?.length) return [c];
      const left = c.mods.filter((name) => !c.ignored?.includes(name));
      return left.length ? [{ ...c, mods: left, ignored: [] }] : [];
    });
  return mods
    .map((m) => ({ ...m, wins: kept(m.wins), loses: kept(m.loses) }))
    .filter((m) => m.wins.length || m.loses.length);
}

/** How many files `contests` are about. */
export function fileCount(contests: Contest[]): number {
  // (a merged file can be contested with several mods, each over other places in it)
  const merged = new Set(contests.filter((c) => c.values).map((c) => (c.gameFile ?? c.path).toLowerCase()));
  return contests.reduce((n, c) => n + (c.values ? 0 : (c.inside?.files ?? 1)), merged.size);
}

/** For the tooltip of a file that loses where the order of the list or of the archives doesn't say it: what does. */
function whyItLoses({ mods, decided }: Contest): string {
  if (!decided) return '';
  if (decided.by === 'loose')
    return `\n${mods[0]} has it outside an archive, and the game takes that before any archive's`;
  if (decided.by === 'merging')
    return decided.first
      ? `\n${mods[0]} is merged first there, and what it changes stays`
      : `\nThat is so in whatever order the two mods are`;
  if (decided.by === 'rule') return `\nBy your rule: ${ruleInWords(decided.rule)}`;
  if (decided.by === 'list') return `\n${mods[0]} is further down the mod list`;
  if (decided.by === 'there') return "\nIt is in the game's own folder, where the mod list doesn't decide";
  const { own, winner, cannot } = decided;
  return `\n${winner} loads after ${own}${cannot ? `, which can't be changed: ${cannot}` : ''}`;
}

/** For the tooltip of a file that is the same one to the game as others at other paths: where the others have theirs. */
const whereElse = ({ elsewhere = [], gameFile }: Contest): string =>
  elsewhere.length
    ? `\n${gameFile ? 'Both are for this file' : 'The game finds it by its name, whatever folder it is in'}:\n${nameLines(
        elsewhere.map(([mod, path]) => `${mod}: ${path}`),
        'file',
      )}`
    : '';

/** The row of a file mod `mod` shares, as it wins or loses it, under the row `under`. */
export function contestRow(
  mod: string,
  f: Contest,
  loses: boolean,
  under: string,
  depth: number,
  word: string,
): ConflictRow {
  const archive = baseName(f.path);
  const unnamed = f.inside && f.inside.name === null;
  const path = f.inside?.name ?? f.gameFile ?? f.path;
  const cut = path.lastIndexOf('\\');
  const ignored = f.mods.every((name) => f.ignored?.includes(name));
  return {
    key: `${under}/${f.path}/${f.inside?.name ?? ''}/${unnamed ? f.mods.join('/') : ''}${f.gameFile ? `/${f.gameFile}` : ''}${f.elsewhere ? '/by name' : ''}${f.values ? `/${f.mods.join('/')}/${f.elsewhere?.[0][1]}/${f.decided?.by}${f.decided?.by === 'merging' && f.decided.first ? ' first' : ''}` : ''}`,
    depth,
    label: unnamed ? `${f.inside?.files} ${f.inside?.files === 1 ? 'file' : 'files'}` : path.slice(cut + 1),
    description: unnamed ? `inside ${archive}` : cut > 0 ? path.slice(0, cut) : undefined,
    badge: f.values?.length,
    aside: `${word} ${f.mods.join(', ')}`,
    mod,
    path: f.path,
    shownAt: loses && !f.gameFile ? f.elsewhere?.[0][1] : undefined,
    onePath: !f.inside && !f.elsewhere,
    merged: !!f.merged,
    others: f.mods,
    loses,
    losesTo: loses && byOrder(f) ? f.mods[0] : undefined,
    loadAfter: f.decided?.by === 'plugins' ? f.decided : undefined,
    conflict: unnamed
      ? undefined
      : { file: f.elsewhere && !f.gameFile ? path.slice(cut + 1) : path, others: f.mods, ignored },
    dim: ignored,
    title: unnamed
      ? `${f.path}\nThe archive doesn't say what its files are called`
      : f.inside
        ? `${path}\ninside ${f.path}${whyItLoses(f)}`
        : path + (f.gameFile ? `\nfrom ${f.path}` : '') + whereElse(f) + whatIsLeft(f, loses) + whyItLoses(f),
    foldable: !!f.values,
  };
}

/** Whether the mod list's order says who wins it. */
export const byOrder = ({ inside, decided }: Contest): boolean =>
  inside ? decided?.by === 'list' : !['rule', 'merging', 'there'].includes(decided?.by ?? '');

const whatIsLeft = ({ values, merged, used, mods }: Contest, loses: boolean): string =>
  values
    ? `\nIt is merged from both mods. ${values.length === 1 ? 'One place' : `${values.length} places`} in it can't have what both say` +
      (used
        ? `\n${plural(used, 'other change')} ${loses ? 'of this mod' : `of '${mods[0]}'`} to it ${used === 1 ? 'is' : 'are'} used`
        : '')
    : merged
      ? "\nOne of the mods' copies can't be read, so they can't be merged"
      : '';

/** The rows under a merged file's: each place in it that only one of the mods can have, and what the game gets. `loser`: the
 *  mod that says otherwise, where it isn't the row's (or the one the row's wins over). */
function valueRows(row: ConflictRow, { values = [], mods }: Contest, loses: boolean, loser?: string): ConflictRow[] {
  return values.map(({ at, gets, instead }, i) => ({
    ...row,
    key: `${row.key}#${i}`,
    depth: row.depth + 1,
    label: at || 'The whole file',
    description: loses ? `${gets}, not ${instead}` : `${gets} instead of ${instead}`,
    badge: undefined,
    aside: undefined,
    title: `${at}\nThe game gets: ${gets}\n${loses ? 'This mod' : (loser ?? mods[0])} has: ${instead}`,
    foldable: false,
  }));
}

/** A file's row and, unless it is folded, those under it. */
export const withValues = (
  row: ConflictRow,
  f: Contest,
  loses: boolean,
  folded: Record<string, boolean>,
  loser?: string,
) => (f.values && !folded[row.key] ? [row, ...valueRows(row, f, loses, loser)] : [row]);

/** The Conflicts tree's rows: each mod (all its shared files), its Winning and Losing groups (those it has), their
 *  files; under a key in `folded`, nothing. */
export function conflictRows(mods: ModConflicts[], folded: Record<string, boolean>): ConflictRow[] {
  const out: ConflictRow[] = [];
  for (const m of mods) {
    const key = `m:${m.name}`;
    out.push({
      key,
      depth: 0,
      label: m.name,
      badge: fileCount(m.wins) + fileCount(m.loses),
      mod: m.name,
      foldable: true,
    });
    if (folded[key]) continue;
    const groups: [string, Contest[], string][] = [
      ['Winning', m.wins, 'over'],
      ['Losing', m.loses, 'to'],
    ];
    for (const [label, files, word] of groups) {
      if (!files.length) continue;
      const group = `${key}/${label}`;
      out.push({ key: group, depth: 1, label, badge: fileCount(files), mod: m.name, foldable: true });
      if (folded[group]) continue;
      const loses = label === 'Losing';
      for (const f of files) out.push(...withValues(contestRow(m.name, f, loses, group, 2, word), f, loses, folded));
    }
  }
  return out;
}

/** A mod's conflicts without its own row: the mod window's Conflicts tab. */
export const ownConflictRows = (mod: ModConflicts, folded: Record<string, boolean>): ConflictRow[] =>
  conflictRows([mod], folded)
    .slice(1)
    .map((row) => ({ ...row, depth: row.depth - 1 }));

/** A row of a mod's files (the mod window's Files tab). */
export interface FileRow extends TreeRow {
  file: FileView;
}

/** A path's last name (`a\b\c`: `c`). */
export const baseName = (path: string): string => path.slice(path.lastIndexOf('\\') + 1);
/** The folder a path is in (`a\b\c`: `a\b`; none: ''). */
export const folderOf = (path: string): string => path.slice(0, Math.max(0, path.lastIndexOf('\\')));

/** What a hidden file's name ends in (vfs: name.rs; the other is what mods hidden elsewhere come with). */
const HIDDEN = /\.(stromahidden|mohidden)$/i;
/** A path as the game would see it. */
export const shownPath = (path: string): string =>
  path
    .split('\\')
    .map((name) => name.replace(HIDDEN, ''))
    .join('\\');

/** Whether `path` is `at`, or in that folder. */
export const isAt = (path: string, at: string): boolean =>
  `${path}\\`.toLowerCase().startsWith(`${at}\\`.toLowerCase());
/** Where `path` is once `from` (it, or a folder it is in) is called `to`. */
export const movedPath = (path: string, from: string, to: string): string =>
  isAt(path, from) ? to + path.slice(from.length) : path;
/** A path of `name` in `folder` ('': at the top). */
export const pathIn = (folder: string, name: string): string => (folder ? `${folder}\\${name}` : name);

/** VS Code's letters for a file's change (its Git extension's decorations). */
const MARKS = {
  edited: { letter: 'M', kind: 'edited', title: 'Changed by you' },
  new: { letter: 'A', kind: 'new', title: 'Added by you' },
  moved: { letter: 'R', kind: 'new', title: 'Moved or renamed by you' },
} as const;

/** A mod's files as a tree: a folder's folders first, then its files; under a key in `folded`, nothing. What is hidden
 *  from the game is dimmed, with all in it. `over`: the mods a file of Game Output wins over, by its path in lower case.
 *  `hides`: each has its eye. */
export function fileRows(
  files: FileView[],
  folded: Record<string, boolean>,
  hides: boolean,
  over: Map<string, string[]> = new Map(),
): FileRow[] {
  const inside = new Map<string, FileView[]>();
  for (const f of files) {
    const parent = folderOf(f.path);
    const list = inside.get(parent);
    if (list) list.push(f);
    else inside.set(parent, [f]);
  }
  /** The folders with files the user changed. */
  const changed = new Set<string>();
  for (const f of files) if (f.change) for (let at = folderOf(f.path); at; at = folderOf(at)) changed.add(at);
  const out: FileRow[] = [];
  const keys = new Set<string>();
  const add = (parent: string, depth: number, dim: boolean) => {
    const list = inside.get(parent) ?? [];
    for (const f of [...list.filter((x) => x.dir), ...list.filter((x) => !x.dir)]) {
      const path = shownPath(f.path);
      // (the same row hidden or not; a file next to a hidden one of its name has its own)
      const key = keys.has(path) ? f.path : path;
      keys.add(key);
      const beats = over.get(f.path.toLowerCase());
      out.push({
        key,
        depth,
        label: baseName(path),
        icon: f.dir ? undefined : 'file',
        description: beats && `over ${beats.join(', ')}`,
        aside: f.hidden ? 'hidden from the game' : f.dir ? undefined : bytes(f.size),
        title: f.change ? `${path} • ${MARKS[f.change].title}` : path,
        mark: f.change
          ? MARKS[f.change]
          : changed.has(f.path)
            ? { letter: '•', kind: 'edited', title: 'Contains files changed by you' }
            : undefined,
        dim: dim || f.hidden,
        // (in a hidden folder everything is hidden with it)
        action:
          hides && (f.hidden || !dim)
            ? f.hidden
              ? { icon: 'eye-closed', label: 'Show to the Game', always: true }
              : { icon: 'eye', label: 'Hide from the Game' }
            : undefined,
        foldable: f.dir,
        file: f,
      });
      if (f.dir && !folded[key]) add(f.path, depth + 1, dim || f.hidden);
    }
  };
  add('', 0, false);
  return out;
}

/** A row of the Explorer view: a folder. */
export interface LocationRow extends TreeRow {
  location: LocatedFolder;
}

/** Each kind of folder's icon. */
const PLACE_ICONS: Record<Place['kind'], string> = {
  library: 'library',
  game: 'game',
  gameFolder: 'device-desktop',
  mods: 'folder',
  profiles: 'folder',
  profile: 'layers',
  downloads: 'cloud-download',
  output: 'output',
  generated: 'gear',
  found: 'archive',
  replaced: 'archive',
  settings: 'settings-gear',
  logs: 'output',
  program: 'folder',
};

/** A folder's row key: what it is and whose. */
export const placeKey = (p: Place): string =>
  [p.kind, 'library' in p ? p.library : 'game' in p ? p.game : '', 'name' in p ? p.name : ''].join('|');

/**
 * The Explorer view's rows; under a folded one, nothing. `folded` has what the user folded or unfolded; a row it
 * doesn't know starts folded when it is a game other than `openGame`, or a game's Profiles. Answers with every row that
 * folds and whether it is folded now, too. A folder elsewhere than in its parent shows where.
 */
export function locationRows(
  locations: LocatedFolder[],
  folded: Record<string, boolean>,
  openGame: string,
  title: (location: LocatedFolder) => string,
): { rows: LocationRow[]; folded: Record<string, boolean>; foldable: string[] } {
  const rows: LocationRow[] = [];
  const state: Record<string, boolean> = { ...folded };
  const foldable: string[] = [];
  const add = (location: LocatedFolder, depth: number, parent: LocatedFolder | null, hidden: boolean) => {
    const { place, path } = location;
    const key = placeKey(place);
    const folds = location.children.length > 0;
    if (folds) {
      foldable.push(key);
      state[key] ??= place.kind === 'profiles' || (place.kind === 'game' && place.game !== openGame);
    }
    const inside = !parent?.path || !path || path.toLowerCase().startsWith(`${parent.path.toLowerCase()}\\`);
    if (!hidden)
      rows.push({
        key,
        depth,
        label: location.name,
        icon: PLACE_ICONS[place.kind],
        description: inside ? undefined : path,
        badge: location.count ?? undefined,
        missing: location.missing,
        title: title(location),
        foldable: folds,
        location,
      });
    for (const child of location.children) add(child, depth + 1, location, hidden || state[key]);
  };
  for (const location of locations) add(location, 0, null, false);
  return { rows, folded: state, foldable };
}

/** A row of the mod list: an entry, where it shows. */
export interface Row {
  entry: Entry;
  /** Tells rows apart (see {@link keyOf}). */
  key: string;
  /** Its position in the load order. */
  index: number;
  /** 0 for separators and mods above the first one, 1 for mods in a group. */
  depth: number;
  /** For a separator: the mods under it that show (folded or not). */
  group: Entry[];
  /** For a separator: how many more are under it, hidden as they are off. */
  hidden?: number;
  /** For a mod's module or variant (a row under the mod; `entry` is the mod's): which part. */
  part?: Part;
  /** For the row over a page's files next to each other (lib/pagegroups.ts): the group; `entry` has only its name. */
  page?: PageGroup & { folded: boolean };
  /** For one of those files, or a part of it: what it is called there. */
  label?: string;
  /** For a mod on its way, which isn't in the load order yet (`entry` has its name only). */
  arriving?: Arriving;
}

/** An entry with nothing known, for the rows that aren't in the load order. */
export const NO_ENTRY: Entry = {
  name: '',
  isSeparator: false,
  enabled: true,
  priority: null,
  version: null,
  missing: false,
  parts: null,
};

/** What the core calls the files the game and its mods wrote, as if they were a mod after all others. */
export const OUTPUT = 'Game Output';
/** The heading over the mods in the game's own folder, which are no part of the load order; its row's key; and what it is
 *  called among the folded separators (no separator of the user's is). */
export const IN_GAME: Entry = { ...NO_ENTRY, name: "In the Game's Folder", isSeparator: true };
export const IN_GAME_KEY = 'g:';
export const IN_GAME_FOLD = ':game';

/** The mods in the game's own folder as entries of the list. */
export const thereEntries = (there: GameMod[] = []): Entry[] =>
  there.map((mod) => ({
    ...NO_ENTRY,
    ...{ name: mod.name, enabled: mod.enabled, author: mod.author, installed: mod.installed, there: mod },
  }));

/** Their rows, above the load order's as all of its mods win over them. `matches` and `compare` as for {@link buildRows}. */
export function thereRows(
  there: Entry[],
  isFolded: boolean,
  matches: ((entry: Entry) => boolean) | null,
  compare: ((a: Entry, b: Entry) => number) | null,
  hides?: (entry: Entry) => boolean,
): Row[] {
  if (!there.length) return [];
  const rows = buildRows([IN_GAME, ...there], { [IN_GAME.name]: isFolded }, matches, {}, compare, hides);
  return rows.map((row) => ({ ...row, index: -1, key: row.entry === IN_GAME ? IN_GAME_KEY : row.key }));
}

/** A row's key: separators and mods may share a name (the core keeps each kind's names unique). */
export const keyOf = (e: Entry): string => (e.isSeparator ? 's:' : 'm:') + e.name;

/** A part row's key: its mod's name and its folder. */
const partKey = (mod: string, folder: string): string => `p:${mod}/${folder}`;

/** The separator a mod sits under, if any. */
export function groupOf(entries: Entry[], name: string): string | null {
  let group: string | null = null;
  for (const e of entries) {
    if (e.isSeparator) group = e.name;
    else if (e.name === name) return group;
  }
  return null;
}

/**
 * The rows to show. Separators carry their group's (visible) mods; mods in a folded group are left out; with
 * `matches` (a filter: "show only matches"), so are mods it doesn't take and groups it leaves empty. A mod with parts
 * that is `open` has its modules or variants under it. With `compare`, the mods of each group are sorted by it (the
 * separators stay in their order). The mods it `hides` are only counted, and their separator stays.
 */
export function buildRows(
  entries: Entry[],
  folded: Record<string, boolean>,
  matches: ((entry: Entry) => boolean) | null,
  open: Record<string, boolean> = {},
  compare: ((a: Entry, b: Entry) => number) | null = null,
  hides: (entry: Entry) => boolean = () => false,
): Row[] {
  const groups: { head: Row | null; mods: Row[] }[] = [{ head: null, mods: [] }];
  entries.forEach((entry, index) => {
    const row: Row = { entry, key: keyOf(entry), index, depth: 0, group: [] };
    if (entry.isSeparator) return void groups.push({ head: row, mods: [] });
    if (matches && !matches(entry)) return;
    const { head, mods } = groups[groups.length - 1];
    if (hides(entry)) return void (head && (head.hidden = (head.hidden ?? 0) + 1));
    if (head) {
      row.depth = 1;
      head.group.push(entry);
    }
    mods.push(row);
  });
  return groups.flatMap(({ head, mods }) => {
    if (matches && !mods.length) return [];
    if (head && folded[head.entry.name]) return [head];
    if (compare) mods.sort((a, b) => compare(a.entry, b.entry));
    const rows = mods.flatMap((row) => {
      const parts = open[row.entry.name] ? (row.entry.parts?.list ?? []) : [];
      return [
        row,
        ...parts.map((part) => ({ ...row, key: partKey(row.entry.name, part.folder), depth: row.depth + 1, part })),
      ];
    });
    return head ? [head, ...rows] : rows;
  });
}

/** Where a separator's group ends in the load order: the next separator, or the list's end (no separator: the mods
 *  above the first one). */
export function groupEnd(entries: Entry[], separator: string | null): number {
  const at = separator === null ? -1 : entries.findIndex((e) => e.isSeparator && e.name === separator);
  const next = entries.findIndex((e, i) => i > at && e.isSeparator);
  return next < 0 ? entries.length : next;
}

/** Where in the load order `place` is now: above the entry that was below it, or, with that one gone, at its group's end
 *  (load_order.rs put_at). */
export function indexAt(entries: Entry[], { above, group }: ListPlace): number {
  if (!above) return entries.length;
  const at = entries.findIndex((e) => e.isSeparator === above.separator && e.name === above.name);
  if (at >= 0) return at;
  return entries.some((e) => e.isSeparator && e.name === group) ? groupEnd(entries, group) : entries.length;
}

/** The entries that are new in `after`, moved there or switched on or off: what an undo changed. Moved are the fewest
 *  that explain the new order: all but the longest run of entries still in their old order (mods picked apart and
 *  dragged together go back to places apart). Of two blocks as long, the one now above. */
export function changedBetween(before: Entry[], after: Entry[]): Entry[] {
  const was = new Map(before.map((e, at) => [keyOf(e), { at, enabled: e.enabled }]));
  const other = after.filter((e) => was.get(keyOf(e))?.enabled !== e.enabled || !was.has(keyOf(e)));
  if (other.length) return other;
  const old = after.map((e) => was.get(keyOf(e))!.at);
  // (patience sorting: `ends[n]` is where the best run of n + 1 ends, `previous` the entry before each in its run)
  const ends: number[] = [];
  const previous: (number | undefined)[] = [];
  for (const [i, at] of old.entries()) {
    let [low, high] = [0, ends.length];
    while (low < high) {
      const middle = (low + high) >> 1;
      if (old[ends[middle]] < at) low = middle + 1;
      else high = middle;
    }
    previous[i] = ends[low - 1];
    ends[low] = i;
  }
  const kept = new Set<number>();
  for (let i = ends.at(-1); i !== undefined; i = previous[i]) kept.add(i);
  return after.filter((_, i) => !kept.has(i));
}

/** The place at `to` in the load order, by its neighbours. */
export const placeAt = (entries: Entry[], to: number): ListPlace => ({
  above: entries[to] ? entryRef(entries[to]) : null,
  group: entries.slice(0, to).findLast((e) => e.isSeparator)?.name ?? null,
});

/** The rows with the mods on their way in between, each where it will be; those for a folded group don't show. */
export function withArriving(
  rows: Row[],
  entries: Entry[],
  folded: Record<string, boolean>,
  arriving: Arriving[],
): Row[] {
  const out = [...rows];
  for (const one of arriving) {
    const to = indexAt(entries, one.place);
    const { group } = placeAt(entries, to);
    if (group !== null && folded[group]) continue;
    const next = out.findIndex((r) => r.index >= to);
    out.splice(next < 0 ? out.length : next, 0, {
      entry: { ...NO_ENTRY, name: one.name },
      key: `a:${one.key}`,
      index: -1,
      // (between two files of a group: one of its rows)
      depth: out[next]?.label !== undefined ? out[next].depth : group === null ? 0 : 1,
      group: [],
      arriving: one,
    });
  }
  return out;
}

/** The rows that begin a block of the mod list: each separator, with its mods; those that are in no separator's group; and
 *  Game Output (`alone`: its key), which is nobody's. */
export function blockStarts(rows: Row[], alone: string): number[] {
  let grouped = false;
  return rows.flatMap((row, i) => {
    const starts = i === 0 || row.entry.isSeparator || row.key === alone || (grouped && row.depth === 0);
    if (starts) grouped = row.entry.isSeparator;
    return starts ? [i] : [];
  });
}

/** An entry as the core finds it (load_order.rs EntryRef): by what it is, never by its place, which may have changed. */
export const entryRef = (entry: Entry) => ({ name: entry.name, separator: entry.isSeparator });

/**
 * The edge of row `i` where a drag to `to` draws its line: an "after" on one row is drawn as a "before" on the next
 * (listView.ts:1478-1485). A place the rows don't show (in a folded group, the end past one) is "after" the last row
 * before it. Game Output's row (`index` -1) is no place in the order: the list's end is above it.
 */
export function landingEdge(
  rows: { index: number; part?: unknown; page?: unknown }[],
  i: number,
  to: number,
): 'before' | 'after' | null {
  const row = rows[i];
  if (to < 0 || row.index < 0) return null;
  // (a page's group begins with its row, not with its first file)
  if (to === row.index) return row.part || (rows[i - 1]?.page && rows[i - 1].index === to) ? null : 'before';
  let next = rows[i + 1];
  for (let n = i + 2; next && next.index < 0; n++) next = rows[n];
  return row.index < to && (!next || next.index > to) ? 'after' : null;
}

/** Where a row dragged in a tree lands: before or after the row `key`, or into it ('': the whole tree). */
export interface TreeLanding {
  key: string;
  edge: 'before' | 'after' | 'into';
}

/** Where a drag would land: a position in the load order, in words too. */
export interface Landing {
  to: number;
  /** The row it goes into (dropped on its middle): a separator, at the top of its group, or a page's group, at its end. */
  into: string | null;
  says: string;
}

/**
 * Where what is dragged lands with the pointer over row `i` of the list in its load order, by which quarter of the row
 * it is in (`fraction`: 0 at its top, 1 at its bottom; listView.ts getTargetSector); past the last row (`i` -1) it is as
 * under that one. The middle half of a separator puts mods at the top of its group. Else it goes right below what is
 * above the line: what a filter or a folded group hides there comes after it, so that one line is one place. `groups`:
 * separators are among what is dragged. They take their mods along, so they land only at a group's edge
 * (load_order.rs move_entries), or they would take over the mods below them. `joins`: the page all of it is from, whose
 * group takes it in with its middle.
 */
export function landingAt(
  entries: Entry[],
  rows: Row[],
  i: number,
  fraction: number,
  { folded, groups, joins = null }: { folded: Record<string, boolean>; groups: boolean; joins?: number | null },
): Landing {
  const real = rows.filter((r) => r.index >= 0);
  if (!real.length) return { to: entries.length, into: null, says: 'at the end' };
  // (a mod on its way, or Game Output, is right under the row before it; the mods in the game's folder are above all)
  const row = rows[i]?.index >= 0 ? rows[i] : null;
  const near = row ?? rows.slice(0, i + 1).findLast((r) => r.index >= 0);
  if (i >= 0 && !near) return { to: real[0].index, into: null, says: `above ${real[0].entry.name}` };
  const at = near ? real.indexOf(near) : real.length - 1;
  const { entry, index, part, page } = real[at];
  const quarter = row ? Math.min(3, Math.max(0, Math.floor(fraction * 4))) : 3;
  if (row && entry.isSeparator && !groups && (quarter === 1 || quarter === 2))
    return { to: index + 1, into: real[at].key, says: `into ${entry.name}` };
  if (row && page && page.id === joins && (quarter === 1 || quarter === 2))
    return { to: page.end, into: page.key, says: `into ${page.name}` };
  const above = quarter < 2 && !part && (!groups || entry.isSeparator);
  if (above && at === 0) return { to: index, into: null, says: `above ${entry.name}` };
  const upper = above ? real[at - 1] : real[at];
  if (groups) {
    const group = entries.findLast((e, n) => n <= upper.index && e.isSeparator)?.name ?? null;
    return { to: groupEnd(entries, group), into: null, says: group ? `below ${group}` : 'above the first separator' };
  }
  const { name, isSeparator } = upper.entry;
  // (right under an open group's row is where the group begins)
  if (upper.page && !upper.page.folded) return { to: index, into: null, says: `above ${name}` };
  if (upper.page) return { to: upper.page.end, into: null, says: `below ${name}` };
  const to = isSeparator && folded[name] ? groupEnd(entries, name) : upper.index + 1;
  return { to, into: null, says: `below ${name}` };
}

/** Where the entry at `from` ends: past its own mods for a separator (they move with it). */
export const movedEnd = (entries: Entry[], from: number): number =>
  entries[from]?.isSeparator ? groupEnd(entries, entries[from].name) : from + 1;

/**
 * Where Alt+Up (`by` -1) and Alt+Down (1) put the entries at `at`: before which one, one row on as the list shows it;
 * null: they are at its end. A separator takes its mods along, so it steps over whole groups; to a mod a folded group is
 * one row (in it, the mod would be out of sight), and so is a page's group, which it would split. Mods that are hidden
 * (`hides`) are no rows: it goes past them, to the next one that shows.
 */
export function nudgeTarget(
  entries: Entry[],
  at: number[],
  by: -1 | 1,
  folded: Set<string>,
  hides: (entry: Entry) => boolean = () => false,
): number | null {
  const [first, last] = [Math.min(...at), Math.max(...at)];
  const separatorAbove = (i: number) => entries.findLastIndex((e, n) => n < i && e.isSeparator);
  const separatorBelow = (i: number) => entries.findIndex((e, n) => n > i && e.isSeparator);
  const isFolded = (i: number) => i >= 0 && folded.has(entries[i].name);
  /** The page's group at `i`, unless what moves is in it. */
  const groupAt = (i: number) =>
    pageRuns(entries).find((run) => run.first <= i && i < run.end && !at.some((n) => run.first <= n && n < run.end));
  if (at.some((i) => entries[i].isSeparator)) {
    const next = by < 0 ? separatorAbove(first) : separatorBelow(last);
    return next < 0 ? null : by < 0 ? next : movedEnd(entries, next);
  }
  if (by < 0) {
    let to = first - 1;
    while (to >= 0 && hides(entries[to])) to--;
    if (to < 0) return null;
    if (entries[to].isSeparator) for (let group; isFolded((group = separatorAbove(to)));) to = group;
    return groupAt(to)?.first ?? to;
  }
  let next = last + 1;
  while (next < entries.length && (hides(entries[next]) || (entries[next].isSeparator && isFolded(next))))
    next = movedEnd(entries, next);
  return next < entries.length ? (groupAt(next)?.end ?? next + 1) : null;
}

/** A mod that a move makes win files it lost before, or the other way round. */
export interface Turned {
  winner: string;
  loser: string;
  files: number;
}
/** Whose conflicts turn around when the list `before` becomes `after`: only those its order decides. */
export function turnedBy(before: Entry[], after: Entry[], conflicts: ModConflicts[]): Turned[] {
  const places = (list: Entry[]) => new Map(list.flatMap((e, i) => (e.isSeparator ? [] : [[e.name, i] as const])));
  const [was, is] = [places(before), places(after)];
  const isAbove = (at: Map<string, number>, a: string, b: string) => (at.get(a) ?? -1) < (at.get(b) ?? -1);
  return conflicts.flatMap(({ name, loses }) => {
    const lost = new Map<string, Contest[]>();
    for (const c of loses) if (byOrder(c)) lost.set(c.mods[0], [...(lost.get(c.mods[0]) ?? []), c]);
    return [...lost]
      .filter(([winner]) => was.has(winner) && isAbove(was, name, winner) && !isAbove(is, name, winner))
      .map(([winner, files]) => ({ winner: name, loser: winner, files: fileCount(files) }));
  });
}

/** The list with `moving` together before what is at `to`, in the order they are in it, separators with their mods
 *  (load_order.rs move_entries); null: that moves nothing. */
export function movedTogether(entries: Entry[], moving: Entry[], to: number): Entry[] | null {
  const keys = new Set(moving.map(keyOf));
  const moves = entries.map(() => false);
  entries.forEach((e, i) => {
    if (keys.has(keyOf(e))) moves.fill(true, i, movedEnd(entries, i));
  });
  const now = [
    ...entries.filter((_, i) => i < to && !moves[i]),
    ...entries.filter((_, i) => moves[i]),
    ...entries.filter((_, i) => i >= to && !moves[i]),
  ];
  return now.some((e, i) => e !== entries[i]) ? now : null;
}
