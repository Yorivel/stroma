/*
 * What the Conflicts tab shows (#89, components/ConflictsPage.svelte): the profile's conflict rules, each with what it does now,
 * then every two mods that share files, who wins of them, and those files by folder. Made of what the core says of the
 * conflicts (conflicts.rs) and of the profile's rules.
 */
import { aboutTheSame, ruleInWords, ruleWhere, scopeOf } from './rules';
import { contestRow, fileCount, withValues, type ConflictRow } from './tree';
import type { Contest, Entry, ModConflicts, Rule } from './types';

/** What of it shows: everything, only what rules decide, or only the rules that do nothing as they are. */
export type ConflictShow = 'all' | 'rules' | 'check';
export const CONFLICT_SHOWS: { id: ConflictShow; label: string }[] = [
  { id: 'all', label: 'All Conflicts' },
  { id: 'rules', label: 'Decided by a Rule' },
  { id: 'check', label: 'Rules to Look At' },
];

/** How a rule stands: it decides `files` files; it waits for a
 *  mod that is off; or it does nothing, and why. */
export interface RuleState {
  rule: Rule;
  files: number;
  says: string;
  /** Something about it isn't as it was meant. */
  check: boolean;
  /** It lets a mod win loose files that the list's order would give the other one. */
  against: boolean;
  /** It stands idle because a mod or the files it names are gone (an update, a rename outside Stroma, a deletion). */
  lost: boolean;
}

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** Whether `contest` is one of the files `rule` is for. */
function covers(rule: Rule, contest: Contest): boolean {
  if (contest.merged) return false;
  const scope = scopeOf(rule);
  if (contest.decided?.by === 'there') return false;
  if (contest.inside)
    return (scope === 'mod' || scope === 'archives') && ['rule', 'list'].includes(contest.decided?.by ?? 'rule');
  if (scope === 'mod') return true;
  const where = ruleWhere(rule).toLowerCase();
  const paths = [contest.path, ...(contest.elsewhere ?? []).map(([, path]) => path)].map((path) => path.toLowerCase());
  return scope !== 'archives' && paths.some((p) => (scope === 'file' ? p === where : p.startsWith(`${where}\\`)));
}

/** How each of `rules` stands, in their order. */
export function ruleStates(rules: Rule[], conflicts: ModConflicts[], entries: Entry[]): RuleState[] {
  const mods = entries.filter((e) => !e.isSeparator);
  const known = new Map(mods.map((e, at) => [e.name.toLowerCase(), { on: e.enabled, at }]));
  const of = new Map(conflicts.map((m) => [m.name.toLowerCase(), m]));
  // (the files a rule decides, read once: there can be thousands of files and hundreds of rules)
  const decided = new Map<string, number>();
  for (const { loses } of conflicts)
    for (const c of loses)
      if (c.decided?.by === 'rule') {
        const key = ruleKey(c.decided.rule);
        decided.set(key, (decided.get(key) ?? 0) + fileCount([c]));
      }
  return rules.map((rule) => {
    const state = (says: string, more: Partial<RuleState> = {}): RuleState => ({
      ...{ rule, files: 0, says, check: false, against: false, lost: false },
      ...more,
    });
    const [winner, loser] = [known.get(rule.winner.toLowerCase()), known.get(rule.loser.toLowerCase())];
    const gone = [!winner && rule.winner, !loser && rule.loser].filter((name) => name !== false);
    if (gone.length)
      return state(`${gone.map((n) => `'${n}'`).join(' and ')} ${gone.length > 1 ? "aren't" : "isn't"} here`, {
        check: true,
        lost: true,
      });
    if (rules.some((r) => aboutTheSame(r, rule) && !same(r.winner, rule.winner)))
      return state('another rule says the opposite, so neither counts', { check: true });
    const off = [!winner!.on && rule.winner, !loser!.on && rule.loser].filter((name) => name !== false);
    if (off.length)
      return state(`waits: ${off.map((n) => `'${n}'`).join(' and ')} ${off.length > 1 ? 'are' : 'is'} off`);
    const files = decided.get(ruleKey(rule)) ?? 0;
    const count = `${files} ${files === 1 ? 'file' : 'files'}`;
    const [own, other] = [of.get(rule.winner.toLowerCase()), of.get(rule.loser.toLowerCase())];
    if (files) {
      const loose = other?.loses.every((c) => c.decided?.by !== 'rule' || !c.inside) ?? true;
      const listed = loose && winner!.at > loser!.at;
      return state(listed ? `${count}, as the list has it now too` : count, { files, against: loose && !listed });
    }
    const has = (m: ModConflicts | undefined, name: string) =>
      [...(m?.wins ?? []), ...(m?.loses ?? [])].some((c) => c.mods.some((n) => same(n, name)) && covers(rule, c));
    if (has(own, rule.loser) || has(other, rule.winner)) return state('another rule decides there', { check: true });
    const lost = new Set((own?.loses ?? []).filter((c) => covers(rule, c)).map(contestKey));
    if ((other?.loses ?? []).some((c) => lost.has(contestKey(c))))
      return state('not needed now: a third mod wins there');
    // (a folder or a file is named because it was there; two whole mods may share something again after an update)
    if (scopeOf(rule) === 'folder' || scopeOf(rule) === 'file')
      return state('no longer in both mods', { check: true, lost: true });
    return state('not needed now: no file in common');
  });
}

