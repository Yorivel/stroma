import { describe, expect, it } from 'vitest';
import { compare, longestRising, type Side } from './compare';
import type { Choice, Entry, Rule } from './types';

/** A list written as `+On`, `-Off`, `# Separator`. */
const list = (text: string, more: Record<string, Partial<Entry>> = {}): Side => ({
  entries: text.split(/,\s*/).map((line) => {
    const name = line.slice(1).trim();
    return { name, isSeparator: line[0] === '#', enabled: line[0] !== '-', parts: null, ...more[name] } as Entry;
  }),
});
const parts = (choice: Choice): Partial<Entry> => ({ parts: { kind: 'modules', list: [], choice } });
/** The rows as `left|right: how they differ`. */
const shown = (left: Side, right: Side) =>
  compare(left, right).rows.map(
    (r) => `${r.left?.name ?? ''}|${r.right?.name ?? ''}${r.differs.length ? `: ${r.differs.join(' ')}` : ''}`,
  );

describe('two profiles compared', () => {
  it('finds none between a list and itself', () => {
    const same = compare(list('+A, # Looks, +B, -C'), list('+a, # Looks, +B, -C'));
    expect([same.mods, same.rules]).toEqual([0, { left: [], right: [] }]);
    expect(same.rows.every((r) => !r.differs.length)).toBe(true);
    expect(compare({ entries: [] }, { entries: [] }).rows).toEqual([]);
  });

  it('marks what is on in one of them only, where that one has it', () => {
    expect(shown(list('+A, +B, -C, +D'), list('+A, -B, +C, +D'))).toEqual(['A|A', 'B|B: left', 'C|C: right', 'D|D']);
  });

  it('leaves out what is off in both, wherever it stands', () => {
    expect(shown(list('-X, +A, +B'), list('+A, +B, -X'))).toEqual(['A|A', 'B|B']);
  });

  it('marks only the mod that moved, not those that got another number', () => {
    const [before, after] = [list('+A, +B, +C, +D, +E'), list('+B, +C, +D, +A, +E')];
    expect(shown(before, after)).toEqual(['A|: moved', 'B|B', 'C|C', 'D|D', '|A: moved', 'E|E']);
    const { counts, mods, rows } = compare(before, after);
    expect([counts.moved, mods, rows.map((r) => r.place).filter(Boolean)]).toEqual([1, 1, ['from', 'to']]);
  });

  it('takes two versions of one mod for one difference, also when it moved', () => {
    const page = { A: { nexusId: 7 }, 'A (2)': { nexusId: 7 } };
    expect(shown(list('+A, -A (2), +B', page), list('-A, +A (2), +B', page))).toEqual(['A|A (2): version', 'B|B']);
    const moved = compare(list('+A, -A (2), +B, +C', page), list('-A, +B, +C, +A (2)', page));
    expect([moved.mods, moved.counts]).toEqual([1, { left: 0, right: 0, moved: 1, version: 1, parts: 0 }]);
    // (another page's mod of nearly the same name)
    const other = { A: { nexusId: 7 }, 'A (2)': { nexusId: 8 } };
    expect(compare(list('+A, -A (2)', other), list('-A, +A (2)', other)).counts).toMatchObject({ left: 1, right: 1 });
    // (nothing says which of the two it is)
    expect(compare(list('+A, -A (2), -A (3)'), list('-A, +A (2), +A (3)')).counts).toMatchObject({ version: 0 });
  });

  it('compares the modules and variants of what is on in both', () => {
    const with_ = (choice: Choice, on = '+') => list(`${on}A`, { A: parts(choice) });
    const [red, blue] = [{ modules: ['Red', 'Extra'] }, { modules: ['Blue'] }];
    expect(shown(with_(red), with_(blue))).toEqual(['A|A: parts']);
    expect(shown(with_(red), with_({ modules: ['extra', 'red'] }))).toEqual(['A|A']);
    expect(shown(with_({ variant: 'Red' }), with_({ variant: 'Blue' }))).toEqual(['A|A: parts']);
    expect(compare(with_(red, '-'), with_(blue, '-')).mods).toBe(0);
  });

  it('shows a separator once, and one that only one of them has on its side', () => {
    expect(shown(list('# Old, +A, # Looks, +B'), list('+A, # Looks, +B, # New'))).toEqual([
      'Old|',
      'A|A',
      'Looks|Looks',
      'B|B',
      '|New',
    ]);
  });

  it('keeps a mod under its separator, also when the separator stands elsewhere', () => {
    expect(shown(list('+A, # Looks, +B'), list('+A, # Looks, -B, +C'))).toEqual(['A|A', 'Looks|Looks', 'B|B: left']);
    expect(shown(list('# Looks, +A, +B'), list('+A, +B, # Looks'))).toEqual(['A|A', 'B|B', 'Looks|Looks']);
    expect(shown(list('+A, +B, # Looks'), list('# Looks, +A, +B'))).toEqual(['Looks|Looks', 'A|A', 'B|B']);
  });

  it('names the rules only one of them has', () => {
    const rule = (winner: string, loser: string, more: Partial<Rule> = {}): Rule => ({ winner, loser, ...more });
    const left = { entries: [], rules: [rule('A', 'B'), rule('C', 'D')] };
    const right = { entries: [], rules: [rule('a', 'b'), rule('C', 'D', { folder: 'textures' })] };
    expect(compare(left, right).rules).toEqual({ left: [left.rules[1]], right: [right.rules[1]] });
  });

  it('keeps every mod that is on, once or with both its places, in long lists too', () => {
    const names = Array.from({ length: 1500 }, (_, i) => `Mod ${i}`);
    const turned = [...names.slice(700), ...names.slice(0, 700)];
    const [a, b] = [names, turned].map((n) => list(n.map((name) => `+${name}`).join(',')));
    const { rows, counts } = compare(a, b);
    expect(counts.moved).toBe(700);
    expect(rows).toHaveLength(1500 + 700);
    expect(rows.flatMap((r) => (r.right ? [r.right.name] : []))).toEqual(turned);
    expect(rows.flatMap((r) => (r.left ? [r.left.name] : []))).toEqual(names);
  });
});

it('finds the longest part that only rises', () => {
  expect(longestRising([3, 1, 2, 5, 4, 6], (n) => n)).toEqual([1, 2, 4, 6]);
  expect(longestRising([], Number)).toEqual([]);
});
