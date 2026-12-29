import { describe, expect, it, vi } from 'vitest';

import { GetStarted } from './getstarted.svelte';
import type { OtherSetup } from './othermanagers';
import type { Game } from '#lib/types.ts';

const game = (more: Partial<Game> = {}) =>
  ({
    id: 'lib/Alba',
    name: 'Alba',
    appId: 1,
    nexusDomain: 'alba',
    install: 'D:\\Alba',
    supported: true,
    ...more,
  }) as Game;

function guide(of: { game?: Game | null; mods?: number; setups?: Partial<OtherSetup>[]; launched?: boolean } = {}) {
  const run = { browse: vi.fn(), installFile: vi.fn(), importMods: vi.fn() };
  const guide = new GetStarted({
    game: of.game === undefined ? game() : of.game,
    mods: of.mods ?? 0,
    running: [],
    launched: !!of.launched,
    setups: async () => (of.setups ?? []) as OtherSetup[],
    addGame: () => {},
    launch: () => {},
    ...run,
  });
  const mod = () => guide.steps.find((s) => s.id === 'mod')!;
  return { guide, run, mod, labels: () => mod().actions.map((a) => a.label) };
}

describe('Get Started, also in the empty mod list (#125)', () => {
  it('offers Nexus Mods first and a file second, once it is known that there is nothing to bring', async () => {
    const { guide: g, mod, labels } = guide();
    expect(mod().actions.map((a) => a.enabled)).toEqual([false, true]);
    await g.look();
    expect(mod().title).toBe('Get your first mod');
    expect(labels()).toEqual(['Browse Nexus Mods', 'Install Mod from File...']);
    expect(mod().actions[0].enabled).toBe(true);
    expect(g.open).toBe('mod');
  });

  it('offers only the file for a game that is not on Nexus Mods', () => {
    expect(guide({ game: game({ nexusDomain: null }) }).labels()).toEqual(['Install Mod from File...']);
  });

  it("offers another manager's mods of that game first, until the user starts fresh", async () => {
    const setups = [
      { appId: 1, manager: 'Vortex', mods: 5 },
      { appId: 2, manager: 'Mod Organizer 2', mods: 9 },
    ] as Partial<OtherSetup>[];
    const { guide: g, mod, labels, run } = guide({ setups });
    await g.look();
    expect(mod().title).toBe('Bring your mods');
    expect(mod().text).toContain('Vortex has mods for Alba');
    mod().actions[0].run();
    expect(run.importMods).toHaveBeenCalledOnce();
    mod().actions[1].run();
    expect(labels()[0]).toBe('Browse Nexus Mods');
  });

  it('ticks what is there', () => {
    expect(guide({ game: null }).guide.steps.map((s) => s.done)).toEqual([false, false, false]);
    expect(guide({ mods: 1 }).guide.open).toBe('play');
    expect(guide({ mods: 1, launched: true }).guide.done).toBe(3);
  });
});
