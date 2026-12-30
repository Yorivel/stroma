/**
 * The mod list as a table (#53): its columns, the flags of a mod, sorting and the find box's filters. Pure functions,
 * tested without a window (modcolumns.test.ts); ModList.svelte draws them.
 *
 * On (the checkbox) and Name always show, first; the others show as the user picked them, in their order. Sorting by
 * a column sorts the mods inside each separator's group; separators stay where they are. Without a sort, and by
 * Priority ascending, the list is the load order.
 */
import { byName } from './format';
import type { Ask, Contest, Entry, ModConflicts, ModListState, ModListView, Outdated, Requirement } from './types';

/** The columns the user can show, hide and reorder. */
export const COLUMNS = {
  flags: { label: 'Flags', width: 136, shown: true },
  notes: { label: 'Notes', width: 160, shown: true },
  version: { label: 'Version', width: 100, shown: true },
  priority: { label: 'Priority', width: 90, shown: true },
  'nexus-id': { label: 'Nexus ID', width: 90, shown: false },
  author: { label: 'Author', width: 140, shown: false },
  installed: { label: 'Installed', width: 130, shown: false },
  size: { label: 'Size', width: 90, shown: false },
} as const;
export type ColumnId = keyof typeof COLUMNS;
/** What a click on a header sorts by. */
export type SortKey = 'on' | 'name' | ColumnId;

/** The On column's width: a checkbox's, whatever the others do. */
export const ON_WIDTH = 62;
/** The Name column's weight until the user changes it. */
const NAME_WIDTH = 360;
/** The narrowest a column can be dragged; Flags stays as wide as its six icons, also in a narrow list. */
const MIN_WIDTH = 50;
/** Name keeps enough to tell mods apart in a narrow window: the others give way first. */
const LEAST_NAME_WIDTH = 140;
const FLAGS_WIDTH = 130;
const minOf = (id: 'name' | ColumnId) => (id === 'flags' ? FLAGS_WIDTH : id === 'name' ? LEAST_NAME_WIDTH : MIN_WIDTH);

const isColumn = (id: string): id is ColumnId => Object.hasOwn(COLUMNS, id);
export const COLUMN_IDS = Object.keys(COLUMNS).filter(isColumn);

/** The columns as they start, and as Reset Columns puts them. */
export const DEFAULT_COLUMNS: Pick<ModListState, 'columns' | 'widths'> = {
  columns: COLUMN_IDS.filter((id) => COLUMNS[id].shown),
  widths: {},
};

/** The views of the list (#157), by the names Home's have. */
export const LIST_VIEWS = [
  ['list', 'List'],
  ['icons', 'List with Icons'],
  ['grid', 'Grid'],
] as const satisfies [ModListView, string][];

/** How the list looks as it starts, and as Reset View puts it: `groups-on-cards`, each separator with its mods on a card;
 *  `column-headers`, the titles over the columns (without them the version stands behind the name). */
export const DEFAULT_LOOK: Pick<ModListState, 'view' | 'groups-on-cards' | 'column-headers'> = {
  view: 'list',
  'groups-on-cards': true,
  'column-headers': true,
};

/** The columns that show, in order (a name State.toml has that isn't one, or twice, is left out). */
export const shownColumns = (saved: string[]): ColumnId[] => [...new Set(saved)].filter(isColumn);

/** What of them a tile of the grid shows under its name, in its order. */
export const TILE_COLUMNS: ColumnId[] = ['version', 'flags', 'priority'];
export const tileColumns = (chosen: ColumnId[]): ColumnId[] => TILE_COLUMNS.filter((id) => chosen.includes(id));

/** A column's width as a share of the list's (they always fill it). */
const widthOf = (id: 'name' | ColumnId, widths: Record<string, number>): number =>
  widths[id] > 0 ? widths[id] : id === 'name' ? NAME_WIDTH : COLUMNS[id].width;

/** The grid the header and every row lay out on; `inset`: the room beside rows that stand in from the list's edges, which
 *  Name gives up in a narrow one. */
export const gridOf = (shown: ColumnId[], widths: Record<string, number>, inset = 0): string =>
  [
    `${ON_WIDTH}px`,
    ...(['name', ...shown] as const).map(
      (id) =>
        `minmax(${id === 'name' ? `${minOf(id) - inset}px` : id === 'flags' ? `${minOf(id)}px` : 0}, ${widthOf(id, widths)}fr)`,
    ),
  ].join(' ');

/** Shows or hides a column: a new one goes in where it stands by default, before the first one that comes after it. */
export function toggleColumn(shown: ColumnId[], id: ColumnId): ColumnId[] {
  if (shown.includes(id)) return shown.filter((c) => c !== id);
  const at = shown.findIndex((c) => COLUMN_IDS.indexOf(c) > COLUMN_IDS.indexOf(id));
  return at < 0 ? [...shown, id] : shown.toSpliced(at, 0, id);
}

