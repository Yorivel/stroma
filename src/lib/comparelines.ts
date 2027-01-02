/*
 * The lines of the comparison's tab (#166, components/ComparePage.svelte), as VS Code's diff editor has them: two sides or
 * one list, a change marked where it is, and what is the same on both sides folded but for a few lines around each change.
 */
import { compare, comparePlugins, type Comparison, type Difference, type Listed, type Row, type Side } from './compare';
import { plural } from './format';
import { ruleInWords } from './rules';
import type { PluginFile, Rule } from './types';

/** Lines that stay around a change, and how many are worth folding (its hideUnchangedRegions: contextLineCount and
 *  minimumLineCount). */
const AROUND = 3;
const WORTH_FOLDING = 3;

/** How a side's half of a line is marked: only it has this, or the mod stands elsewhere on the other side. */
export type Mark = 'removed' | 'added' | 'moved';
/** One side's half of a line. */
export interface Half {
  name: string;
  mark?: Mark;
  /** On or off; undefined: it can't be (a separator, a rule). */
  on?: boolean;
  version?: string;
  /** The version is what differs. */
  otherVersion?: boolean;
  /** What else differs, in words: where it moved, its modules. */
  says?: string;
  /** It moved up or down. */
  way?: 'up' | 'down';
  place?: number;
}
export type Section = 'mods' | 'plugins' | 'rules';
export interface Line {
  key: string;
  kind: 'pair' | 'separator' | 'heading' | 'fold';
  section: Section;
  /** What it is found and copied by. */
  label: string;
  left?: Half;
  right?: Half;
  /** It is a difference. */
  differs: boolean;
  /** Of a fold: the lines it hides, by the first one's key. */
  folds?: string;
  /** What it stands for, to be taken over (takeover.ts). */
  row?: Row;
  rule?: { side: 'left' | 'right'; rule: Rule };
  /** Of a plugin that the right side doesn't have: the mod it comes with. */
  needs?: string;
}

/** What a side of the tab shows. */
export interface Compared {
  side: Side;
  /** The game's plugin files with its mods; null: the game has none. */
  plugins: PluginFile[] | null;
}

export interface ComparedLists {
  mods: Comparison;
  plugins: Comparison | null;
  /** The plugins only the left side has, in lower case, with the mod each is of. */
  onlyLeft: Map<string, string>;
}
export const compareLists = (left: Compared, right: Compared): ComparedLists => ({
  mods: compare(left.side, right.side),
  plugins: left.plugins && right.plugins && comparePlugins(left.plugins, right.plugins),
  onlyLeft: new Map(
    (left.plugins ?? [])
      .filter((p) => !right.plugins?.some((r) => r.name.toLowerCase() === p.name.toLowerCase()))
      .map((p) => [p.name.toLowerCase(), p.owner ?? '']),
  ),
});

/** How many differences there are at all. */
export const differences = ({ mods, plugins }: ComparedLists) =>
  mods.mods + (plugins?.mods ?? 0) + mods.rules.left.length + mods.rules.right.length;

/** The line above the lists: of what kind the differences are. */
export function summary({ mods, plugins }: ComparedLists): string[] {
  const { counts, rules } = mods;
  const said = (n: number, words: string) => (n ? [`${n} ${words}`] : []);
  const ruleCount = rules.left.length + rules.right.length;
  return [
    ...said(counts.left, 'only on the left'),
    ...said(counts.right, 'only on the right'),
    ...said(counts.moved, 'moved'),
    ...(counts.version ? [plural(counts.version, 'other version')] : []),
    ...said(counts.parts, 'with other options'),
    ...(plugins?.mods ? [plural(plugins.mods, 'plugin')] : []),
    ...(ruleCount ? [plural(ruleCount, 'rule')] : []),
  ];
}