/** The rules of `now` that stopped working since `before` because what they name is gone. */
export function rulesLost(before: RuleState[], now: RuleState[]): RuleState[] {
  const worked = new Set(before.filter((s) => !s.lost).map((s) => ruleKey(s.rule)));
  return now.filter((s) => s.lost && worked.has(ruleKey(s.rule)));
}

/** The rules that keep one of the mods `moved` in the list from winning, or losing, as its new place says. */
export const rulesAgainst = (now: RuleState[], moved: string[]): RuleState[] =>
  now.filter((s) => s.against && moved.some((name) => same(name, s.rule.winner) || same(name, s.rule.loser)));

/** What is said of rules that hold against a move. */
export function againstInWords(states: RuleState[]): string {
  const [{ rule, files }] = states;
  if (states.length > 1) return `${states.length} conflict rules still decide, whatever the new order is.`;
  return `'${rule.winner}' still wins ${files} ${files === 1 ? 'file' : 'files'} over '${rule.loser}' by a rule, whatever the new order is.`;
}
/** What is said of rules that stopped working. */
export function lostInWords(states: RuleState[]): string {
  const [{ rule, says }] = states;
  return states.length > 1
    ? `${states.length} conflict rules do nothing any more: what they name is gone.`
    : `The rule ${ruleInWords(rule)} does nothing any more: ${says}.`;
}

export const ruleKey = (r: Rule) => [r.winner, r.loser, scopeOf(r), ruleWhere(r)].join('|').toLowerCase();
const contestKey = (c: Contest) => (c.inside ? `in ${c.inside.name}` : (c.gameFile ?? c.path)).toLowerCase();

/** A row of the tab: a file's is that of the mod that loses it (the Conflicts view's, with its menu). */
export interface ConflictPageRow extends ConflictRow {
  /** A rule's row. */
  rule?: Rule;
  /** A row of two mods, or of a folder both have files in. */
  pair?: { winner: string; loser: string; folder?: string };
  /** The rows of the files under it (made when asked for: there can be thousands). */
  files?: () => ConflictRow[];
}

export interface Pair {
  winner: string;
  loser: string;
  contests: Contest[];
}

/** Every two mods of which one wins files over the other, those with the most files first. */
export function pairsOf(conflicts: ModConflicts[]): Pair[] {
  const pairs = conflicts.flatMap(({ name, loses }) => {
    const by = new Map<string, Contest[]>();
    for (const c of loses) {
      const known = by.get(c.mods[0]);
      if (known) known.push(c);
      else by.set(c.mods[0], [c]);
    }
    return [...by].map(([winner, contests]) => ({ winner, loser: name, contests }));
  });
  const counted = pairs.map((pair) => ({ pair, files: fileCount(pair.contests) }));
  const names = ({ pair }: { pair: Pair }) => `${pair.winner}\n${pair.loser}`;
  return counted.sort((a, b) => b.files - a.files || names(a).localeCompare(names(b))).map(({ pair }) => pair);
}