/** Those of the columns the user shows that fit into a list this wide (0: not measured yet), so that names keep their room:
 *  Notes goes first, then Priority. The user's choice stays as it is. */
export function fittingColumns(shown: ColumnId[], width: number): ColumnId[] {
  const gone: ColumnId[] = width <= 0 || width >= 1000 ? [] : width > 640 ? ['notes'] : ['notes', 'priority'];
  return shown.filter((id) => !gone.includes(id));
}

/** The user's columns after `order`, some of them, were put in another order: those that don't fit stay where they are. */
export function reorderColumns(shown: ColumnId[], order: ColumnId[]): ColumnId[] {
  const next = order.values();
  return shown.map((id) => (order.includes(id) ? (next.next().value ?? id) : id));
}

/** Moves a column so it stands before the one at `to` (the end: the number shown). */
export function moveColumn(shown: ColumnId[], id: ColumnId, to: number): ColumnId[] {
  const from = shown.indexOf(id);
  return shown.toSpliced(from, 1).toSpliced(to > from ? to - 1 : to, 0, id);
}

/** Drags the line between two neighbours by `dx` px: what one gains the other loses. `widths` are those at the drag's
 *  start, `room` the px the columns share (without On). */
export function resizeColumns(
  shown: ColumnId[],
  widths: Record<string, number>,
  left: 'name' | ColumnId,
  dx: number,
  room: number,
): Record<string, number> {
  const all = ['name', ...shown] as const;
  const right = all[all.indexOf(left) + 1];
  if (!right || room <= 0) return widths;
  const total = all.reduce((sum, id) => sum + widthOf(id, widths), 0);
  const px = total / room;
  const [a, b] = [widthOf(left, widths), widthOf(right, widths)];
  const [leastA, leastB] = [minOf(left) * px, minOf(right) * px];
  if (leastA + leastB > a + b) return widths; // (no room for both)
  const to = Math.max(leastA, Math.min(a + b - leastB, a + dx * px));
  const round = (n: number) => Math.round(n * 10) / 10;
  return { ...widths, [left]: round(to), [right]: round(a + b - to) };
}

/** What a mod's flags say of it, each in its own place in the column. */
export interface Flags {
  /** The newer version on Nexus Mods ('' when it has no number). */
  update?: string;
  /** A newer file that could be its update: the user is asked (#145). */
  possible?: boolean;
  /** Its page no longer offers its file and names no newer one. */
  retired?: boolean;
  /** To check: the game's update touched its files, or its folder is gone. */
  check: boolean;
  /** The game gets nothing from it (#55). */
  broken: boolean;
  /** Its files that don't work with the installed version of the game, each in words (#99). */
  unfit?: string[];
  /** A tool made it with other mods than there are now (workbench/outdated.ts). */
  outdated?: Outdated;
  /** What it needs that is switched off (types.ts `unmet`). */
  needs?: Requirement[];
  /** What its author asks for of other mods (types.ts `openAsks`). */
  asks?: Ask[];
  /** Files other mods have too. */
  conflicts?: { wins: number; loses: number; overridden?: boolean };
  /** The conflict rules that name it, in words (#89). */
  rules?: string[];
  tracked: boolean;
  endorsed: boolean;
}

/** How a mod stands in its conflicts: it wins files, loses some, or both. */
export type Standing = 'wins' | 'loses' | 'both';
export const standing = (c: { wins: number; loses: number }): Standing =>
  c.wins && c.loses ? 'both' : c.wins ? 'wins' : 'loses';
export const STANDING_ICONS: Record<Standing, string> = { wins: 'arrow-up', loses: 'arrow-down', both: 'arrow-swap' };

/** How the other mods stand to the selected ones (#57), by name: `wins` over them, `loses` to them, or both. */
export function standings(conflicts: ModConflicts[], selected: ReadonlySet<string>): Record<string, Standing> {
  const marks: Record<string, Standing> = {};
  const mark = (files: Contest[], as: Standing) => {
    for (const name of files.flatMap((f) => f.mods)) {
      if (!selected.has(name)) marks[name] = marks[name] && marks[name] !== as ? 'both' : as;
    }
  };
  for (const mod of conflicts) {
    if (!selected.has(mod.name)) continue;
    mark(mod.loses, 'wins');
    mark(mod.wins, 'loses');
  }
  return marks;
}

/** Whether it shows the warning flag. */
export const warns = (f: Flags): boolean =>
  f.broken || f.check || !!f.unfit || !!f.outdated || !!f.needs?.length || !!f.asks?.length;

/** How a mod sorts by its flags: the earlier flag counts more than all after it. */
const flagWeight = (f: Flags): number =>
  [f.update !== undefined, !!f.possible, warns(f), !!f.conflicts, f.tracked, f.endorsed].reduce(
    (sum, on) => sum * 2 + Number(on),
    0,
  );

