import { describe, expect, it } from 'vitest';
import { launchProblem, libraryIfTwo, movedTo, ordered, playedText, stepView } from './home';
import type { HomeGame } from './types';

const game = (name: string, lastPlayed: number | null) =>
  ({ game: { id: `lib/${name}`, name }, lastPlayed }) as unknown as HomeGame;
const names = (games: HomeGame[]) => games.map((g) => g.game.name);

describe('the Home page', () => {
  const games = [game('Cyberpunk', null), game('Witcher', 20), game('Crimson', 30), game('Alba', null)];

  it('orders the games', () => {
    expect(names(ordered(games, 'recent', []))).toEqual(['Crimson', 'Witcher', 'Alba', 'Cyberpunk']);
    expect(names(ordered(games, 'alphabetical', []))).toEqual(['Alba', 'Crimson', 'Cyberpunk', 'Witcher']);
    // (games the user's order doesn't know: after it; ids of games gone: nothing)
    const custom = ['lib/Gone', 'lib/Witcher', 'lib/Cyberpunk'];
    expect(names(ordered(games, 'custom', custom))).toEqual(['Witcher', 'Cyberpunk', 'Alba', 'Crimson']);
  });

  it('says why a game cannot be launched', () => {
    const game = { id: 'lib/Alba', name: 'Alba', install: 'D:\\Alba', supported: true };
    expect(launchProblem(game, [])).toBeUndefined();
    expect(launchProblem(game, ['lib/Alba'])).toBe('Alba is running');
    expect(launchProblem(game, ['lib/Alba'], ['lib/Alba'])).toMatch('Steam is starting Alba.');
    expect(launchProblem({ ...game, install: null }, [])).toMatch("isn't installed");
    expect(launchProblem({ ...game, supported: false }, [])).toMatch("doesn't know how to start Alba");
  });

  it('moves a game into a gap', () => {
    expect(movedTo(['a', 'b', 'c'], 0, 3)).toEqual(['b', 'c', 'a']);
    expect(movedTo(['a', 'b', 'c'], 2, 0)).toEqual(['c', 'a', 'b']);
    expect(movedTo(['a', 'b', 'c'], 1, 1)).toEqual(['a', 'b', 'c']);
    expect(movedTo(['a', 'b', 'c'], 1, 2)).toEqual(['a', 'b', 'c']);
  });

  it('says when a game was played in calendar days', () => {
    const now = new Date(2026, 11, 15, 0, 30);
    const at = (year: number, month: number, day: number, hour: number) =>
      new Date(year, month, day, hour).getTime() / 1000;
    expect(playedText(null, now)).toBe('Never played');
    expect(playedText(at(2026, 11, 15, 0), now)).toBe('Played today');
    expect(playedText(at(2026, 11, 14, 23), now)).toBe('Played yesterday');
    expect(playedText(at(2026, 11, 5, 12), now)).toBe('Played 10 days ago');
    expect(playedText(at(2025, 0, 2, 12), now)).toMatch(/^Played on .*2025/);
  });

  it('steps through the views and stays at the ends', () => {
    expect(stepView('banners', 1)).toBe('covers');
    expect(stepView('banners', -1)).toBe('banners');
    expect(stepView('covers', 5)).toBe('list');
  });
});

it('names the library of a game that is in two', () => {
  const game = (id: string, name: string, library: string) => ({ id, name, library });
  const games = [game('a/Alba', 'Alba', 'C:\\A'), game('b/Alba', 'Alba', 'D:\\B'), game('a/Cole', 'Cole', 'C:\\A')];
  expect(games.map((g) => libraryIfTwo(g, games))).toEqual(['C:\\A', 'D:\\B', undefined]);
});
