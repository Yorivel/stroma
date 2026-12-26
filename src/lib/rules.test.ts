import { describe, expect, it } from 'vitest';
import {
  aboutTheSame,
  movedFiles,
  changesInWords,
  firstFolder,
  opposite,
  rivalsOf,
  ruleFolders,
  ruleWhere,
  rulePicks,
  rulesChanged,
  scopeOf,
} from './rules';
import type { Contest, Rule, RuleFile } from './types';

const rule = (more: Partial<Rule> = {}): Rule => ({ winner: 'Alpha', loser: 'Gamma', ...more });
const file = (path: string, more: Partial<RuleFile> = {}): RuleFile => ({
  path,
  decided: 'list',
  shared: true,
  covered: true,
  before: 'Gamma',
  after: 'Alpha',
  ...more,
});

describe('conflict rules', () => {
  it('says where a rule counts', () => {
    const all = [rule(), rule({ folder: 'textures\\sky' }), rule({ file: 'a.dds' }), rule({ archives: true })];
    expect(all.map(scopeOf)).toEqual(['mod', 'folder', 'file', 'archives']);
    expect(all.map(ruleWhere)).toEqual(['all files', 'textures\\sky', 'a.dds', 'inside archives']);
  });

  it('knows the rule that says the opposite', () => {
    const known = [rule({ folder: 'Textures' }), rule({ winner: 'gamma', loser: 'ALPHA' })];
    expect(opposite(known, rule())).toBe(known[1]);
    expect(opposite(known, rule({ folder: 'textures' }))).toBeUndefined();
    expect(aboutTheSame(known[0], rule({ folder: 'textures' }))).toBe(true);
    expect(aboutTheSame(known[0], rule({ file: 'textures' }))).toBe(false);
  });

  it('offers the folders of the shared files, and starts with the nearest', () => {
    const files = [file('Data\\sky\\a.dds'), file('data\\sky\\b.dds'), file('data\\c.dds'), file('top.ini')];
    const found = ruleFolders(files);
    expect(firstFolder(found, 'data\\sky\\a.dds')).toBe('Data\\sky');
    expect(firstFolder(found)).toBe('Data');
    expect(firstFolder(ruleFolders(files.slice(0, 2)))).toBe('Data\\sky');
    expect(firstFolder([])).toBe('');
    expect(ruleFolders([...files, file('x\\in.archive', { decided: 'archives' })])).toEqual([
      { path: 'Data', files: 3 },
      { path: 'Data\\sky', files: 2 },
    ]);
  });

  it('lists the mods another shares files with, those it loses to first', () => {
    const contest = (...mods: string[]): Contest => ({ path: 'a', mods });
    const conflicts = [
      { name: 'Beta', wins: [contest('Alpha')], loses: [contest('Gamma'), contest('Game Output')], overridden: false },
    ];
    expect(rivalsOf('Beta', conflicts, 'Game Output')).toEqual(['Gamma', 'Alpha']);
    expect(rivalsOf('Other', conflicts, 'Game Output')).toEqual([]);
  });

  it('offers the rules of another profile, but for those this one has', () => {
    const own = [rule(), rule({ file: 'a.dds' })];
    const theirs = [rule(), rule({ winner: 'Gamma', loser: 'Alpha', file: 'A.dds' }), rule({ loser: 'Other' })];
    const picks = rulePicks([...theirs, rule({ folder: 'x' })], own, ['alpha', 'gamma']);
    expect(picks.map((p) => [p.label, p.picked, p.description])).toEqual([
      ['Gamma over Alpha', false, "A.dds · takes the place of 'Alpha' over 'Gamma'"],
      ['Alpha over Other', false, "all files · 'Other' not installed"],
      ['Alpha over Gamma', true, 'x'],
    ]);
  });

  it('says what undoing did to the rules', () => {
    const [all, one] = [rule(), rule({ file: 'a.dds' })];
    expect(rulesChanged([all], [all])).toBe('');
    expect(rulesChanged([], [all])).toBe("Undone: the rule 'Alpha' wins over 'Gamma' (all files) counts again.");
    expect(rulesChanged([all], [one], true)).toMatch(/^Redone: .*a\.dds\) counts again, .*all files\) is gone\.$/);
    expect(rulesChanged([all, one], [])).toBe('Undone: 2 rules are gone.');
  });

  it('lists files an archive has no names for as one line', () => {
    const pack = file('a.archive', { decided: 'archives' });
    const moved = movedFiles([pack, pack, file('b'), file('c', { after: 'Gamma' }), { ...pack, before: 'Beta' }]);
    expect(moved.map((f) => [f.path, f.before, f.count])).toEqual([
      ['a.archive', 'Gamma', 2],
      ['b', 'Gamma', 1],
      ['a.archive', 'Beta', 1],
    ]);
    expect(new Set(moved.map((f) => f.key)).size).toBe(3);
  });

  it('says what a rule changes, also when that is nothing', () => {
    expect(changesInWords(rule(), [file('a'), file('b', { after: 'Gamma' })])).toBe(
      '1 file would come from another mod:',
    );
    expect(changesInWords(rule(), [])).toMatch(/no file in common/);
    const says = (more: Partial<RuleFile>) => changesInWords(rule(), [file('a', { after: 'Gamma', ...more })]);
    expect(says({ before: 'Alpha', after: 'Alpha' })).toMatch(/wins there already/);
    expect(says({ covered: false })).toMatch(/no file in common there/);
    expect(says({})).toMatch(/another rule decides/);
    expect(changesInWords(rule(), [file('a', { decided: 'plugins', after: 'Gamma' })])).toMatch(/order of its plugins/);
  });
});