/** The mods of the conflict that is looked at: the one that wins, and those it wins over. */
export interface Match {
  winner: string;
  losers: string[];
}
/** What a row is about; null: a mod with all its conflicts, or a heading. */
export function matchOf({ rule, pair, path, others, loses, mod }: ConflictPageRow): Match | null {
  const two = rule ?? pair;
  if (two) return { winner: two.winner, losers: [two.loser] };
  if (!path || !others?.length) return null;
  return loses ? { winner: others[0], losers: [mod] } : { winner: mod, losers: others };
}
/** `match` as it stands by now: the other way round once the other wins; null: the mods share nothing any more. */
export function matchNow({ winner, losers }: Match, pairs: Pair[]): Match | null {
  const wins = (over: string, name: string) => pairs.some((p) => p.winner === over && p.loser === name);
  const still = losers.filter((name) => wins(winner, name));
  if (still.length) return { winner, losers: still };
  return losers.length === 1 && wins(losers[0], winner) ? { winner: losers[0], losers: [winner] } : null;
}

const BY_LIST = 'by the list';
/** What decides a lost file, for the end of its row. */
function decidedBy({ decided, inside }: Contest): string {
  if (decided?.by === 'rule') return `by a rule (${ruleWhere(decided.rule)})`;
  if (decided?.by === 'plugins') return 'by plugin order';
  if (decided?.by === 'loose') return 'outside an archive';
  if (decided?.by === 'there') return "in the game's folder";
  if (decided?.by === 'list') return BY_LIST;
  if (decided?.by === 'merging') return decided.first ? 'merged first' : 'in any order';
  return inside ? "by the archives' order" : BY_LIST;
}

/** Why the one mod wins `contests` over the other, for under their names. */
export function whyItWins(contests: Contest[]): string {
  const by = [...new Set(contests.map(decidedBy))].join(', ');
  return by === BY_LIST ? 'The winner is further down the mod list.' : `${by.charAt(0).toUpperCase()}${by.slice(1)}.`;
}

export const RULES_KEY = 'rules';

/** What the tab has to show. */
export interface ConflictPage {
  rows: ConflictPageRow[];
  /** Every row that can be folded, as it is: rules open, mods closed until opened, all open in a search. */
  folded: Record<string, boolean>;
  pairs: number;
  files: number;
  /** How many rules show. */
  rules: number;
}

/** Mod `name`'s conflicts by the other mod, those it loses to first, each with its files: the Mod view's Conflicts tab. The
 *  rows are this tab's, for the same menu. */
export function modPairs(pairs: Pair[], name: string, folded: Record<string, boolean>): ConflictPageRow[] {
  const own = pairs.filter((p) => p.winner === name || p.loser === name);
  const rows: ConflictPageRow[] = [];
  for (const { winner, loser, contests } of [
    ...own.filter((p) => p.loser === name),
    ...own.filter((p) => p.winner === name),
  ]) {
    const key = `p:${winner}|${loser}`;
    // (narrow: what decides is said where it isn't the list's order)
    const says = (c: Contest) => (decidedBy(c) === BY_LIST ? undefined : decidedBy(c));
    const files = () => contests.map((c) => ({ ...contestRow(loser, c, true, key, 1, ''), aside: says(c) }));
    const wins = winner === name;
    rows.push({
      key,
      depth: 0,
      label: wins ? `Wins over ${loser}` : `Loses to ${winner}`,
      icon: wins ? 'arrow-up' : 'arrow-down',
      as: wins ? 'wins' : 'loses',
      badge: fileCount(contests),
      title: `'${winner}' wins ${fileCount(contests)} of the files it shares with '${loser}'`,
      mod: loser,
      others: [winner],
      pair: { winner, loser },
      files,
      foldable: true,
    });
    if (!folded[key]) files().forEach((row, i) => rows.push(...withValues(row, contests[i], !wins, folded, loser)));
  }
  return rows;
}