/** Every line, nothing folded. `oneList`: a change that both sides have stands as two lines, the left's first. */
export function linesOf({ mods, plugins, onlyLeft }: ComparedLists, oneList: boolean): Line[] {
  const rules = [
    ...mods.rules.left.map((rule) => ruleLine(rule, 'left')),
    ...mods.rules.right.map((rule) => ruleLine(rule, 'right')),
  ];
  const withMod = (line: Line): Line => ({ ...line, needs: onlyLeft.get(line.label.toLowerCase()) || undefined });
  const files = plugins?.mods ? plugins.rows.map((row) => withMod(lineOf(row, 'plugins'))) : [];
  const all = [
    ...mods.rows.map((row) => lineOf(row, 'mods')),
    ...(files.length ? [heading('plugins', 'Plugins'), ...files] : []),
    ...(rules.length ? [heading('rules', 'Conflict Rules'), ...rules] : []),
  ];
  return oneList ? all.flatMap(inOneList) : all;
}

const heading = (section: Section, label: string): Line => ({
  ...{ key: `heading:${section}`, kind: 'heading', section, label, differs: false },
});

function ruleLine(rule: Rule, side: 'left' | 'right'): Line {
  const label = ruleInWords(rule);
  const half: Half = { name: label, mark: side === 'left' ? 'removed' : 'added' };
  return {
    key: `rules:${side}:${label}`,
    kind: 'pair',
    section: 'rules',
    label,
    differs: true,
    [side]: half,
    rule: { side, rule },
  };
}

function lineOf(row: Row, section: Section): Line {
  const { left, right, differs, place } = row;
  const name = (right ?? left)!.name;
  const base = { section, label: name, key: `${section}:${left?.name ?? ''}|${right?.name ?? ''}:${place ?? ''}` };
  if ((right ?? left)!.isSeparator)
    return {
      ...base,
      kind: 'separator',
      key: `separator:${base.key}`,
      left: left && { name: left.name },
      right: right && { name: right.name },
      differs: false,
    };
  const marks = (d: Difference) => differs.includes(d);
  const half = (of: Listed, other: Listed | undefined, mark: Mark): Half => ({
    name: of.name,
    on: of.enabled,
    version: of.version ?? undefined,
    place: of.priority ?? undefined,
    mark: differs.length ? mark : undefined,
    otherVersion: marks('version'),
    says: marks('parts') && other ? partsSaid(of, other) : undefined,
  });
  const line = { ...base, kind: 'pair' as const, differs: differs.length > 0, row };
  // (on in one side only: the other has no mod there)
  if (marks('left')) return { ...line, left: left && half(left, undefined, 'removed') };
  if (marks('right')) return { ...line, right: right && half(right, undefined, 'added') };
  if (place) {
    const [of, other] = place === 'from' ? [left!, row.other] : [right!, row.other];
    const [was, is] = place === 'from' ? [of, other] : [other, of];
    const way = (is?.priority ?? 0) > (was?.priority ?? 0) ? 'down' : 'up';
    const where = place === 'from' ? `to ${is?.priority ?? ''}` : `from ${was?.priority ?? ''}`;
    const moved = half(of, other, 'moved');
    return {
      ...line,
      [place === 'from' ? 'left' : 'right']: { ...moved, way, says: [where, moved.says].filter(Boolean).join(', ') },
    };
  }
  return { ...line, left: left && half(left, right, 'removed'), right: right && half(right, left, 'added') };
}

/** What one side uses of a mod's parts, as far as the other doesn't. */
function partsSaid(of: Listed, other: Listed): string {
  const [own, others] = [of.parts?.choice, other.parts?.choice];
  if (own && 'variant' in own) return own.variant;
  const modules = own?.modules ?? [];
  const theirs = others && 'modules' in others ? others.modules : [];
  const not = (list: string[], names: string[]) =>
    names.filter((n) => !list.some((m) => m.toLowerCase() === n.toLowerCase()));
  const [more, less] = [not(theirs, modules), not(modules, theirs)];
  return more.length ? `with ${more.join(', ')}` : `without ${less.join(', ')}`;
}

