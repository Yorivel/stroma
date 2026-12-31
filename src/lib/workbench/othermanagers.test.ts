import { describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({ done: {} as object, asked: [] as unknown[] }));
vi.mock('#lib/tauri.ts', async (real) => ({ ...(await real<object>()), confirm: async () => true }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (_command: string, args: unknown) => (core.asked.push(args), core.done),
  Channel: class {},
}));

import type { OperationOptions } from './operations.svelte';
import { OtherManagers, waysOf, type OtherManagersHost } from './othermanagers';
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
  onlyCopy: null,
  moveBytes: 1024,
  moveLargest: 'Big',
  isMoving: false,
  noTrial: null,
  isTrying: false,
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
  came: 'copied',
  stay: [],
  because: null,
};

function start(games: Game[], answers: Record<string, unknown>) {
  const quick: QuickRequest[] = [];
  const told: [string, string, string, NoticeAction[]][] = [];
  const added: number[] = [];
  const reports: Imported[] = [];
  const mains: string[] = [];
  const compared: string[] = [];
  const left: [OperationOptions, string][] = [];
  const [replaced, reread]: [string[], string[]] = [[], []];
  const host = {
    call: async (command: string) => answers[command] ?? null,
    notify: (severity: string, message: string, more = '', action: NoticeAction | NoticeAction[] = []) =>
      void told.push([severity, message, more, [action].flat()]),
    current: null,
    ask: (request: QuickRequest) => void quick.push(request),
    games,
    operations: {
      run: async (_o: unknown, work: (tell: () => void) => Promise<unknown>) => work(() => {}).catch(() => null),
      find: () => undefined,
      runs: () => false,
      left: (o: OperationOptions, detail: string) => void left.push([o, detail]),
      replaced: (id: string) => void replaced.push(id),
    },
    imported: (_game: Game, report: Imported) => void reports.push(report),
    showReport: () => {},
    reportChanged: async (of: string) => void reread.push(of),
    compareArchives: async (of: Game) => void compared.push(of.name),
    addGame: async (appId: number) => (added.push(appId), game),
    refresh: async () => {},
    openProfile: () => {},
    setMainProfile: async (_game: string, profile: string) => void mains.push(profile),
  } as unknown as OtherManagersHost;
  return { others: new OtherManagers(host), quick, told, added, reports, mains, compared, left, replaced, reread };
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
    expect(picks.now!.detail).toContain('3 mods (2 KB)');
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

  it('offers to copy or to move, each with what it needs, and why one is not possible', () => {
    const [copy, move] = waysOf(plan, 'MO2');
    expect([copy.disabled, move.disabled]).toEqual([false, false]);
    expect(copy.description).toBe('MO2 stays as it is. Needs 2 KB');
    expect(move.description).toContain('Needs 1 KB free meanwhile');
    expect(waysOf({ ...plan, moveBytes: 0, moveLargest: null }, 'MO2')[1].description).toContain('Needs no room');
    const full = waysOf({ ...plan, free: 1500 }, 'MO2');
    expect(full.map((w) => w.disabled)).toEqual([true, false, false]);
    expect(waysOf({ ...plan, free: 10 }, 'MO2')[1].description).toContain("for 'Big'");
    const vortex = waysOf({ ...plan, onlyCopy: 'Vortex shares them' }, 'Vortex');
    expect([vortex[1].disabled, vortex[1].description]).toEqual([true, 'Not possible: Vortex shares them']);
  });

  it('moves them when that is chosen, and starts with it where there is no room to copy', async () => {
    const { others, quick, told } = start([game], { other_setups: [setup(7)], plan_import: { ...plan, free: 1500 } });
    core.done = { ...done, came: 'moved' };
    await others.start();
    quick[0].onpick?.(quick[0].items![0]);
    await settle();
    expect(picks.now!.way).toBe('move');
    expect((picks.now!.accept as (n: number, way: string) => string)(2, 'move')).toBe('Move');
    takeAll();
    await settle();
    expect(core.asked.at(-1)).toMatchObject({ way: 'move' });
    expect(told[0][1]).toBe('3 mods and 1 profile of Mod Organizer 2 were moved into Night City.');
  });

  it('shows a move that an earlier run did not finish, to go on or to stop there', async () => {
    const moved = { game: game.id, gameName: game.name, at: setup(7).at, manager: 'Mod Organizer 2', name: 'Main', profiles: ['Default'], over: 2, mods: 3, state: 'moving' }; // prettier-ignore
    const { others, left, told } = start([game], { moved_setups: [moved], stop_move: [['A', 'a file is in use']] });
    await others.showLeft();
    expect(left.map(([o, detail]) => [o.title, detail])).toEqual([
      ["Moving Night City's mods from Mod Organizer 2", '2 of 3 mods'],
    ]);
    core.done = { ...done, came: 'moved' };
    left[0][0].again!();
    await settle();
    expect(core.asked.at(-1)).toMatchObject({ profiles: ['Default'], way: 'move' });
    left[0][0].cancel!();
    await settle();
    expect(told.at(-1)![1]).toBe('Stopped: 2 mods of Mod Organizer 2 are in Night City, 1 is still there.');
    expect(told.at(-1)![2]).toBe('A: a file is in use. Importing again brings the rest and your profiles.');
    expect(told.at(-1)![3].map((a) => a.label)).toEqual(['Import Again...', 'Move Back...']);
  });

  it('shows it again when it could not be stopped, and goes on when only the end of it is missing', async () => {
    const moved = { game: game.id, gameName: game.name, at: setup(7).at, manager: 'Mod Organizer 2', name: 'Main', profiles: ['Default'], over: 2, mods: 3, state: 'back' }; // prettier-ignore
    const { others, left } = start([game], { moved_setups: [moved], stop_move: null });
    await others.showLeft();
    left[0][0].cancel!();
    await settle();
    expect(left).toHaveLength(2);

    const open = start([game], { plan_import: { ...plan, mods: 0, already: 3, isMoving: true } });
    core.done = { ...done, came: 'moved', mods: [], already: 3 };
    void open.others.into(setup(7));
    await settle();
    takeAll();
    await settle();
    expect(core.asked.at(-1)).toMatchObject({ way: 'move' });
  });

  it('finishes a way back without asking again, and says whose order is kept', async () => {
    const moved = { game: game.id, gameName: game.name, at: setup(7).at, manager: 'Mod Organizer 2', name: 'Main', profiles: ['Default'], over: 1, mods: 3, state: 'back' } as const; // prettier-ignore
    const { others, told } = start([game], {});
    core.done = { mods: ['A'], left: [], gone: [], stopped: false, because: null, lists: ['C:\\Lists\\Old'] } as never;
    await others.moveBack(game, { ...moved, profiles: ['Default'] });
    expect(told[0].slice(0, 2)).toEqual(['warning', '1 mod is back in Mod Organizer 2.']);
    expect(told[0][2]).toContain('the order is kept in C:\\Lists\\Old');
  });

  it('takes a paused move away once its mods go back, and shows it again when that did not begin', async () => {
    const moved = { game: game.id, gameName: game.name, at: setup(7).at, manager: 'Mod Organizer 2', name: 'Main', profiles: ['Default'], over: 1, mods: 3, state: 'moving' as const }; // prettier-ignore
    const back = { mods: ['A'], left: [], gone: [], stopped: false, because: null, lists: [] };
    const { others, left, replaced } = start([game], { moved_setups: [moved] });
    core.done = back;
    await others.moveBack(game, moved);
    expect([replaced.length, left.length]).toEqual([1, 0]);
    core.done = { ...back, because: 'Mod Organizer 2 is open' };
    await others.moveBack(game, moved);
    expect([replaced.length, left.length]).toEqual([2, 1]);
  });

  it('looks at what came in also when the import failed', async () => {
    const { others, reread, told } = start([game], {});
    core.done = { ...done, because: 'the folder is gone' };
    expect(await others.bring(setup(7), game, ['Default'], undefined, 'try')).toBeNull();
    expect([reread, told]).toEqual([[game.id], []]);
  });

  describe('trying out', () => {
    const moved = { game: game.id, gameName: game.name, at: setup(7).at, manager: 'Mod Organizer 2', name: 'Main', profiles: ['Default'], over: 3, mods: 3, state: 'trying' } as const; // prettier-ignore
    const trial = { ...moved, profiles: ['Default'] };

    it('is offered beside the others, with why where it is not possible', () => {
      const [, , way] = waysOf({ ...plan, moveBytes: 0 }, 'MO2');
      expect([way.label, way.disabled]).toEqual(['Try Out', false]);
      expect(way.description).toContain('For a while only');
      expect(way.description).toContain('almost no room');
      const apart = waysOf({ ...plan, noTrial: 'two drives' }, 'MO2')[2];
      expect([apart.disabled, apart.description]).toEqual([true, 'Not possible: two drives']);
    });

    it('brings what is new there the same way, and is no move to go on with', async () => {
      const { others, left, told } = start([game], { plan_import: { ...plan, isTrying: true }, moved_setups: [trial] });
      await others.showLeft();
      expect(left).toEqual([]);
      core.done = { ...done, came: 'trying' };
      void others.into(setup(7));
      await settle();
      expect(picks.now!.ways).toBeUndefined();
      takeAll();
      await settle();
      expect(core.asked.at(-1)).toMatchObject({ way: 'try' });
      expect(told[0][1]).toBe('3 mods and 1 profile of Mod Organizer 2 came into Night City to try out.');
    });

    it('ends as a move, with files of its own, or without the mods', async () => {
      const { others, told } = start([game], { moved_setups: [trial], trial_needs: { shared: 2048, free: 1e9 } });
      core.done = { mods: [], left: [], open: false, because: null };
      await others.endTrial(game, trial, 'only');
      expect(core.asked.at(-1)).toMatchObject({ how: 'only' });
      expect(told.at(-1)![1]).toBe("Night City's mods are only in Stroma now.");
      await others.endTrial(game, trial, 'both');
      expect(core.asked.at(-1)).toMatchObject({ how: 'both' });
      expect(told.at(-1)!.slice(0, 2)).toEqual(['info', "Night City's mods in Stroma have files of their own now."]);
      core.done = {
        mods: ['A', 'B'],
        left: [['C', 'it stays in Stroma: its a.txt was changed']],
        open: false,
        because: null,
      };
      await others.endTrial(game, trial, 'stop');
      expect(core.asked.at(-1)).toMatchObject({ how: 'stop' });
      expect(told.at(-1)![1]).toBe('2 mods left Stroma, 1 is still here. Mod Organizer 2 keeps its files.');
      expect(told.at(-1)![2]).toBe('C: it stays in Stroma: its a.txt was changed.');
      core.done = { mods: ['A'], left: [], open: true, because: null };
      await others.endTrial(game, trial, 'stop');
      expect(told.at(-1)![1]).toContain('The rest is still being tried out.');
      expect(told.at(-1)![3].map((a) => a.label)).toEqual(['Go On']);
    });

    it('does not start copying without the room, and does nothing once it is over', async () => {
      const full = start([game], { moved_setups: [trial], trial_needs: { shared: 2048, free: 10 } });
      core.asked = [];
      await full.others.endTrial(game, trial, 'both');
      expect([full.told[0][0], core.asked]).toEqual(['error', []]);
      const over = start([game], { moved_setups: [] });
      await over.others.endTrial(game, trial, 'stop');
      expect([over.told, core.asked]).toEqual([[], []]);
    });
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
    // (the setup has one of the starting profile's name; chosen by the user, after an import that was stopped)
    expect(await mainsAfter({ Default: 0, Night: 3, Test: 1 }, 'Test')).toEqual(['Night']);
    expect(await mainsAfter({ Default: 0, Night: 3, Test: 1 }, 'Test', { already: 2 })).toEqual([]);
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
    const bad: Partial<Imported> = { failed: [['B', 'in use'], ['C', 'gone']], 'to-fix': ['A'], manager: 'Vortex', deployed: true }; // prettier-ignore
    expect((await said(bad)).slice(0, 2)).toEqual([
      'warning',
      "Vortex's mods are still in the game's folder. 1 thing needs a look, 2 didn't come along.",
    ]);
    expect(await said({ stopped: true, mods: ['A'], failed: [['B', 'in use']] })).toEqual([
      'info',
      "Importing again goes on from there. 1 thing didn't come along.",
      'Import Again',
      'Show Report',
    ]);
  });
});
