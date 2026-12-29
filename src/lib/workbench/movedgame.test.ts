import { expect, test } from 'vitest';
import { movedTabId } from './movedgame.ts';

test('a saved tab follows its game, whatever kind it is, and no other game', () => {
  const to = (tab: string) => movedTabId(tab, 'aa/Skyrim', 'bb/Skyrim');
  expect(to('profile:aa/Skyrim|Default')).toBe('profile:bb/Skyrim|Default');
  expect(to('nexus:aa/Skyrim')).toBe('nexus:bb/Skyrim');
  expect(to('file:mod:aa/Skyrim:A Mod:a\\b.ini')).toBe('file:mod:bb/Skyrim:A Mod:a\\b.ini');
  expect(to('collection:aa/Skyrim|xyz')).toBe('collection:bb/Skyrim|xyz');
  expect(to('profile:aa/Skyrim Special Edition|Default')).toBe('profile:aa/Skyrim Special Edition|Default');
  expect(to('home')).toBe('home');
});
