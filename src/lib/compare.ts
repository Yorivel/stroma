/*
 * Two profiles of a game compared (#166): what is on in only one of them, which mods really moved, two versions of one
 * mod, chosen modules and variants, and conflict rules. Every profile lists all of the game's mods, so one that is off in
 * both is no difference, wherever it stands.
 */
import { byName } from './format';
import { sameRule } from './rules';
import type { Choice, Entry, GameView, PluginFile, Rule } from './types';

/** What of a mod, separator or plugin file is compared and shown. */
export type Listed = Pick<Entry, 'name' | 'isSeparator' | 'enabled' | 'priority' | 'version' | 'parts' | 'nexusId'>;
/** What of a profile is compared. */
export interface Side extends Pick<GameView, 'rules'> {
  entries: Listed[];
}

/** How a mod differs: on in the left only, on in the right only, another place, another version, other modules. */
export type Difference = 'left' | 'right' | 'moved' | 'version' | 'parts';

/** A line of the comparison: a mod or separator as each side has it. */
export interface Row {
  left?: Listed;
  right?: Listed;
  differs: Difference[];
  /** One of the two lines of a mod that moved: where it was in the left, or where it is in the right. */
  place?: 'from' | 'to';
  /** Of such a line: the mod as the other side has it. */
  other?: Listed;
}

export interface Comparison {
  rows: Row[];
  /** The left list as it is. */
  left: Listed[];
  /** How many mods differ in each way. */
  counts: Record<Difference, number>;
  /** How many mods differ at all: one can in several ways. */
  mods: number;
  /** The rules only one of them has. */
  rules: { left: Rule[]; right: Rule[] };
}

/** One mod on both sides, by the name each side has it under. */
interface Pair {
  left: Listed;
  right: Listed;
}

const key = (name: string) => name.toLowerCase();
/** A name without the number a second version gets beside the first (core: `free_mod_name`). */
const plain = (name: string) => key(name).replace(/ \(\d+\)$/, '');

/** Compares two profiles of one game. */
export function compare(left: Side, right: Side): Comparison {
  const pairs = pairsOf(left.entries, right.entries);
  const byLeft = new Map(pairs.map((p) => [p.left, p]));
  const byRight = new Map(pairs.map((p) => [p.right, p]));
  const [both, one] = [pairs.filter(isOnInBoth), pairs.filter((p) => p.left.enabled !== p.right.enabled)];

  const at = new Map(right.entries.map((e, i) => [e, i]));
  const inOrder = both.toSorted((a, b) => left.entries.indexOf(a.left) - left.entries.indexOf(b.left));
  const stayed = new Set(longestRising(inOrder, (p) => at.get(p.right)!));

  const counts: Comparison['counts'] = { left: 0, right: 0, moved: 0, version: 0, parts: 0 };
  const found = new Map<Pair, Difference[]>();
  for (const pair of [...both, ...one]) {
    const differs = differences(pair, isOnInBoth(pair) && !stayed.has(pair));
    differs.forEach((d) => counts[d]++);
    if (differs.length) found.set(pair, differs);
  }
  return {
    rows: rowsOf(left.entries, right.entries, { byLeft, byRight, stayed, found }),
    left: left.entries,
    counts,
    mods: found.size,
    rules: { left: without(left.rules, right.rules), right: without(right.rules, left.rules) },
  };
}

/**
 * The plugin files of two profiles compared, by the order the game loads them in. Each side has only those of its own mods, so
 * one the other doesn't have counts as off there.
 */
export function comparePlugins(left: PluginFile[], right: PluginFile[]): Comparison {
  const listed = ({ name, enabled }: PluginFile, at: number): Listed => ({
    ...{ name, enabled, isSeparator: false, priority: at + 1, version: null, parts: null },
  });
  const side = (own: PluginFile[], other: PluginFile[]): Side => {
    const has = new Set(own.map((p) => key(p.name)));
    const lacks = other.filter((p) => !has.has(key(p.name)));
    return { entries: [...own.map(listed), ...lacks.map((p) => listed({ ...p, enabled: false }, 0))] };
  };
  return compare(side(left, right), side(right, left));
}

const isOnInBoth = ({ left, right }: Pair) => left.enabled && right.enabled;

function differences(pair: Pair, moved: boolean): Difference[] {
  const { left, right } = pair;
  if (!isOnInBoth(pair)) return [left.enabled ? 'left' : 'right'];
  const other = key(left.name) !== key(right.name);
  return [
    ...(moved ? (['moved'] as const) : []),
    ...(other ? (['version'] as const) : []),
    // (two versions can have other modules, so their choices can't be told apart)
    ...(!other && !sameChoice(left.parts?.choice, right.parts?.choice) ? (['parts'] as const) : []),
  ];
}

const sameChoice = (a?: Choice, b?: Choice) => {
  const said = (c?: Choice) =>
    c && ('modules' in c ? c.modules.map(key).sort().join('\n') : `variant ${key(c.variant)}`);
  return said(a) === said(b);
};

