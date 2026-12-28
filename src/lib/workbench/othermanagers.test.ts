import { describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({ done: {} as Record<string, unknown>, asked: [] as unknown[] }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (_command: string, args: unknown) => (core.asked.push(args), core.done),
  Channel: class {},
}));

import { OtherManagers, type OtherManagersHost } from './othermanagers';
import type { Game, NoticeAction, QuickRequest } from '#lib/types.ts';

const game = { id: 'L1/Night City', name: 'Night City', appId: 7 } as Game;
const setup = (appId: number | null, name = 'Main') => ({
  at: { manager: 'mo2', dir: `C:\\MO2\\${name}`, game: 'NC' },
  manager: 'Mod Organizer 2',
  name,
  game: 'Night City',
  appId,
  mods: 3,
  profiles: 2,
});
const plan = {
  profiles: [
    { name: 'Default', enabled: 2, main: true },
    { name: 'Test', enabled: 1, main: false },
  ],
  mods: 3,
  bytes: 2048,
  already: 0,
  free: 1e9,
  dir: 'D:\\StromaLibrary\\Night City',
};
const done = {
  mods: ['A', 'B', 'C'],
  already: 0,
  toFix: [],
  failed: [],
  unsorted: [],
  off: [],
  tools: [],
  toolsLeft: [],
  profiles: ['Default'],
  main: 'Default',
  stopped: false,
  deployed: false,
};

function start(games: Game[], answers: Record<string, unknown>) {
  const quick: QuickRequest[] = [];
  const told: [string, string, string, NoticeAction[]][] = [];
  const added: number[] = [];
  const tools: string[] = [];
  const host = {
    call: async (command: string) => answers[command] ?? null,
    notify: (severity: string, message: string, more = '', action: NoticeAction | NoticeAction[] = []) =>
      void told.push([severity, message, more, [action].flat()]),
    current: null,
    ask: (request: QuickRequest) => void quick.push(request),
    games,
    operations: { run: async (_o: unknown, work: (tell: () => void) => unknown) => work(() => {}) },
    tools: { added: (_game: string, names: string[]) => void tools.push(...names) },
    addGame: async (appId: number, _name: string, then: (g: Game) => void) => (added.push(appId), then(game)),
    refresh: async () => {},
    openProfile: () => {},
  } as unknown as OtherManagersHost;
  return { others: new OtherManagers(host), quick, told, added, tools };
}
const settle = () => new Promise((r) => setTimeout(r));

describe('Import from Another Mod Manager', () => {
  it('brings the ticked profiles of the picked setup in, the game added first', async () => {
    const { others, quick, told, added } = start([], { other_setups: [setup(null), setup(7)], plan_import: plan });
    core.done = done;
    await others.start();
    expect(quick[0].items?.map((i) => [i.id, !!i.disabled])).toEqual([
      ['0', true],
      ['1', false],
      ['folder', false],
    ]);
    quick[0].onpick?.(quick[0].items![1]);
    await settle();
    expect(added).toEqual([7]);
    expect(quick[1].title).toContain('Copies 3 mods');
    expect(quick[1].items?.every((i) => i.picked)).toBe(true);
    quick[1].onaccept?.([quick[1].items![0]]);
    await settle();
    expect(core.asked.at(-1)).toMatchObject({ game: game.id, at: setup(7).at, profiles: ['Default'] });
    expect(told).toHaveLength(1);
    expect(told[0][3][0].label).toBe("Open 'Default'");
  });

  it('says what is wrong before it copies: no room, or an instance of another game', async () => {
    const small = start([game], { other_setups: [setup(7)], plan_import: { ...plan, free: 10 } });
    await small.others.start();
    small.quick[0].onpick?.(small.quick[0].items![0]);
    await settle();
    expect(small.quick).toHaveLength(1);
    expect(small.told[0][0]).toBe('error');

    const other = start([game], { other_setups: [], pick_other_setup: setup(8) });
    await other.others.start(game);
    expect(other.quick[0].items?.map((i) => i.id)).toEqual(['folder']);
    other.quick[0].onpick?.(other.quick[0].items![0]);
    await settle();
    expect(other.told[0][1]).toContain('not for Night City');
  });

  it('says that the mods were in already when it is done again', async () => {
    const { others, quick, told } = start([game], { other_setups: [setup(7)], plan_import: { ...plan, mods: 0, already: 3 } }); // prettier-ignore
    core.done = { ...done, mods: [], already: 3 };
    await others.start();
    quick[0].onpick?.(quick[0].items![0]);
    await settle();
    expect(quick[1].title).toContain('Every mod is in already');
    quick[1].onaccept?.(quick[1].items!);
    await settle();
    expect(told[0][1]).toBe('1 profile of Mod Organizer 2 came into Night City. The mods were in already.');
  });

  it('names what failed, and that Vortex still has its mods in the game', async () => {
    const { others, quick, told } = start([game], { other_setups: [setup(7)], plan_import: plan });
    core.done = { ...done, failed: [['B', 'in use'], ['C', 'gone']], toFix: ['A'], unsorted: ['Default'], deployed: true }; // prettier-ignore
    await others.start();
    quick[0].onpick?.(quick[0].items![0]);
    await settle();
    quick[1].onaccept?.(quick[1].items!);
    await settle();
    expect(told.map((t) => t[0])).toEqual(['warning', 'error', 'warning', 'warning']);
    expect(told[1][1]).toContain("'B', and 1 other mod");
    expect(told[3][1]).toContain('twice');
  });

  it('says which programs are tools now, and which could not come along', async () => {
    const { others, quick, told, tools } = start([game], { other_setups: [setup(7)], plan_import: plan });
    core.done = { ...done, tools: ['Edit'], toolsLeft: ['Lost'] };
    await others.start();
    quick[0].onpick?.(quick[0].items![0]);
    await settle();
    quick[1].onaccept?.(quick[1].items!);
    await settle();
    expect(tools).toEqual(['Edit']);
    expect(told[1][1]).toBe("'Lost' didn't come along to the Tools view.");
  });

  it("names the mods that the game's own list had off", async () => {
    const said = async (off: string[]) => {
      const { others, quick, told } = start([game], { other_setups: [setup(7)], plan_import: plan });
      core.done = { ...done, off };
      await others.start();
      quick[0].onpick?.(quick[0].items![0]);
      await settle();
      quick[1].onaccept?.(quick[1].items!);
      await settle();
      return told[1];
    };
    expect((await said(['A']))[1]).toContain("'A' is off in Night City's new profiles");
    const many = await said(['A', 'B', 'C', 'D', 'E', 'F']);
    expect(many[1]).toContain('6 mods are off');
    expect(many[2]).toContain('A, B, C, D, E and 1 more. Mod Organizer 2 showed them as on.');
  });
});
