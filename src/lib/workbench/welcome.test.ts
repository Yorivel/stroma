import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: async () => null, Channel: class {} }));

import type { Imported } from '#lib/importreport.ts';
import type { Candidate, Game } from '#lib/types.ts';
import type { ImportPlan, OtherSetup } from './othermanagers';
import { Welcome, type WelcomeHost } from './welcome.svelte';

const game = { id: 'L1/Alba', name: 'Alba', appId: 1 } as Game;
const candidate = (appId: number, more: Partial<Candidate> = {}): Candidate => ({
  name: `Game ${appId}`,
  appId,
  supported: true,
  managed: false,
  nexusDomain: null,
  antiCheat: null,
  ...more,
});
const setup = (appId: number | null, mods = 3) =>
  ({ manager: 'Vortex', name: 'Vortex', game: 'Alba', appId, mods, profiles: 2 }) as OtherSetup;
const plan: ImportPlan = {
  profiles: [
    { name: 'Default', enabled: 2, main: true },
    { name: 'Test', enabled: 1, main: false },
  ],
  mods: 3,
  bytes: 100,
  already: 0,
  free: 1000,
  dir: 'D:\\StromaLibrary\\Alba',
  onlyCopy: 'Vortex shares them',
  moveBytes: 0,
  moveLargest: null,
  isMoving: false,
  noTrial: null,
  isTrying: false,
};

function welcome(of: Partial<WelcomeHost> = {}) {
  const host: WelcomeHost = {
    setups: vi.fn(async () => [setup(1), setup(null), setup(2, 0)]),
    candidates: async () => [candidate(1), candidate(2, { managed: true }), candidate(3, { supported: false })],
    known: async () => ['Alba'],
    add: vi.fn(async () => game as Game | null),
    plan: vi.fn(async () => ({ game, plan }) as { game: Game; plan: ImportPlan } | null),
    bring: vi.fn(async () => ({ stopped: false }) as Imported | null),
    moveInstead: vi.fn(),
    cancel: vi.fn(),
    ...of,
  };
  return { host, card: new Welcome(host) };
}
const opened = async (of: Partial<WelcomeHost> = {}) => {
  const made = welcome(of);
  made.card.open();
  await vi.waitFor(() => expect(made.card.setups).not.toBeNull());
  return made;
};

describe('The first start (#125)', () => {
  it('shows the setups with mods of a game that is there, and the supported games not added yet', async () => {
    const { card } = await opened();
    expect(card.setups).toHaveLength(1);
    expect(card.games?.map((g) => g.appId)).toEqual([1]);
    expect(card.failed).toBe(false);
  });

  it("doesn't take games that couldn't be read for none", async () => {
    const { card } = await opened({ candidates: async () => null });
    expect([card.failed, card.games]).toEqual([true, null]);
  });

  it('closes once a game was added, and stays when it was not; a second click adds nothing', async () => {
    const { card, host } = await opened();
    await Promise.all([card.add(candidate(1)), card.add(candidate(1))]);
    expect(host.add).toHaveBeenCalledOnce();
    expect(card.shown).toBe(false);
    const refused = await opened({ add: async () => null });
    await refused.card.add(candidate(1));
    expect(refused.card.shown).toBe(true);
  });

  it('copies the ticked profiles, then closes', async () => {
    const { card, host } = await opened();
    await card.show(card.setups![0]);
    expect([card.step, card.bringing?.picked.size]).toEqual(['bring', 2]);
    card.toggle('Test');
    const copy = card.copy();
    expect(card.step).toBe('work');
    await copy;
    expect(host.bring).toHaveBeenCalledWith(card.setups![0], game, ['Default']);
    expect(card.shown).toBe(false);
  });

  it('copies nothing without the room for it', async () => {
    const { card, host } = await opened({ plan: async () => ({ game, plan: { ...plan, free: 50 } }) });
    await card.show(card.setups![0]);
    await card.copy();
    expect([card.full, card.step]).toEqual([true, 'bring']);
    expect(host.bring).not.toHaveBeenCalled();
  });

  it('offers to move them where there is only room for that', async () => {
    const small = { ...plan, free: 50, onlyCopy: null, moveBytes: 20 };
    const { card, host } = await opened({ plan: async () => ({ game, plan: small }) });
    await card.show(card.setups![0]);
    expect(card.movesInstead).toBe(true);
    const picked = card.setups![0];
    card.move();
    expect(card.shown).toBe(false);
    expect(host.moveInstead).toHaveBeenCalledWith(picked);
  });

  it('checks again after room was made, with the same profiles ticked', async () => {
    let free = 50;
    const { card } = await opened({ plan: async () => ({ game, plan: { ...plan, free } }) });
    await card.show(card.setups![0]);
    card.toggle('Test');
    free = 1000;
    await card.show(card.setups![0]);
    expect([card.full, [...card.bringing!.picked]]).toEqual([false, ['Default']]);
  });

  it('shows what is left to copy after a Cancel', async () => {
    let stop = (_: Imported) => {};
    const { card, host } = await opened({ bring: () => new Promise<Imported | null>((done) => (stop = done)) });
    await card.show(card.setups![0]);
    const copy = card.copy();
    card.cancel();
    expect(host.cancel).toHaveBeenCalledWith('import-setup:L1/Alba');
    stop({ stopped: true } as Imported);
    await copy;
    expect([card.step, card.shown]).toEqual(['bring', true]);
    expect(host.plan).toHaveBeenCalledTimes(2);
  });

  it('leaves a copy to its notification once the card is closed', async () => {
    let end = (_: Imported) => {};
    const { card } = await opened({ bring: () => new Promise<Imported | null>((done) => (end = done)) });
    await card.show(card.setups![0]);
    const copy = card.copy();
    card.close();
    end({ stopped: true } as Imported);
    await copy;
    expect(card.shown).toBe(false);
  });
});
