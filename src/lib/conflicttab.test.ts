import { describe, expect, it } from 'vitest';
import {
  againstInWords,
  conflictPage,
  lostInWords,
  modPairs,
  pairsOf,
  rulesAgainst,
  rulesLost,
  ruleStates,
  type ConflictPageRow,
} from './conflicttab';
import type { Contest, Entry, ModConflicts, Rule } from './types';

const rule = (winner: string, loser: string, more: Partial<Rule> = {}): Rule => ({ winner, loser, ...more });
const lost = (path: string, to: string, by?: Rule): Contest => ({
  path,
  mods: [to],
  ...(by && { decided: { by: 'rule' as const, rule: by } }),
});
const mod = (name: string, loses: Contest[], wins: Contest[] = []): ModConflicts => ({
  name,
  loses,
  wins,
  overridden: false,
});
const list = (...names: string[]) =>
  names.map((n) => ({ name: n.replace('-', ''), enabled: !n.startsWith('-'), isSeparator: false })) as Entry[];
const shown = (rows: ConflictPageRow[]) =>
  rows.map((r) => `${' '.repeat(r.depth)}${r.label}${r.badge ? ` ${r.badge}` : ''}`);
const all = { show: 'all' as const, search: '', folds: {} };

describe('the Conflicts tab', () => {
  const byRule = rule('A', 'C', { folder: 'data' });
  const conflicts = [
    mod('A', [lost('x.ini', 'B')], [{ path: 'data\\a.dds', mods: ['C'] }]),
    mod('B', [], [{ path: 'x.ini', mods: ['A'] }]),
    mod('C', [lost('data\\a.dds', 'A', byRule), lost('Data\\b.dds', 'A', byRule), lost('other\\c.dds', 'B')]),
  ];

  it('puts the two mods with the most files first, and their files in folders', () => {
    expect(pairsOf(conflicts).map((p) => `${p.winner} ${p.loser}`)).toEqual(['A C', 'B A', 'B C']);
    const folds = { 'p:A|C': false, 'p:B|A': false };
    const page = conflictPage(conflicts, [], { ...all, folds });
    expect(shown(page.rows)).toEqual([
      'A over C 2',
      ' data 2',
      '  a.dds',
      '  b.dds',
      'B over A 1',
      " The game's folder 1",
      '  x.ini',
      'B over C 1',
    ]);
    expect([page.pairs, page.files]).toEqual([3, 4]);
    expect(page.rows[2].aside).toBe('by a rule (data)');
    expect(page.rows[0].files?.().map((r) => r.mod)).toEqual(['C', 'C']);
    expect(page.rows[5].pair?.folder).toBeUndefined();
  });

  it("shows one mod's by the other mod, those it loses to first", () => {
    const rows = modPairs(pairsOf(conflicts), 'A', { 'p:A|C': true });
    expect(shown(rows)).toEqual(['Loses to B 1', ' x.ini', 'Wins over C 2']);
    expect(rows.map((r) => r.pair && `${r.pair.winner} ${r.pair.loser}`)).toEqual(['B A', undefined, 'A C']);
    expect(modPairs(pairsOf(conflicts), 'D', {})).toEqual([]);
  });

  it('shows what is searched, opened, or only what rules decide', () => {
    const rows = (more: object) => shown(conflictPage(conflicts, [], { ...all, ...more }).rows);
    expect(rows({ search: 'B.DDS' })).toEqual(['A over C 1', ' Data 1', '  b.dds']);
    expect(rows({ show: 'rules' })).toEqual(['A over C 2']);
    expect(rows({ show: 'check' })).toEqual([]);
    expect(rows({ search: 'nothing' })).toEqual([]);
  });

  it('says how each rule stands', () => {
    const third = [mod('A', [lost('t.dds', 'B')]), mod('C', [lost('t.dds', 'B')]), mod('B', [])];
    const says = (rules: Rule[], of = conflicts, entries = list('A', 'B', 'C', '-Off')) =>
      ruleStates(rules, of, entries).map((s) => `${s.check ? '! ' : ''}${s.says}`);
    expect(says([byRule])).toEqual(['2 files']);
    expect(says([byRule], conflicts, list('C', 'B', 'A'))).toEqual(['2 files, as the list has it now too']);
    expect(says([rule('A', 'Gone'), rule('Off', 'A')])).toEqual(["! 'Gone' isn't here", "waits: 'Off' is off"]);
    expect(says([rule('A', 'B'), rule('b', 'a')])).toEqual(
      Array(2).fill('! another rule says the opposite, so neither counts'),
    );
    expect(says([rule('C', 'A')])).toEqual(['! another rule decides there']);
    expect(says([rule('A', 'C', { folder: 'dat' })])).toEqual(['! no longer in both mods']);
    expect(says([rule('A', 'C')], third)).toEqual(['not needed now: a third mod wins there']);
  });

  it('tells which rules stopped working, and which hold against a move', () => {
    const states = (of: ModConflicts[], entries: Entry[]) => ruleStates([byRule], of, entries);
    const before = states(conflicts, list('A', 'B', 'C'));
    expect(rulesLost(before, before)).toEqual([]);
    const now = states([], list('A', 'B', 'C'));
    expect(rulesLost(before, now)).toEqual(now);
    expect(rulesLost(now, now)).toEqual([]);
    expect(lostInWords(now)).toBe("The rule 'A' wins over 'C' (data) does nothing any more: no longer in both mods.");
    expect(rulesLost(before, states([], list('A', '-C')))).toEqual([]);
    expect(rulesAgainst(before, ['B'])).toEqual([]);
    expect(againstInWords(rulesAgainst(before, ['c']))).toMatch(/^'A' still wins 2 files over 'C' by a rule/);
    expect(rulesAgainst(states(conflicts, list('C', 'A')), ['C'])).toEqual([]);
  });

  it('is quick with ten thousand files', () => {
    const many = Array.from({ length: 10_000 }, (_, n) => lost(`data\\${n % 200}\\${n}.dds`, 'A', byRule));
    const start = performance.now();
    const of = [mod('C', many)];
    const page = conflictPage(of, ruleStates([byRule], of, list('A', 'C')), { ...all, folds: { 'p:A|C': false } });
    expect(page.rows.length).toBe(10_203);
    expect(performance.now() - start).toBeLessThan(1000);
  });
});
