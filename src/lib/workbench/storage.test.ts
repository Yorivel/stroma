import { describe, expect, it, vi } from 'vitest';

vi.mock('#lib/dom.ts', () => ({ copyText: async () => {} }));
const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));

import { gameCommands } from './gamecommands';
import { Storage, type StorageHost } from './storage.svelte';
import { bytes } from '#lib/format.ts';
import { picks, type PickRequest } from '#lib/picks.svelte.ts';
import { questions } from '#lib/questions.svelte.ts';
import type { Game, GameSizes, LibraryView, MenuEntry, QuickRequest, StorageGame } from '#lib/types.ts';

const game = (id: string, profiles = 1) => ({ id, name: id.split('/')[1], profiles }) as StorageGame;
const library = (id: string, games: StorageGame[], free = 100, root = 'C:\\'): LibraryView =>
  ({
    id,
    dir: `${root}${id}`,
    connected: true,
    own: false,
    driveDefault: false,
    drive: { root, free, total: 1000 },
    games,
  }) as unknown as LibraryView;

function host(asked: QuickRequest[] = [], running: string[] = []): StorageHost {
  return {
    call: async <T>() => null as T,
    notify: () => {},
    current: null,
    ask: (request) => void asked.push(request),
    games: [],
    running,
    shown: true,
    refresh: async () => {},
    moved: async () => {},
    gameCommands: gameCommands({
      running,
      starting: [],
      launchGame: () => {},
      playVanilla: () => {},
      checkGameFiles: () => {},
      findFaultyMod: () => {},
      stopWaiting: () => {},
    }),
    showFound: () => {},
    restores: { prepare: async () => ({ lite: false, given: [] }), imported: async () => {} },
    confirmOutside: async () => true,
    confirmSteam: async () => true,
    operations: {
      run: async (_o: unknown, work: (tell: () => void) => unknown) => work(() => {}),
      runs: () => false,
    } as never,
  };
}

const labels = (entries: MenuEntry[]) =>
  entries.flatMap((e) => (typeof e === 'object' ? [[e.label, !!e.disabled] as const] : []));