/** A line of the two sides in one list: what is the same once, a change as the left's line and the right's under it, and a mod
 *  that moved only where it is now. */
function inOneList(line: Line): Line[] {
  const { left, right } = line;
  if (!left || !right) return left?.mark === 'moved' ? [] : [line];
  if (!line.differs) return [{ ...line, left: undefined }];
  return [
    { ...line, key: `${line.key}:left`, label: left.name, right: undefined },
    { ...line, key: `${line.key}:right`, label: right.name, left: undefined },
  ];
}

/** The lines with what is the same folded, but for a few around each change and the separator it stands under; `open`: the
 *  folds the user opened, by their key. */
export function folded(lines: Line[], open: ReadonlySet<string>): Line[] {
  const shows = lines.map((l) => l.differs || l.kind === 'heading');
  lines.forEach((line, i) => {
    if (!line.differs) return;
    for (let n = Math.max(0, i - AROUND); n <= i + AROUND && n < lines.length; n++)
      shows[n] ||= lines[n].section === line.section;
  });
  // (what shows says under which separator it stands)
  for (let i = lines.length - 1, looks = false; i >= 0; i--) {
    if (lines[i].kind === 'separator' || lines[i].kind === 'heading') {
      shows[i] ||= looks;
      looks = false;
    } else looks ||= lines[i].differs;
  }
  const out: Line[] = [];
  for (let i = 0; i < lines.length;) {
    if (shows[i]) {
      out.push(lines[i++]);
      continue;
    }
    const end = lines.findIndex((l, n) => n > i && (shows[n] || l.section !== lines[i].section));
    const hidden = lines.slice(i, end < 0 ? undefined : end);
    i += hidden.length;
    const key = `fold:${hidden[0].key}`;
    if (hidden.length < WORTH_FOLDING || open.has(key)) out.push(...hidden);
    else
      out.push({ key, kind: 'fold', section: hidden[0].section, label: foldLabel(hidden), differs: false, folds: key });
  }
  return out;
}

function foldLabel(hidden: Line[]): string {
  const items = hidden.filter((l) => l.kind === 'pair').length;
  if (!items) return plural(hidden.length, 'separator');
  return plural(items, hidden[0].section === 'plugins' ? 'unchanged plugin' : 'unchanged mod');
}

/** The first and last line of each change: lines that differ and stand together are one, as in the diff editor. */
export function changesOf(lines: Line[]): { first: number; last: number }[] {
  const changes: { first: number; last: number }[] = [];
  lines.forEach((line, i) => {
    if (!line.differs) return;
    const before = changes.at(-1);
    if (before?.last === i - 1) before.last = i;
    else changes.push({ first: i, last: i });
  });
  return changes;
}

/** The change after (`by` 1) or before line `at` (-1: none is active); past the last one it begins again. */
export function nextChange(lines: Line[], at: number, by: 1 | -1): number | null {
  const changes = changesOf(lines);
  if (!changes.length) return null;
  const next = by > 0 ? changes.find((c) => c.first > at) : changes.findLast((c) => c.last < at);
  return (next ?? changes.at(by > 0 ? 0 : -1)!).first;
}

/** A line in words, for screen readers and its tooltip; `names`: the two profiles. */
export function inWords(line: Line, [left, right]: [string, string]): string {
  const { left: l, right: r, label } = line;
  if (line.kind === 'fold') return `${label}, show them`;
  if (line.kind !== 'pair' || !line.differs) return label;
  const half = (l ?? r)!;
  const details = (h: Half) => [h.version, h.says].filter(Boolean).join(', ');
  if (half.mark === 'moved') return `${label}: moved ${half.way}, ${half.says}`;
  if (l && r) return `${label}: '${left}' has ${details(l) || l.name}, '${right}' has ${details(r) || r.name}`;
  const more = details(half);
  return `${label}: ${line.key.endsWith(':left') || line.key.endsWith(':right') ? 'in' : 'only in'} '${l ? left : right}'${more ? ` (${more})` : ''}`;
}
