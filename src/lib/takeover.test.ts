import { describe, expect, it } from 'vitest';
import { compareLists, linesOf, type Compared, type Line } from './comparelines';
import { needsMod, takeOver, takingSays, type Taken } from './takeover';
import type { Entry, PluginFile, Rule } from './types';

const list = (text: string, more: Record<string, Partial<Entry>> = {}, rules: Rule[] = []): Compared => ({
  side: {
    entries: text.split(/,\s*/).map((line, at) => {
      const name = line.slice(1).trim();
      const base = { name, isSeparator: line[0] === '#', enabled: line[0] !== '-', parts: null, version: null };
      return { ...base, priority: at + 1, ...more[name] };
    }),
    rules,
  },
  plugins: null,
});

/** The right list as the core makes it (library/take_over.rs), written as in `list`. */
function after(right: Compared, left: Compared, { mods, off }: Taken): string {
  const entries = right.side.entries.map((e) => ({ ...e }));
  const at = (name: string) => entries.findIndex((e) => e.name === name);
  off.forEach((name) => (entries[at(name)].enabled = false));
  for (const { name, moves, below } of mods) {
    entries[at(name)].enabled = left.side.entries.find((e) => e.name === name)!.enabled;
    if (moves) {
      const [entry] = entries.splice(at(name), 1);
      entries.splice(below ? at(below.name) + 1 : 0, 0, entry);
    }
  }
  return entries.map((e) => `${e.isSeparator ? '# ' : e.enabled ? '+' : '-'}${e.name}`).join(', ');
}
const take = (left: Compared, right: Compared, which: (line: Line) => boolean = () => true) => {
  const lists = compareLists(left, right);
  return takeOver(lists, linesOf(lists, false).filter(which))!;
};
const named = (name: string) => (line: Line) => line.label === name;