/** The mods of both sides, each with itself; two versions of one, where each side has another of them on, together. */
function pairsOf(left: Listed[], right: Listed[]): Pair[] {
  const mods = (entries: Listed[]) => entries.filter((e) => !e.isSeparator);
  const there = new Map(mods(right).map((e) => [key(e.name), e]));
  const same = mods(left).flatMap((l) => {
    const r = there.get(key(l.name));
    return r ? [{ left: l, right: r }] : [];
  });
  const onlyLeft = same.filter((p) => p.left.enabled && !p.right.enabled);
  const onlyRight = same.filter((p) => !p.left.enabled && p.right.enabled);
  const isVersionOf = (a: Listed, b: Listed) =>
    plain(a.name) === plain(b.name) && (a.nexusId ?? null) === (b.nexusId ?? null);
  const taken = new Set<Pair>();
  const versions = onlyLeft.flatMap((l) => {
    const r = onlyRight.filter((p) => !taken.has(p) && isVersionOf(l.left, p.right));
    // (more than one: nothing says which belongs to it)
    if (r.length !== 1) return [];
    taken.add(l).add(r[0]);
    return [{ left: l.left, right: r[0].right }];
  });
  return [...same.filter((p) => !taken.has(p)), ...versions];
}

/** The longest part of `items` whose `place` only rises: these stayed where they are, and all others moved around them. */
export function longestRising<T>(items: T[], place: (item: T) => number): T[] {
  // (patience sorting: `ends[n]` is the item with the lowest place that ends a rising part of n + 1 items)
  const ends: number[] = [];
  const before: number[] = [];
  const places = items.map(place);
  places.forEach((p, i) => {
    let [low, high] = [0, ends.length];
    while (low < high) {
      const middle = (low + high) >> 1;
      if (places[ends[middle]] < p) low = middle + 1;
      else high = middle;
    }
    before[i] = low ? ends[low - 1] : -1;
    ends[low] = i;
  });
  const rising: T[] = [];
  for (let i = ends.at(-1) ?? -1; i >= 0; i = before[i]) rising.push(items[i]);
  return rising.reverse();
}

interface Known {
  byLeft: Map<Listed, Pair>;
  byRight: Map<Listed, Pair>;
  stayed: Set<Pair>;
  found: Map<Pair, Difference[]>;
}

/**
 * Both lists as one: the mods that stayed hold it together, and between two of them stand first the left's own lines, then
 * the right's. A mod that is on in one side only stands where that side has it.
 */
function rowsOf(left: Listed[], right: Listed[], { byLeft, byRight, stayed, found }: Known): Row[] {
  const rows: Row[] = [];
  const labels = (entries: Listed[]) => new Set(entries.filter((e) => e.isSeparator).map((e) => key(e.name)));
  const [here, there] = [labels(left), labels(right)];
  let l = 0;
  /** The left's own lines up to its entry `end`. */
  const leftUpTo = (end?: Listed) => {
    for (; l < left.length && left[l] !== end; l++) {
      const entry = left[l];
      const pair = byLeft.get(entry);
      const differs = pair && found.get(pair);
      // (one that both have stands at its place in the right)
      if (entry.isSeparator && !there.has(key(entry.name))) rows.push({ left: entry, differs: [] });
      else if (differs?.includes('left')) rows.push({ ...pair, differs });
      else if (pair && differs?.includes('moved'))
        rows.push({ left: entry, differs, place: 'from', other: pair.right });
    }
  };
  /** The right's own lines since the last one that both have. */
  let own: Row[] = [];
  const both = (row: Row, end: Listed) => {
    leftUpTo(end);
    l++;
    rows.push(...own, row);
    own = [];
  };
  for (const entry of right) {
    const pair = byRight.get(entry);
    if (entry.isSeparator) {
      const at = left.findIndex((e) => e.isSeparator && key(e.name) === key(entry.name));
      const row: Row = { left: left[at], right: entry, differs: [] };
      // (it holds the lists together too, unless it stands among other mods now)
      const passes = left.slice(l, Math.max(at, l)).some((e) => stayed.has(byLeft.get(e)!));
      if (at >= l && !passes) both(row, left[at]);
      else own.push(row);
    } else if (pair && stayed.has(pair)) both({ ...pair, differs: found.get(pair) ?? [] }, pair.left);
    else {
      const differs = pair && found.get(pair);
      if (differs?.includes('right')) own.push({ ...pair, differs });
      else if (pair && differs?.includes('moved')) own.push({ right: entry, differs, place: 'to', other: pair.left });
    }
  }
  leftUpTo();
  rows.push(...own);
  return rows;
}

/** The rules `other` doesn't have. */
const without = (rules: Rule[] = [], other: Rule[] = []) =>
  rules
    .filter((rule) => !other.some((o) => sameRule(rule, o)))
    .toSorted((a, b) => byName(a.winner, b.winner) || byName(a.loser, b.loser));
