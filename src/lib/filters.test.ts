import { describe, expect, it } from 'vitest';
import { bestFirst, matchesFuzzy } from './filters';

/** The label with what matched in brackets; null: no match. */
const marked = (query: string, label: string): string | null => {
  const found = matchesFuzzy(query, label);
  return (
    found && found.reduceRight((s, m) => `${s.slice(0, m.start)}[${s.slice(m.start, m.end)}]${s.slice(m.end)}`, label)
  );
};

describe('matchesFuzzy', () => {
  it('finds the query as one piece, whatever its case', () => {
    expect(marked('add', 'Add a Game...')).toBe('[Add] a Game...');
    expect(marked('GAME', 'Add a Game...')).toBe('Add a [Game]...');
    expect(marked('games', 'Add a Game...')).toBeNull();
  });
  it("finds the initials of the label's words", () => {
    expect(marked('aag', 'Add a Game...')).toBe('[A]dd [a] [G]ame...');
    expect(marked('opgr', 'Open Profile')).toBeNull();
  });
  it('takes * as anything and every other sign as itself', () => {
    expect(marked('a*game', 'Add a Game...')).toBe('[Add a Game]...');
    expect(marked('game...', 'Add a Game...')).toBe('Add a [Game...]');
    expect(marked('(toml)', 'Open Settings (TOML)')).toBe('Open Settings [(TOML)]');
    expect(marked('.', 'Home')).toBeNull();
  });
});

it('finds rows by their other words too, after those whose label matches', () => {
  const rows = [
    { label: 'Play Without Mods', also: 'Play Vanilla' },
    { label: 'Vanilla Check' },
    { label: 'Settings' },
  ];
  expect(bestFirst('vanilla', rows).map((r) => r.label)).toEqual(['Vanilla Check', 'Play Without Mods']);
  expect(bestFirst('play', rows).map((r) => r.label)).toEqual(['Play Without Mods']);
  expect(bestFirst('', rows)).toHaveLength(3);
});