describe('differences taken over', () => {
  it('turn a mod on at the place the left has it, or off', () => {
    const [left, right] = [list('+A, +B, -C, +D'), list('+A, -C, +D, -B')];
    expect(after(right, left, take(left, right))).toBe('+A, +B, -C, +D');
    const other = list('+A, +C, +D, -B');
    expect(take(left, other, named('C'))).toMatchObject({ mods: [], off: ['C'] });
    expect(after(other, left, take(left, other, named('C')))).toBe('+A, -C, +D, -B');
  });

  it('move one mod, from either of its two lines, and leave the others where they are', () => {
    const [left, right] = [list('+A, +B, +C, +D, +E'), list('+B, +E, +C, +D, +A')];
    for (const place of ['from', 'to'])
      expect(
        after(
          right,
          left,
          take(left, right, (l) => l.label === 'A' && l.row?.place === place),
        ),
      ).toBe('+A, +B, +E, +C, +D');
    expect(after(right, left, take(left, right))).toBe('+A, +B, +C, +D, +E');
  });

  it('put a mod under its separator, but the order among the mods comes first', () => {
    const left = list('# One, +A, # Two, +B, +C');
    const b = (text: string) => after(list(text), left, take(left, list(text), named('B')));
    expect(b('# One, +A, # Two, +C, -B')).toBe('# One, +A, # Two, +B, +C');
    // (under Two it would stand below C, and win over it)
    expect(b('# One, +A, +C, # Two, -B')).toBe('# One, +A, +B, +C, # Two');
    const moved = [list('+X, +Y, +A, +B, +C'), list('+A, +B, +C, +X, -Y')] as const;
    // (X stands elsewhere in the right: Y goes to the top, not behind X)
    expect(after(moved[1], moved[0], take(...moved, named('Y')))).toBe('+Y, +A, +B, +C, +X');
  });

  it("use the left's version in place of the right's", () => {
    const page = { A: { nexusId: 7 }, 'A (2)': { nexusId: 7 } };
    const [left, right] = [list('+A, -A (2), +B', page), list('-A, +A (2), +B', page)];
    const taken = take(left, right);
    expect(taken).toMatchObject({ mods: [{ name: 'A', moves: true, below: null }], off: ['A (2)'] });
    expect(after(right, left, taken)).toBe('+A, -A (2), +B');
    // (one that stays as it is stands under its name in the right)
    const more = [list('+A, -A (2), +B, +C', page), list('-A, +A (2), -B, +C', page)] as const;
    expect(take(...more, named('B')).mods).toEqual([
      { name: 'B', moves: true, below: { name: 'A (2)', separator: false } },
    ]);
  });

  it('change options where the mod stands', () => {
    const variant = (v: string) => ({ A: { parts: { kind: 'variants' as const, list: [], choice: { variant: v } } } });
    const taken = take(list('+B, +A', variant('Red')), list('+B, +A', variant('Blue')));
    expect(taken.mods).toEqual([{ name: 'A', moves: false, below: null }]);
  });

  it('add and remove rules, and do nothing for lines that are the same', () => {
    const [one, two]: Rule[] = [
      { winner: 'A', loser: 'B' },
      { winner: 'B', loser: 'A' },
    ];
    const [left, right] = [list('+A, +B', {}, [one]), list('+A, +B', {}, [two])];
    expect(take(left, right)).toMatchObject({ rules: [one], without: [two], mods: [], off: [] });
    expect(take(left, right, named('A'))).toBeNull();
  });

  it('take a plugin over once its mod is there, or together with it', () => {
    const plugin = (name: string, owner: string, enabled = true) => ({ name, owner, enabled }) as PluginFile;
    const left = { ...list('+A, +B'), plugins: [plugin('a.esp', 'A'), plugin('b.esp', 'B'), plugin('c.esp', 'A')] };
    const right = { ...list('+A, -B'), plugins: [plugin('a.esp', 'A', false), plugin('c.esp', 'A')] };
    expect(take(left, right, named('b.esp'))).toBeNull();
    expect(take(left, right, named('a.esp')).plugins).toEqual([{ name: 'a.esp', moves: true, below: null }]);
    expect(take(left, right).plugins.map((p) => [p.name, p.below])).toEqual([
      ['a.esp', null],
      ['b.esp', 'a.esp'],
    ]);
    const lists = compareLists(left, right);
    const lines = linesOf(lists, false);
    expect(lines.filter((l) => needsMod(l)).map((l) => [l.label, l.needs])).toEqual([['b.esp', 'B']]);
  });

  it('leave no difference when all are taken over, whatever the lists are', () => {
    let seed = 7;
    const random = (below: number) => (seed = (seed * 48271) % 2147483647) % below;
    for (let n = 0; n < 500; n++) {
      const names = Array.from({ length: 2 + random(9) }, (_, i) => `M${i}`);
      const mixed = () =>
        names
          .map((name) => ({ name, by: random(1000), on: random(4) > 0 }))
          .toSorted((a, b) => a.by - b.by)
          .map(({ name, on }) => `${on ? '+' : '-'}${name}`);
      const separated = () => {
        const entries = mixed();
        for (const s of ['S1', 'S2', 'S3']) entries.splice(random(entries.length + 1), 0, `# ${s}`);
        return entries.join(', ');
      };
      const [left, right] = [list(separated()), list(separated())];
      const taken = takeOver(
        ...([compareLists(left, right)].map((l) => [l, linesOf(l, n % 2 > 0)])[0] as [never, never]),
      );
      if (!taken) continue;
      const now = after(right, left, taken);
      expect(compareLists(left, list(now)).mods.mods, `${right.side.entries.map((e) => e.name)} -> ${now}`).toBe(0);
    }
  });

  it('say what they do', () => {
    const lines = linesOf(compareLists(list('+A, +B, -C, +D, +E'), list('+B, -D, +C, +E, +A')), false);
    const says = (...names: string[]) =>
      takingSays(
        lines.filter((l) => names.includes(l.label)),
        'Mine',
      );
    expect([says('A'), says('C'), says('D'), says('A', 'C')]).toEqual([
      "Move to the Same Place in 'Mine'",
      "Turn Off in 'Mine'",
      "Turn On in 'Mine'",
      "Take 2 Differences Over into 'Mine'",
    ]);
  });
});