export interface Sort {
  by: SortKey;
  descending: boolean;
}
export const BY_PRIORITY: Sort = { by: 'priority', descending: false };

/** The list shows the load order, so dragging between rows means something. */
export const inLoadOrder = (s: Sort): boolean => s.by === 'priority' && !s.descending;

/** A click on a header: sorts by it, again turns it around. */
export const sortBy = (now: Sort, by: SortKey): Sort => ({ by, descending: now.by === by && !now.descending });

/** Compares two mods for a sort: enabled first, the most telling flags first, those with notes first; a mod without a value goes last either
 *  way; equal ones go by name. */
export function compareMods(
  sort: Sort,
  flagsOf: (e: Entry) => Flags,
  sizes: Record<string, number>,
): (a: Entry, b: Entry) => number {
  const turn = sort.descending ? -1 : 1;
  const value = (e: Entry): string | number | null | undefined => {
    switch (sort.by) {
      case 'on':
        return e.enabled ? 0 : 1;
      case 'name':
        return e.name;
      case 'flags':
        return -flagWeight(flagsOf(e));
      case 'notes':
        return e.notes ? 0 : 1;
      case 'nexus-id':
        return e.nexusId;
      case 'size':
        return sizes[e.name];
      default:
        return e[sort.by];
    }
  };
  return (a, b) => {
    const [x, y] = [value(a), value(b)];
    if (x == null || y == null) return Number(x == null) - Number(y == null) || byName(a.name, b.name);
    return turn * (typeof x === 'number' ? x - Number(y) : byName(x, `${y}`)) || byName(a.name, b.name);
  };
}

/** The filters, as the find box's menu lists them (null: a line). `not`: its opposite, which it replaces. */
export const FILTERS = [
  { id: 'update', label: 'Update Available' },
  { id: 'possible', label: 'Possible Update' },
  { id: 'retired', label: 'No Longer on Its Page' },
  { id: 'check', label: 'Check After Game Update' },
  { id: 'broken', label: 'Needs Fixing' },
  { id: 'unfit', label: "Doesn't Fit the Game's Version" },
  { id: 'outdated', label: 'Outdated Output' },
  { id: 'needs', label: 'Requirements Turned Off' },
  { id: 'conflicts', label: 'Conflicts' },
  { id: 'overridden', label: 'Fully Overridden' },
  null,
  { id: 'enabled', label: 'Turned On', not: 'disabled' },
  { id: 'disabled', label: 'Turned Off', not: 'enabled' },
  { id: 'has-notes', label: 'Has Notes' },
  null,
  { id: 'tracked', label: 'Tracked', not: 'not-tracked' },
  { id: 'not-tracked', label: 'Not Tracked', not: 'tracked' },
  { id: 'endorsed', label: 'Endorsed', not: 'not-endorsed' },
  { id: 'not-endorsed', label: 'Not Endorsed', not: 'endorsed' },
  { id: 'not-nexus', label: 'Not From Nexus Mods' },
  { id: 'not-installed', label: 'Tracked, Not Installed' },
] as const;
export type FilterId = NonNullable<(typeof FILTERS)[number]>['id'];

const FILTERS_BY_ID = new Map(FILTERS.flatMap((f) => (f ? [[f.id, f] as const] : [])));

/** The names of the filters that are on, in the menu's order. */
export const filterLabels = (on: FilterId[]): string[] =>
  FILTERS.flatMap((f) => (f && on.includes(f.id) ? [f.label] : []));

/** Ticks a filter on or off. It replaces its opposite; Tracked, Not Installed shows other mods than the list's, so it
 *  stands alone. */
export function toggleFilter(on: FilterId[], id: FilterId): FilterId[] {
  if (on.includes(id)) return on.filter((f) => f !== id);
  const filter = FILTERS_BY_ID.get(id);
  const not = filter && 'not' in filter ? filter.not : null;
  if (id === 'not-installed') return [id];
  return [...on.filter((f) => f !== not && f !== 'not-installed'), id];
}

/** Whether a mod passes every filter that is on. */
export function passes(e: Entry, flags: Flags, on: FilterId[]): boolean {
  const tests: Record<FilterId, boolean> = {
    update: flags.update !== undefined,
    possible: !!flags.possible,
    retired: !!flags.retired,
    check: flags.check,
    broken: flags.broken || !!flags.asks?.length,
    unfit: !!flags.unfit,
    outdated: !!flags.outdated,
    needs: !!flags.needs?.length,
    conflicts: !!flags.conflicts,
    overridden: !!flags.conflicts?.overridden,
    enabled: e.enabled,
    disabled: !e.enabled,
    'has-notes': !!e.notes,
    tracked: flags.tracked,
    'not-tracked': e.nexusId != null && !flags.tracked,
    endorsed: flags.endorsed,
    'not-endorsed': e.nexusId != null && !flags.endorsed,
    'not-nexus': e.nexusId == null,
    'not-installed': false,
  };
  return on.every((id) => tests[id]);
}
