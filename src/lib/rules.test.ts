import { describe, expect, it } from 'vitest';
import {
  aboutTheSame,
  changesInWords,
  firstFolder,
  opposite,
  rivalsOf,
  ruleFolders,
  ruleWhere,
  scopeOf,
} from './rules';
import type { Contest, Rule, RuleFile } from './types';

const rule = (more: Partial<Rule> = {}): Rule => ({ winner: 'Alpha', loser: 'Gamma', ...more });
const file = (path: string, more: Partial<RuleFile> = {}): RuleFile => ({
  path,
  decided: 'list',
  shared: true,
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

  it('says what a rule changes, also when that is nothing', () => {
    expect(changesInWords(rule(), [file('a'), file('b', { after: 'Gamma' })])).toBe(
      '1 file would come from another mod:',
    );
    expect(changesInWords(rule(), [])).toMatch(/no file in common/);
    expect(changesInWords(rule(), [file('a', { before: 'Alpha' })])).toMatch(/^Nothing changes now/);
    expect(changesInWords(rule(), [file('a', { decided: 'plugins', after: 'Gamma' })])).toMatch(/order of its plugins/);
  });
});
