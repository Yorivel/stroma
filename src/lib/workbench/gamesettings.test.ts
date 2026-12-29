import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

import type { Game, Profile } from '#lib/types.ts';
import { elsewhere, gameSettings, type GameSettingsHost } from './gamesettings';

const game = { id: 'lib/Alba', name: 'Alba', color: null, outside: 'off' } as Game;
const profile = { name: 'Default', main: true, own: [{ kind: 'saves', on: false, kept: false }] } as unknown as Profile;
const host = (change: Partial<GameSettingsHost> = {}) =>
  ({
    game,
    profile,
    running: false,
    downloads: { folder: 'D:\\Alba', chosen: false },
    colored: true,
    artwork: '#c0a080',
    setColor: vi.fn(),
    toggleOutside: vi.fn(),
    chooseDownloads: vi.fn(),
    makeMain: vi.fn(),
    ...change,
  }) as unknown as GameSettingsHost;
const row = (h: GameSettingsHost, key: string) => gameSettings(h).find((s) => s.key === key);

describe("the open game's settings", () => {
  it('leaves out what the game has no use for', () => {
    const keys = gameSettings(host()).map((s) => s.key);
    expect(keys).toEqual(['game-color', 'game-outside', 'game-downloads', 'profile-saves', 'profile-main']);
    const bare = gameSettings(
      host({ game: { ...game, outside: 'unsupported' } as Game, profile: { ...profile, own: [] } }),
    );
    expect(bare.map((s) => s.key)).toEqual(['game-color', 'game-downloads', 'profile-main']);
  });

  it('can be put back once it is set otherwise than it comes, and only then', () => {
    expect(gameSettings(host()).filter((s) => s.reset)).toEqual([]);
    const h = host({
      game: { ...game, color: '#123456', outside: 'on' },
      downloads: { folder: 'E:\\', chosen: true },
    });
    for (const key of ['game-color', 'game-outside', 'game-downloads']) row(h, key)!.reset!();
    expect(h.setColor).toHaveBeenCalledWith(null);
    expect(h.toggleOutside).toHaveBeenCalledOnce();
    expect(h.chooseDownloads).toHaveBeenCalledWith(true);
  });

  it("says why something can't be changed, and that a color doesn't show", () => {
    expect(row(host(), 'profile-main')!.disabled).toMatch(/another profile/);
    expect(row(host({ profile: { ...profile, main: false } }), 'profile-main')!.disabled).toBeUndefined();
    expect(row(host({ running: true }), 'profile-saves')!.disabled).toMatch(/^Alba is running/);
    expect(row(host(), 'game-color')!.hint).toBeUndefined();
    expect(row(host({ colored: false }), 'game-color')!.hint!.label).toBe('Turn On');
  });
});

it('names only the ways that are there now', () => {
  const none = () => {};
  const keys = elsewhere({ storage: none, adult: none }).map((s) => s.key);
  expect(keys).toEqual(['elsewhere-storage', 'elsewhere-adult']);
  expect(elsewhere({ openGame: none, storage: none, adult: none })[0].key).toBe('elsewhere-game');
  expect(
    elsewhere({ modList: none, columns: none, output: none, withoutMods: none, storage: none, adult: none }).length,
  ).toBe(6);
});
