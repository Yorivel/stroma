import { describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({ asked: [] as string[] }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (command: string, { game }: { game: string }) => {
    core.asked.push(`${command} ${game}`);
    return command === 'plugin_files' ? { advised: true, plugins: [] } : { plugins: [[`${game}.esp`, []]] };
  },
}));

import { valueOf } from '#lib/loaded.ts';
import type { GameView, PluginsList } from '#lib/types.ts';
import { LootMessages } from './lootmessages.svelte';

describe("LOOT's messages", () => {
  it('keeps those of a game beside apart from the open one, and reads them again only with a new list', async () => {
    const loot = new LootMessages();
    await loot.load({ game: 'X', profile: 'P' }, {} as PluginsList);
    const view = {} as GameView;
    await loot.loadBeside({ game: 'Y', profile: 'Q' }, view);
    await loot.loadBeside({ game: 'Y', profile: 'Q' }, view);
    expect(Object.keys(loot.byPlugin)).toEqual(['X.esp']);
    expect(valueOf(loot.beside.Y)?.advice?.plugins).toEqual([['Y.esp', []]]);
    expect(core.asked).toEqual(['plugin_advice X', 'plugin_files Y', 'plugin_advice Y']);
    await loot.loadBeside({ game: 'Y', profile: 'Q' }, {} as GameView);
    expect(core.asked).toHaveLength(5);
  });
});