/** The tab's rows for `show` and what is searched (in the mods' names and the paths); `folds`: what the user folded. */
export function conflictPage(
  conflicts: ModConflicts[],
  states: RuleState[],
  { show, search, folds }: { show: ConflictShow; search: string; folds: Record<string, boolean> },
): ConflictPage {
  const typed = search.trim().toLowerCase();
  const found = (...texts: string[]) => !typed || texts.some((text) => text.toLowerCase().includes(typed));
  const page: ConflictPage = { rows: [], folded: {}, pairs: 0, files: 0, rules: 0 };
  const fold = (key: string, at: boolean) => (page.folded[key] = typed ? false : (folds[key] ?? at));
  const shown = states.filter(
    ({ rule, check }) => (show !== 'check' || check) && found(rule.winner, rule.loser, ruleWhere(rule)),
  );
  page.rules = shown.length;
  if (shown.length) {
    page.rows.push({
      key: RULES_KEY,
      depth: 0,
      label: 'Conflict Rules',
      icon: 'law',
      badge: shown.length,
      mod: '',
      foldable: true,
    });
    if (!fold(RULES_KEY, false))
      for (const { rule, says, check } of shown)
        page.rows.push({
          key: `rule:${ruleKey(rule)}`,
          depth: 1,
          label: `${rule.winner} over ${rule.loser}`,
          description: ruleWhere(rule),
          aside: says,
          mark: check ? { letter: '!', kind: 'warning', title: 'Does nothing as it is' } : undefined,
          title: `'${rule.winner}' wins over '${rule.loser}'\nFor: ${ruleWhere(rule)}\n${says}`,
          mod: rule.winner,
          rule,
          foldable: false,
        });
  }
  if (show === 'check') return page;
  const files = new Set<string>();
  let unnamed = 0;
  for (const pair of pairsOf(conflicts)) {
    const { winner, loser } = pair;
    const all = found(winner, loser);
    const contests = pair.contests.filter(
      (c) =>
        (show === 'all' || c.decided?.by === 'rule') &&
        (all || found(c.inside?.name ?? c.gameFile ?? c.path, c.path, ...(c.values ?? []).map((v) => v.at))),
    );
    if (!contests.length) continue;
    page.pairs++;
    for (const c of contests)
      if (c.inside && c.inside.name === null) unnamed += c.inside.files;
      else files.add(contestKey(c));
    const key = `p:${winner}|${loser}`;
    const folders = new Map<string, { path: string; contests: Contest[] }>();
    for (const c of contests) {
      const path = c.inside ? (c.inside.name ?? c.path) : (c.gameFile ?? c.path);
      const folder = path.slice(0, Math.max(path.lastIndexOf('\\'), 0));
      const known = folders.get(folder.toLowerCase());
      if (known) known.contests.push(c);
      else folders.set(folder.toLowerCase(), { path: folder, contests: [c] });
    }
    const fileRows = (of: Contest[], under: string) =>
      of.map((c) => ({
        ...contestRow(loser, c, true, under, 2, ''),
        ...(c.inside?.name === null ? {} : { description: c.inside ? `inside ${c.path}` : undefined }),
        aside: decidedBy(c),
      }));
    page.rows.push({
      key,
      depth: 0,
      label: `${winner} over ${loser}`,
      badge: fileCount(contests),
      title: `'${winner}' wins ${fileCount(contests)} of the files it shares with '${loser}'`,
      mod: loser,
      others: [winner],
      pair: { winner, loser },
      files: () => fileRows(contests, key),
      foldable: true,
    });
    if (fold(key, true)) continue;
    for (const { path, contests: inIt } of [...folders.values()].sort((a, b) => a.path.localeCompare(b.path))) {
      const under = `${key}/${path}`;
      const rows = fileRows(inIt, under);
      page.rows.push({
        key: under,
        depth: 1,
        label: path || (inIt.every((c) => c.gameFile) ? "The game's data tables" : "The game's folder"),
        icon: 'folder',
        badge: fileCount(inIt),
        mod: loser,
        others: [winner],
        // (inside archives, in merged files and between files at other paths a rule for a folder would do nothing)
        pair: {
          winner,
          loser,
          folder: path && inIt.every((c) => !c.inside && !c.merged && !(c.gameFile && c.elsewhere)) ? path : undefined,
        },
        files: () => rows,
        foldable: true,
      });
      if (!fold(under, false))
        rows.forEach((row, i) => {
          if (inIt[i].values) fold(row.key, false);
          page.rows.push(...withValues(row, inIt[i], true, page.folded));
        });
    }
  }
  page.files = files.size + unnamed;
  return page;
}