describe('Storage', () => {
  it('offers to move a game only where it fits, a library on the same drive always', () => {
    const asked: QuickRequest[] = [];
    const storage = new Storage(host(asked));
    const alba = game('home/Alba');
    const home = library('home', [alba]);
    storage.libraries = [
      home,
      library('small', [], 10, 'D:\\'),
      library('same', [], 10),
      library('big', [], 900, 'E:\\'),
    ];
    storage.sizes = { 'home/Alba': { total: 50, downloads: 5 } as GameSizes };
    storage.move(alba, home);
    const items = asked[0].items ?? [];
    expect(items.map((i) => [i.id, !!i.disabled])).toEqual([
      ['small', true],
      ['same', false],
      ['big', false],
      ['own', false],
    ]);
    expect(items[0].description).toContain('not enough room');
  });

  it("sums the backup's downloads only once every game is counted", () => {
    const asked: PickRequest[] = [];
    vi.spyOn(picks, 'ask').mockImplementation(async (r) => (asked.push(r), null));
    const storage = new Storage(host());
    const [a, b] = [game('l/A', 2), game('l/B', 1)];
    storage.sizes = { 'l/A': { downloads: 3 } as GameSizes, 'l/B': undefined };
    void storage.backUp([a, b]);
    expect(asked[0].rows.map((r) => r.aside)).toEqual([undefined, '3 profiles', undefined]);
    storage.sizes = { 'l/A': { downloads: 3 } as GameSizes, 'l/B': { downloads: 4 } as GameSizes };
    void storage.backUp([a, b]);
    expect(asked[1].rows[2].aside).toBe(bytes(7));
  });

  it('makes a Lite backup once its sizes were seen, or the full one after all', async () => {
    const question = vi.spyOn(questions, 'ask');
    const files: unknown[] = [];
    const check = { leftOut: 1, download: 5, whole: [], size: 1, full: 9 };
    invoke.mockImplementation(async (command: string, args: unknown) => {
      if (command === 'back_up_game') files.push(args);
      return command === 'check_lite' ? check : null;
    });
    const storage = new Storage(host());
    const make = async (ticked: string[], chosen: number | null) => {
      vi.spyOn(picks, 'ask').mockResolvedValue(ticked);
      question.mockResolvedValue({ chosen, checked: false });
      await storage.backUp([game('l/A')]);
    };
    await make(['mods', 'profiles'], 0);
    expect(question).not.toHaveBeenCalled();
    await make(['profiles'], 0);
    await make([], 1);
    await make([], null);
    expect(files).toMatchObject([
      { profiles: true, lite: false },
      { profiles: true, lite: true },
      { profiles: false, lite: false },
    ]);
  });

  it("keeps a running game's launch off, and leaves one-game actions out for several", () => {
    const games = [{ id: 'l/A', profile: 'Default', install: 'C:\\A', outside: 'unsupported', found: [] }];
    const storage = new Storage({ ...host([], ['l/A']), games: games as unknown as Game[] });
    const lib = library('l', []);
    expect(labels(storage.gameMenu(lib, [game('l/A')])).slice(0, 2)).toEqual([
      ["Launch 'Default'", true],
      ['Play Without Mods', true],
    ]);
    const two = labels(storage.gameMenu(lib, [game('l/B'), game('l/C')]));
    expect(two.filter(([, off]) => !off).map(([label]) => label)).toEqual([
      'Copy Paths',
      'Recount Sizes',
      'Back Up...',
    ]);
  });

  it("doesn't offer to start a game that isn't installed", () => {
    const games = [
      { id: 'l/A', install: 'C:\\A', outside: 'unsupported', found: [] },
      { id: 'l/B', install: null, outside: 'unsupported', found: [] },
    ] as unknown as Game[];
    const storage = new Storage({ ...host(), games });
    const start = (id: string) => labels(storage.gameMenu(library('l', []), [game(id)])).slice(0, 2);
    expect(start('l/A').map(([, off]) => off)).toEqual([false, false]);
    expect(start('l/B').map(([, off]) => off)).toEqual([true, true]);
  });

  it('reads the libraries before an import asks which one, and says when there is none', async () => {
    const asked: QuickRequest[] = [];
    const said: unknown[][] = [];
    const call = async (command: string) => (command === 'pick_backup' ? ['D:\\a.zip', 'Alba'] : null);
    const storage = new Storage({
      ...host(asked),
      call: call as StorageHost['call'],
      notify: (...a: unknown[]) => void said.push(a),
    } as StorageHost);
    let there = [library('l', [])];
    invoke.mockImplementation(async (command: string) => (command === 'storage' ? there : undefined));
    await storage.importBackup();
    expect(asked[0].items?.map((i) => i.id)).toEqual(['l']);
    there = [];
    await storage.importBackup();
    expect(asked).toHaveLength(1);
    expect(said.map((a) => a.slice(0, 3))).toEqual([['error', "Couldn't import Alba.", 'No library is connected.']]);
  });

  it("says when an imported game's mods aren't ready outside Stroma yet, and tries again", async () => {
    type Said = [string, string, string?, { label: string; run: () => void }?];
    const said: Said[] = [];
    const call = async (command: string) => (command === 'pick_backup' ? ['D:\\a.zip', 'Alba'] : null);
    const storage = new Storage({
      ...host(),
      call: call as StorageHost['call'],
      notify: (...a: unknown[]) => void said.push(a as Said),
    } as StorageHost);
    const tried: unknown[] = [];
    let works = false;
    invoke.mockImplementation(async (command: string, args: unknown) => {
      if (command === 'import_backup') return { id: 'l/Alba', notOutside: 'a file is in the way' };
      if (command === 'storage') return [];
      tried.push([command, args]);
      if (!works) throw 'still in the way';
    });
    await storage.importBackup(library('l', []));
    await vi.waitFor(() => expect(said).toHaveLength(1));
    expect(said[0].slice(0, 3)).toEqual([
      'warning',
      'Imported Alba into C:\\l, but started outside Stroma it has no mods yet.',
      'a file is in the way',
    ]);
    said[0][3]?.run();
    await vi.waitFor(() => expect(said).toHaveLength(2));
    expect(said[1].slice(0, 3)).toEqual([
      'warning',
      "Alba still isn't ready: started outside Stroma it has no mods yet.",
      'still in the way',
    ]);
    works = true;
    said[1][3]?.run();
    await vi.waitFor(() => expect(said).toHaveLength(3));
    expect(said[2][0]).toBe('info');
    expect(tried).toEqual(Array(2).fill(['set_mods_outside', { game: 'l/Alba', on: true }]));
  });

  it('ticks loading mods outside Stroma as the game has it, and switches it through the core (#75)', async () => {
    const calls: unknown[] = [];
    const base = host([], ['l/B']);
    const games = [
      { id: 'l/A', outside: 'on', found: [] },
      { id: 'l/B', outside: 'off', found: [] },
      { id: 'l/C', outside: 'unsupported', found: [] },
    ] as unknown as Game[];
    const storage = new Storage({
      ...base,
      games,
      call: async <T>(command: string, args?: unknown) => (calls.push([command, args]), {} as T),
    });
    const entry = (g: Game) => storage.outsideEntry(g)[0] as Exclude<MenuEntry, 'separator'> | undefined;
    expect([entry(games[0])?.checked, entry(games[0])?.disabled]).toEqual([true, false]);
    expect([entry(games[1])?.checked, entry(games[1])?.disabled]).toEqual([false, true]);
    expect(entry(games[2])).toBeUndefined();
    expect(labels(storage.gameMenu(library('l', []), [game('l/A')])).map(([l]) => l)).toContain(
      'Load Mods When Started Outside Stroma',
    );
    await storage.toggleOutside(games[0]);
    expect(calls).toEqual([['set_mods_outside', { game: 'l/A', on: false }]]);
  });

  it('sets a game up in Steam only where something is missing, and takes out only what Stroma put there', async () => {
    const told: unknown[][] = [];
    const calls: unknown[] = [];
    const storage = new Storage({
      ...host([], ['l/R']),
      call: async <T>(command: string, args?: unknown) => (calls.push([command, args]), {} as T),
      confirmOutside: async () => (calls.push('asked'), 'steam'),
      notify: (...all: unknown[]) => void told.push(all),
    });
    const g = (outside: string, steamOptions: string | null, more = {}) =>
      ({ id: 'l/A', name: 'A', outside, steamOptions, ...more }) as unknown as Game;
    const shown = (game: Game) => labels(storage.outsideEntry(game)).slice(1);
    expect(shown(g('on', 'missing'))).toEqual([['Set Up in Steam...', false]]);
    expect(shown(g('on', 'missing', { id: 'l/R' }))).toEqual([['Set Up in Steam...', true]]);
    expect(shown(g('off', 'missing'))).toEqual([]);
    expect(shown(g('off', 'ours'))).toEqual([['Take Out of Steam...', false]]);
    expect(shown(g('on', 'theirs'))).toEqual([]); // (the user's own: nothing to do, nothing to take)
    expect(shown(g('on', null))).toEqual([]);

    // (Steam has the line: on without a question; not yet: both in one go)
    await storage.toggleOutside(g('off', 'ours', { throughSteam: true }));
    expect(calls).toEqual([['set_mods_outside', { game: 'l/A', on: true }]]);
    invoke.mockResolvedValueOnce(g('on', 'ours'));
    await storage.toggleOutside(g('off', 'missing', { throughSteam: true }));
    expect(calls.slice(1)).toEqual(['asked', ['set_mods_outside', { game: 'l/A', on: true }]]);
    expect(invoke).toHaveBeenLastCalledWith('set_steam_options', { game: 'l/A', on: true });
    expect(told.at(-1)![0]).toBe('info');

    // (off: what is left in Steam is said; it failed: by hand)
    await storage.toggleOutside(g('on', 'ours'));
    expect((told.at(-1)![3] as { label: string }).label).toBe('Take Out of Steam...');
    invoke.mockRejectedValueOnce('Steam is busy');
    await storage.setInSteam(g('on', 'missing'), true);
    expect([told.at(-1)![0], (told.at(-1)![3] as { label: string }).label]).toEqual(['error', 'Copy and Open Steam']);
    expect(storage.steamBusy).toBe(false);
  });
});
