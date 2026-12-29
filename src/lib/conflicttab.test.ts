import { describe, expect, it } from 'vitest';
import {
  againstInWords,
  conflictPage,
  lostInWords,
  matchNow,
  matchOf,
  modPairs,
  pairsOf,
  rulesAgainst,
  rulesLost,
  ruleStates,
  whyItWins,
  type ConflictPageRow,
} from './conflicttab';
import { conflictRows } from './tree';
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

describe('the conflict that is looked at', () => {
  const conflicts = [mod('A', [lost('x.ini', 'B')]), mod('B', [], [{ path: 'x.ini', mods: ['A', 'C'] }])];
  const pairs = pairsOf(conflicts);

  it('is that of a file, from either mod, of two mods, or of a rule', () => {
    const rows = conflictRows(conflicts, {});
    expect(rows.map(matchOf)).toEqual([
      null,
      null,
      { winner: 'B', losers: ['A'] },
      null,
      null,
      { winner: 'B', losers: ['A', 'C'] },
    ]);
    expect(matchOf(modPairs(pairs, 'A', {})[0])).toEqual({ winner: 'B', losers: ['A'] });
    expect(matchOf({ key: '', depth: 0, label: '', mod: 'C', foldable: false, rule: rule('C', 'A') })).toEqual({
      winner: 'C',
      losers: ['A'],
    });
  });

  it('turns round when the other mod wins, and ends with the conflict', () => {
    expect(matchNow({ winner: 'B', losers: ['A', 'C'] }, pairs)).toEqual({ winner: 'B', losers: ['A'] });
    expect(matchNow({ winner: 'A', losers: ['B'] }, pairs)).toEqual({ winner: 'B', losers: ['A'] });
    expect(matchNow({ winner: 'B', losers: ['A'] }, [])).toBeNull();
  });

  it('says why', () => {
    expect(whyItWins([lost('x.ini', 'B'), lost('y.ini', 'B')])).toBe('The winner is further down the mod list.');
    expect(whyItWins([lost('x.ini', 'B', rule('B', 'A')), lost('y.ini', 'B')])).toBe(
      'By a rule (all files), by the list.',
    );
  });
});

describe('the Conflicts tab', () => {
  const byRule = rule('A', 'C', { folder: 'data' });
  const conflicts = [
    mod('A', [lost('x.ini', 'B')], [{ path: 'data\\a.dds', mods: ['C'] }]),
    mod('B', [], [{ path: 'x.ini', mods: ['A'] }]),
    mod('C', [lost('data\\a.dds', 'A', byRule), lost('Data\\b.dds', 'A', byRule), lost('other\\c.dds', 'B')]),
  ];

  it('shows what merging leaves to one mod under its file, and no rule is for it', () => {
    const values = [
      { at: 'Helm: count', gets: '9', instead: '5' },
      { at: 'Boots: count', gets: '2', instead: '1' },
    ];
    const table: Contest = {
      ...{ path: 'a.json', gameFile: 'iteminfo.pabgb', elsewhere: [['B', 'b.json']], values },
      ...{ mods: ['B'], decided: { by: 'merging', first: true }, merged: true },
    };
    const merged = [
      mod('A', [table]),
      mod('B', [], [{ ...table, path: 'b.json', elsewhere: [['A', 'a.json']], mods: ['A'] }]),
    ];
    const page = conflictPage(merged, [], { ...all, folds: { 'p:B|A': false } });
    expect(shown(page.rows)).toEqual([
      'B over A 1',
      " The game's data tables 1",
      '  iteminfo.pabgb 2',
      '   Helm: count',
      '   Boots: count',
    ]);
    expect(page.rows[2]).toMatchObject({ aside: 'merged first', path: 'a.json', losesTo: undefined, merged: true });
    expect(page.rows[2].conflict?.file).toBe('iteminfo.pabgb');
    expect(page.rows[3].description).toBe('9, not 5');
    expect(new Set(page.rows.map((r) => r.key)).size).toBe(page.rows.length);
    const folded = conflictPage(merged, [], { ...all, folds: { 'p:B|A': false, [page.rows[2].key]: true } });
    expect(folded.rows).toHaveLength(3);
    expect(conflictPage(merged, [], { ...all, search: 'boots' }).files).toBe(1);
    const [state] = ruleStates([rule('A', 'B')], merged, list('A', 'B'));
    expect(state.says).toBe('not needed now: no file in common');
    const won = modPairs(pairsOf(merged), 'B', {});
    expect(won.map((r) => r.description)).toEqual([undefined, undefined, '9 instead of 5', '2 instead of 1']);
    expect(won[2].title).toBe('Helm: count\nThe game gets: 9\nA has: 5');
    // (of two places in one file one can go to the first mod, the other to the only one that can have it)
    const apart = [mod('A', [table, { ...table, decided: { by: 'merging', first: false } }])];
    const two = conflictPage(apart, [], { ...all, folds: { 'p:B|A': false } }).rows.map((r) => r.key);
    expect(new Set(two).size).toBe(two.length);
    // (one file of a mod's can change two tables)
    const tables = [mod('A', [table, { ...table, gameFile: 'skillinfo.pabgb' }])];
    const both = conflictPage(tables, [], { ...all, folds: { 'p:B|A': false } }).rows;
    expect(both).toHaveLength(8);
    expect(new Set(both.map((r) => r.key)).size).toBe(8);
  });

  it('offers no rule for a folder where only one for all files counts', () => {
    const apart: Contest = {
      path: 'ui\\x.dds',
      gameFile: 'ui\\cd_x.dds',
      elsewhere: [['B', 'ui\\cd_x.dds']],
      mods: ['B'],
    };
    const folderOf = (...files: Contest[]) =>
      conflictPage([mod('A', files)], [], { ...all, folds: { 'p:B|A': false } }).rows[1].pair?.folder;
    expect(folderOf(lost('ui\\a.dds', 'B'))).toBe('ui');
    expect(folderOf(lost('ui\\a.dds', 'B'), apart)).toBeUndefined();
  });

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

it("lets a rule be for packed files the list decides, never for a mod in the game's folder", () => {
  const inside = { name: 'x', files: 1 };
  const states = (by: 'list' | 'there') => {
    const conflicts = [
      mod('A', [], [{ path: 'a.pak', inside, mods: ['B'] }]),
      mod('B', [{ path: 'b.pak', inside, mods: ['A'], decided: { by } }]),
    ];
    const page = modPairs(pairsOf(conflicts), 'B', {});
    return [ruleStates([rule('B', 'A')], conflicts, list('A', 'B'))[0].says, page[1].aside];
  };
  expect(states('list')).toEqual(['another rule decides there', undefined]);
  expect(states('there')[1]).toBe("in the game's folder");
});
