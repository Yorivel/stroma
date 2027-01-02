/*
 * Differences between two profiles taken over from the left one into the right one (#166, core: library/take_over.rs): what the
 * right has to change so that it is as the left in them. A place is said by the entry above it, as the lists aren't the same
 * around it: the nearest one above it in the left that the right has in its order too, or gets with this.
 */
import type { Comparison, Listed, Row } from './compare';
import type { ComparedLists, Line } from './comparelines';
import type { Rule } from './types';

/** Core: take_over::Taken. */
export interface Taken {
  mods: { name: string; moves: boolean; below: { name: string; separator: boolean } | null }[];
  off: string[];
  rules: Rule[];
  without: Rule[];
  plugins: { name: string; moves: boolean; below: string | null }[];
  pluginsOff: string[];
}

interface Put {
  name: string;
  moves: boolean;
  below: Listed | null;
  /** The name the right side has that one under. */
  belowName: string;
}

const key = (name: string) => name.toLowerCase();
/** A row's mod as each side has it. */
const sides = (row: Row) =>
  row.place === 'to' ? { left: row.other, right: row.right } : { left: row.left, right: row.right ?? row.other };

/** What `lines` need the right side to change; null: nothing of it can be taken over. */
export function takeOver(lists: ComparedLists, lines: Line[]): Taken | null {
  const rows = (section: Line['section']) => lines.flatMap((l) => (l.differs && l.section === section && l.row) || []);
  const mods = changes(lists.mods, rows('mods'));
  const plugins = lists.plugins && changes(lists.plugins, lines.filter((l) => !needsMod(l, lines)).flatMap(pluginRow));
  const rules = lines.flatMap((l) => l.rule ?? []);
  const taken: Taken = {
    mods: mods.put.map(({ name, moves, below, belowName }) => ({
      ...{ name, moves },
      below: below && { name: belowName, separator: below.isSeparator },
    })),
    off: mods.off,
    rules: rules.filter((r) => r.side === 'left').map((r) => r.rule),
    without: rules.filter((r) => r.side === 'right').map((r) => r.rule),
    plugins:
      plugins?.put.map(({ name, moves, below, belowName }) => ({ name, moves, below: below && belowName })) ?? [],
    pluginsOff: plugins?.off ?? [],
  };
  return Object.values(taken).some((list: unknown[]) => list.length) ? taken : null;
}

const pluginRow = (line: Line): Row[] => (line.differs && line.section === 'plugins' && line.row ? [line.row] : []);

/** The mod that has to be taken over first: a plugin the right side doesn't have comes with it. */
export function needsMod({ needs }: Line, picked: Line[] = []): string | undefined {
  const comes = picked.some(
    (l) => l.section === 'mods' && l.differs && l.left && key(l.left.name) === key(needs ?? ''),
  );
  return comes ? undefined : needs;
}

function changes(comparison: Comparison, rows: Row[]): { put: Put[]; off: string[] } {
  const off: string[] = [];
  /** What is taken over and on, by its name in the left. */
  const taken = new Map<string, boolean>();
  for (const row of rows) {
    const { left, right } = sides(row);
    if (row.differs.includes('right')) {
      if (right) off.push(right.name);
      continue;
    }
    if (!left || taken.has(key(left.name))) continue;
    taken.set(key(left.name), !row.differs.every((d) => d === 'parts'));
    if (row.differs.includes('version') && right) off.push(right.name);
  }
  // (what stands in both lists in the same order, under its name in the right)
  const stands = new Map<Listed, string>();
  /** The separators of the right from the top, each with how many of those stand above it. */
  const separators = new Map<string, { at: number; above: number }>();
  for (const { left, right, differs } of comparison.rows) {
    if (right?.isSeparator) separators.set(key(right.name), { at: separators.size, above: stands.size });
    else if (left && right && !differs.includes('left') && !differs.includes('right')) stands.set(left, right.name);
  }
  const put: Put[] = [];
  let [below, belowName]: [Listed | null, string] = [null, ''];
  let [above, last] = [0, -1];
  for (const entry of comparison.left) {
    const moves = entry.isSeparator ? undefined : taken.get(key(entry.name));
    if (moves !== undefined) put.push({ name: entry.name, moves, below: moves ? below : null, belowName });
    // (a separator that stands among other mods in the right is no place: the order decides which mod wins)
    const separator = entry.isSeparator ? separators.get(key(entry.name)) : undefined;
    const has = separator ? separator.above === above && separator.at > last : stands.has(entry);
    if (separator && has) last = separator.at;
    if (stands.has(entry)) above++;
    if (!has && moves === undefined) continue;
    [below, belowName] = [entry, moves === undefined ? (stands.get(entry) ?? entry.name) : entry.name];
  }
  return { put, off };
}

/** What taking `lines` over does, for the arrow and the menu; `to`: the right profile. */
export function takingSays(lines: Line[], to: string): string {
  const differ = lines.filter((l) => l.differs);
  const rows = new Set(differ.map((l) => (l.row ? key(sides(l.row).left?.name ?? l.label) + l.section : l.key)));
  if (rows.size > 1) return `Take ${rows.size} Differences Over into '${to}'`;
  const { row, rule } = differ[0];
  if (rule) return rule.side === 'left' ? `Add Rule to '${to}'` : `Remove Rule from '${to}'`;
  const has = (d: Row['differs'][number]) => row!.differs.includes(d);
  if (has('left')) return `Turn On in '${to}'`;
  if (has('right')) return `Turn Off in '${to}'`;
  if (has('version')) return `Use This Version in '${to}'`;
  return has('moved') ? `Move to the Same Place in '${to}'` : `Use the Same Options in '${to}'`;
}
