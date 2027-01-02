import { describe, expect, it } from 'vitest';
import { CompareTabs, pairOf, renamed, tabId } from './comparetabs.svelte';
import { valueOf } from '#lib/loaded.ts';
import type { GameView } from '#lib/types.ts';

const PAIR = { game: 'dev/Game', left: 'One', right: 'Two' };
const GAMES = [{ id: 'dev/Game', name: 'Game' }];
const view = (name: string, on: boolean) =>
  ({
    entries: [{ name: 'A', isSeparator: false, enabled: on, priority: 1, version: null, parts: null }],
    profiles: [{ name, locked: name === 'One' }],
  }) as unknown as GameView;

describe('the tabs that compare two profiles', () => {
  it('have the two profiles in their id, and come back from it while the game is there', () => {
    const id = tabId(PAIR);
    expect(pairOf(id)).toEqual(PAIR);
    expect([pairOf('profile:dev/Game|One'), pairOf('compare:dev/Game|One')]).toEqual([null, null]);
    const tabs = new CompareTabs({ readView: () => Promise.reject(Error()), readPlugins: () => Promise.resolve(null) });
    expect(tabs.restored(id, GAMES)).toMatchObject({ id, label: 'One ↔ Two', description: 'Game' });
    expect(tabs.restored(id, [])).toBeNull();
  });

  it('follow a renamed profile and a moved game, and leave other tabs alone', () => {
    const id = tabId(PAIR);
    expect(pairOf(renamed(id, 'dev/Game', { old: 'Two', name: 'Three' }))).toEqual({ ...PAIR, right: 'Three' });
    expect(pairOf(renamed(id, 'dev/Game', { to: 'games/Game' }))).toEqual({ ...PAIR, game: 'games/Game' });
    expect(renamed(id, 'dev/Other', { old: 'Two', name: 'Three' })).toBe(id);
    expect(renamed('home', 'dev/Game', { to: 'x' })).toBe('home');
  });

  it('compare with the selected one: another of the same game', () => {
    const tabs = new CompareTabs({ readView: () => Promise.reject(Error()), readPlugins: () => Promise.resolve(null) });
    expect(tabs.canCompare('dev/Game', 'Two')).toBe(false);
    tabs.selected = { game: 'dev/Game', profile: 'One' };
    const can = ['one', 'Two'].map((name) => tabs.canCompare('dev/Game', name));
    expect([...can, tabs.canCompare('dev/Other', 'Two')]).toEqual([false, true, false]);
    tabs.profileChanged('dev/Game', 'One', 'First');
    expect(tabs.selected).toEqual({ game: 'dev/Game', profile: 'First' });
    tabs.profileChanged('dev/Game', 'First');
    expect(tabs.selected).toBeNull();
  });

  it('read both profiles, say why when one of them fails, and keep the last answer asked for', async () => {
    const id = tabId(PAIR);
    let fails = true;
    const tabs = new CompareTabs({
      readView: (_, name) =>
        fails ? Promise.reject(Error('it is gone')) : Promise.resolve(view(name, name === 'One')),
      readPlugins: () => Promise.resolve(null),
    });
    await tabs.load(id);
    expect(tabs.read[id]).toMatchObject({ state: 'failed', why: 'Error: it is gone' });
    fails = false;
    await Promise.all([tabs.load(id), tabs.load(id)]);
    const shown = valueOf(tabs.read[id])!;
    expect([shown.lists.mods.counts.left, shown.left.locked, shown.right.locked]).toEqual([1, true, false]);
  });
});
