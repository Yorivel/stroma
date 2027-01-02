import { describe, expect, it } from 'vitest';
import { changesOf, compareLists, differences, folded, inWords, linesOf, nextChange, summary } from './comparelines';
import type { Compared, Half, Line } from './comparelines';
import type { Entry, PluginFile, Rule } from './types';

/** A profile written as `+On`, `-Off`, `# Separator`. */
const list = (text: string, more: Record<string, Partial<Entry>> = {}, rules: Rule[] = []): Compared => {
  let place = 0;
  const entries = text.split(/,\s*/).map((line) => {
    const name = line.slice(1).trim();
    const isSeparator = line[0] === '#';
    const priority = isSeparator ? null : ++place;
    return { name, isSeparator, enabled: line[0] !== '-', parts: null, version: null, priority, ...more[name] };
  });
  return { side: { entries, rules }, plugins: null };
};
const mods = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, n) => `+M${from + n}`).join(', ');
const half = (h?: Half) =>
  h ? `${{ removed: '-', added: '+', moved: '~' }[h.mark!] ?? ''}${h.name}${h.says ? ` (${h.says})` : ''}` : '';
const shown = (lines: Line[]) =>
  lines.map((l) => (l.left || l.right ? [half(l.left), half(l.right)].join('|') : l.label));

describe("the comparison's lines", () => {
  const [left, right] = [list('+A, +B, -C, +D'), list('+A, -B, +C, +D')];

  it('shows a mod that is on in one side there only', () => {
    expect(shown(linesOf(compareLists(left, right), false))).toEqual(['A|A', '-B|', '|+C', 'D|D']);
    expect(shown(linesOf(compareLists(left, right), true))).toEqual(['|A', '-B|', '|+C', '|D']);
  });

  it('says where a mod moved, and in one list shows it only where it is now', () => {
    const lists = compareLists(list('+A, +B, +C, +D'), list('+B, +C, +D, +A'));
    expect(shown(linesOf(lists, false))).toEqual(['~A (to 4)|', 'B|B', 'C|C', 'D|D', '|~A (from 1)']);
    const one = linesOf(lists, true);
    expect(shown(one)).toEqual(['|B', '|C', '|D', '|~A (from 1)']);
    expect(inWords(one[3], ['Old', 'New'])).toBe('A: moved down, from 1');
  });

  it('puts what both have differently side by side, or under each other', () => {
    const choice = (...modules: string[]) => ({
      A: { version: '1.0', parts: { kind: 'modules' as const, list: [], choice: { modules } } },
    });
    const lists = compareLists(list('+A, +B', choice('Hats', 'Boots')), list('+A, +B', choice('hats')));
    expect(shown(linesOf(lists, false))).toEqual(['-A (with Boots)|+A (without Boots)', 'B|B']);
    const one = linesOf(lists, true);
    expect(shown(one)).toEqual(['-A (with Boots)|', '|+A (without Boots)', '|B']);
    expect(new Set(one.map((l) => l.key)).size).toBe(3);
  });

  it('has the rules and plugins under headings of their own, and only when they differ', () => {
    const rule: Rule = { winner: 'A', loser: 'B' };
    const plugin = (name: string, enabled = true) => ({ name, enabled }) as PluginFile;
    const withPlugins = (of: Compared, ...plugins: PluginFile[]) => ({ ...of, plugins });
    const lists = compareLists(
      withPlugins(list('+A, +B'), plugin('a.esp'), plugin('b.esp')),
      withPlugins(list('+A, +B', {}, [rule]), plugin('a.esp'), plugin('c.esp')),
    );
    expect(shown(linesOf(lists, false))).toEqual([
      ...['A|A', 'B|B', 'Plugins', 'a.esp|a.esp', '-b.esp|', '|+c.esp'],
      ...['Conflict Rules', "|+'A' wins over 'B' (all files)"],
    ]);
    expect([differences(lists), summary(lists)]).toEqual([3, ['2 plugins', '1 rule']]);
    const same = compareLists(withPlugins(left, plugin('a.esp')), withPlugins(left, plugin('A.esp')));
    expect([shown(linesOf(same, false)), summary(same)]).toEqual([['A|A', 'B|B', 'D|D'], []]);
  });

  it('folds what is the same, but for a few lines around a change and its separator', () => {
    const [before, after] = [
      `# Top, ${mods(1, 20)}, +X, ${mods(21, 30)}`,
      `# Top, ${mods(1, 20)}, -X, ${mods(21, 30)}`,
    ];
    const lines = linesOf(compareLists(list(before), list(after)), false);
    const shut = folded(lines, new Set());
    const around = ['M18|M18', 'M19|M19', 'M20|M20', '-X|', 'M21|M21', 'M22|M22', 'M23|M23'];
    expect(shown(shut)).toEqual(['Top|Top', '17 unchanged mods', ...around, '7 unchanged mods']);
    expect(folded(lines, new Set([shut[1].key]))).toHaveLength(1 + 20 + 1 + 3 + 1);
  });

  it("keeps the mods folded beside another section's change", () => {
    const rule: Rule = { winner: 'M1', loser: 'M2' };
    const lists = compareLists(list(mods(1, 9)), list(mods(1, 9), {}, [rule]));
    const shut = shown(folded(linesOf(lists, false), new Set()));
    expect(shut).toEqual(['9 unchanged mods', 'Conflict Rules', "|+'M1' wins over 'M2' (all files)"]);
  });

  it('folds nothing for one or two lines, and all of two lists that are the same', () => {
    const near = compareLists(list(`+X, ${mods(1, 5)}`), list(`-X, ${mods(1, 5)}`));
    expect(folded(linesOf(near, false), new Set()).some((l) => l.kind === 'fold')).toBe(false);
    const same = compareLists(list(`# Top, ${mods(1, 9)}`), list(`# Top, ${mods(1, 9)}`));
    expect(shown(folded(linesOf(same, false), new Set()))).toEqual(['9 unchanged mods']);
  });

  it('goes from change to change, those together as one, and round', () => {
    const lines = linesOf(compareLists(list('+A, +B, +C, +D, +E'), list('+A, -B, -C, +D, -E')), false);
    expect(changesOf(lines)).toEqual([
      { first: 1, last: 2 },
      { first: 4, last: 4 },
    ]);
    const walk = (by: 1 | -1, ...from: number[]) => from.map((at) => nextChange(lines, at, by));
    expect(walk(1, -1, 1, 2, 4)).toEqual([1, 4, 4, 1]);
    expect(walk(-1, -1, 1, 2, 4)).toEqual([4, 4, 4, 1]);
    expect(nextChange([], -1, 1)).toBeNull();
  });
});
