import { describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({ done: {} as object, asked: [] as unknown[] }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (_command: string, args: unknown) => (core.asked.push(args), core.done),
  Channel: class {},
}));

import { OtherManagers, type OtherManagersHost } from './othermanagers';
import type { Imported } from '#lib/importreport.ts';
import { picks } from '#lib/picks.svelte.ts';
import type { Game, NoticeAction, QuickRequest } from '#lib/types.ts';

const game = { id: 'L1/Night City', name: 'Night City', appId: 7 } as Game;
const setup = (appId: number | null, name = 'Main') => ({
  at: { manager: 'mo2' as const, dir: `C:\\MO2\\${name}`, game: 'NC' },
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
const done: Imported = {
  when: 0,
  manager: 'Mod Organizer 2',
  setup: 'Main',
  mods: ['A', 'B', 'C'],
  already: 0,
  'to-fix': [],
  failed: [],
  gone: [],
  unsorted: [],
  off: [],
  tools: [],
  'tools-left': [],
  profiles: ['Default'],
  'own-saves': [],
  'own-settings': [],
  main: 'Default',
  stopped: false,
  deployed: false,
};

function start(games: Game[], answers: Record<string, unknown>) {
  const quick: QuickRequest[] = [];
  const told: [string, string, string, NoticeAction[]][] = [];
  const added: number[] = [];
  const reports: Imported[] = [];
  const mains: string[] = [];
  const compared: string[] = [];
  const host = {
    call: async (command: string) => answers[command] ?? null,
    notify: (severity: string, message: string, more = '', action: NoticeAction | NoticeAction[] = []) =>
      void told.push([severity, message, more, [action].flat()]),
    current: null,
    ask: (request: QuickRequest) => void quick.push(request),
    games,
    operations: { run: async (_o: unknown, work: (tell: () => void) => unknown) => work(() => {}) },
    imported: (_game: Game, report: Imported) => void reports.push(report),
    showReport: () => {},
    compareArchives: async (of: Game) => void compared.push(of.name),
    addGame: async (appId: number) => (added.push(appId), game),
    refresh: async () => {},
    openProfile: () => {},
    setMainProfile: async (_game: string, profile: string) => void mains.push(profile),
  } as unknown as OtherManagersHost;
  return { others: new OtherManagers(host), quick, told, added, reports, mains, compared };
}
const takeAll = () =>
  void picks.answer(
    picks.now!,
    picks.now!.rows.map((r) => r.id),
  );
const settle = () => new Promise((r) => setTimeout(r));

describe('Import from Another Mod Manager', () => {
  it('brings the ticked profiles of the picked setup in, the game added first', async () => {
    const { others, quick, told, added, compared } = start([], {
      other_setups: [setup(null), setup(7)],
      plan_import: plan,
    });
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
    expect(picks.now!.detail).toContain('Copies 3 mods');
    expect(picks.now!.rows.every((r) => r.picked)).toBe(true);
    void picks.answer(picks.now!, [picks.now!.rows[0].id]);
    await settle();
    expect(core.asked.at(-1)).toMatchObject({ game: game.id, at: setup(7).at, profiles: ['Default'] });
    expect(told).toHaveLength(1);
    expect(told[0][3][0].label).toBe("Open 'Default'");
    expect(compared).toEqual(['Night City']);
  });

  it('says what is wrong before it copies: no room, or an instance of another game', async () => {
    const small = start([game], { other_setups: [setup(7)], plan_import: { ...plan, free: 10 } });
    await small.others.start();
    small.quick[0].onpick?.(small.quick[0].items![0]);
    await settle();
    expect([small.quick.length, picks.now]).toEqual([1, null]);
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
    expect(picks.now!.detail).toContain('Every mod is in already');
    takeAll();
    await settle();
    expect(told[0][1]).toBe('1 profile of Mod Organizer 2 came into Night City. The mods were in already.');
  });

  it("makes the profile in use there the main one, only in a game without mods of the user's own", async () => {
    const mainsAfter = async (counts: Record<string, number | null>, main: string, more: Partial<Imported> = {}) => {
      const profiles = Object.entries(counts).map(([name, enabledCount]) => ({
        name,
        enabledCount,
        main: name === main,
      }));
      const { others, mains } = start([game], { game_view: { profiles } });
      core.done = { ...done, profiles: ['Night', 'Test'], main: 'Night', ...more };
      await others.bring(setup(7), game, ['Night', 'Test']);
      return mains;
    };
    expect(await mainsAfter({ Default: 0, Night: 3, Test: 1 }, 'Default')).toEqual(['Night']);
    expect(await mainsAfter({ Default: 1, Night: 3, Test: 1 }, 'Default')).toEqual([]);
    expect(await mainsAfter({ Default: 0, Mine: 2, Night: 3 }, 'Default')).toEqual([]);
    expect(await mainsAfter({ Default: null, Night: 3 }, 'Default')).toEqual([]); // (it can't be read)
    expect(await mainsAfter({ Default: 0, Night: 3, Test: 1 }, 'Test')).toEqual([]);
    expect(await mainsAfter({ Default: 0, Night: 3 }, 'Default', { stopped: true })).toEqual([]);
    expect(await mainsAfter({ Default: 0 }, 'Default', { profiles: [], main: null })).toEqual([]);
  });

  it('is told in one message, with the report for the rest', async () => {
    const said = async (more: Partial<Imported>) => {
      const { others, quick, told, reports } = start([game], { other_setups: [setup(7)], plan_import: plan });
      core.done = { ...done, ...more };
      await others.start();
      quick[0].onpick?.(quick[0].items![0]);
      await settle();
      takeAll();
      await settle();
      expect(reports).toEqual([core.done]);
      expect(told).toHaveLength(1);
      const [severity, , more_, actions] = told[0];
      return [severity, more_, ...actions.map((a) => a.label)];
    };
    expect(await said({})).toEqual(['info', '', "Open 'Default'", 'Show Report']);
    expect(await said({ tools: ['Edit'], 'tools-left': ['Lost'] })).toEqual([
      'info',
      "1 thing didn't come along.",
      'Show Report',
      "Open 'Default'",
    ]);
    const bad: Partial<Imported> = { failed: [['B', 'in use'], ['C', 'gone']], 'to-fix': ['A'], deployed: true }; // prettier-ignore
    expect((await said(bad)).slice(0, 2)).toEqual(['warning', "2 things need a look, 2 didn't come along."]);
    expect(await said({ stopped: true, mods: ['A'], failed: [['B', 'in use']] })).toEqual([
      'info',
      "Importing again goes on from there. 1 thing didn't come along.",
      'Import Again',
      'Show Report',
    ]);
  });
});
