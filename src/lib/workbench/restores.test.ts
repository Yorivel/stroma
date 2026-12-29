import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));

import type { RestoreCheck, Wanted } from '#lib/restore.ts';
import type { Game } from '#lib/types.ts';
import { Restores, type RestoreAnswer, type RestoresHost } from './restores.svelte';

const GAME = { id: 'l/Alba', name: 'Alba', nexusDomain: 'alba' } as Game;
const wanted = (name: string, nexusFileId: number) => ({ name, nexusId: 7, nexusFileId, page: 'P' }) as Wanted;
const check = (change: Partial<RestoreCheck>): RestoreCheck => ({
  mods: 2,
  here: [],
  download: [],
  missing: [],
  unknown: [],
  unasked: null,
  refused: [],
  ...change,
});

let said: string[];
let downloaded: string[];
let opened: string[];
function restores(change: Partial<RestoresHost> = {}) {
  const host: RestoresHost = {
    call: (async (command: string, args: unknown) => invoke(command, args)) as RestoresHost['call'],
    notify: (_, message) => void said.push(message),
    games: [GAME],
    premium: true,
    operations: {
      run: async (_: unknown, work: (tell: () => void) => unknown) => work(() => {}),
      runs: () => false,
      stopped: () => false,
    } as never,
    downloads: { downloadFile: async (_, link) => (downloaded.push(link), `D:\\${link.split('/').at(-1)}.zip`) },
    signInFor: async () => true,
    refresh: async () => {},
    openTab: (tab) => void opened.push(tab.id),
    activeTab: '',
    pageOpened: () => {},
    ...change,
  };
  return new Restores(host);
}
const answers = (made: Restores, ...all: (RestoreAnswer | null)[]) =>
  vi.spyOn(made.asks, 'ask').mockImplementation(async () => all.shift()!);
const PLAN = { file: 'b.zip', name: 'Alba', library: 'l', again: () => {} };

describe('Restores', () => {
  beforeEach(() => {
    [said, downloaded, opened] = [[], [], []];
    invoke.mockReset();
  });

  it('asks nothing for a full backup, nor when every archive is here', async () => {
    const made = restores();
    const ask = answers(made);
    invoke.mockResolvedValueOnce(null).mockResolvedValueOnce(check({ here: ['A', 'B'] }));
    expect(await made.prepare(PLAN)).toEqual({ lite: false, given: [] });
    expect(await made.prepare(PLAN)).toEqual({ lite: true, given: [] });
    expect(ask).not.toHaveBeenCalled();
  });

  it("doesn't start with a mod missing until the user gives its file or says so", async () => {
    const made = restores();
    answers(made, 'files', 'restore', null);
    const looks: unknown[] = [];
    invoke.mockImplementation(async (command: string, args: { given: string[] }) => {
      if (command === 'pick_restore_files') return ['C:\\wrong.zip'];
      looks.push(args.given);
      return check({ missing: [wanted('A', 1)] });
    });
    expect(await made.prepare(PLAN)).toEqual({ lite: true, given: ['C:\\wrong.zip'] });
    expect(looks).toEqual([[], ['C:\\wrong.zip']]);
    expect(await made.prepare(PLAN)).toBeNull();
  });

  it('downloads what is left for Premium, a file of two mods once, and says what still waits', async () => {
    const given: string[][] = [];
    let left = 3;
    invoke.mockImplementation(async (command: string, args: { given: string[] }) => {
      if (command === 'restore_mods') {
        given.push(args.given);
        if (args.given.length) left = 1;
        return { made: args.given.length, left, failed: [], refused: [] };
      }
      const download = left > 1 ? [wanted('A', 1), wanted('B', 1)] : [];
      return check({ mods: left, download, missing: [wanted('C', 9)] });
    });
    const made = restores();
    await made.imported(GAME.id, { lite: true, given: [] });
    expect(downloaded).toEqual(['nxm://alba/mods/7/files/1']);
    expect(given).toEqual([[], ['D:\\1.zip']]);
    expect(said).toEqual([]); // (the page says it)
    expect(opened).toEqual(['restore-page:l/Alba']);
  });

  it('downloads nothing by itself for a free account', async () => {
    invoke.mockImplementation(async (command: string) =>
      command === 'restore_mods'
        ? { made: 0, left: 1, failed: [], refused: [] }
        : check({ mods: 1, download: [wanted('A', 1)] }),
    );
    await restores({ premium: false }).imported(GAME.id, { lite: true, given: [] });
    expect(downloaded).toEqual([]);
    expect(opened).toHaveLength(1);
  });

  it('asks when Nexus Mods could not be asked, and starts nothing once it was cancelled', async () => {
    const made = restores();
    const ask = answers(made, 'restore');
    invoke.mockResolvedValue(check({ unknown: [wanted('A', 1)], unasked: 'no answer' }));
    expect(await made.prepare(PLAN)).toEqual({ lite: true, given: [] });
    expect(ask).toHaveBeenCalledOnce();
    invoke.mockResolvedValue(check({ here: ['A', 'B'] }));
    const operations = {
      run: async (_: unknown, work: (tell: () => void) => unknown) => work(() => {}),
      stopped: () => true,
    };
    expect(await restores({ operations: operations as never }).prepare(PLAN)).toBeNull();
  });

  it("says why a download that was waited for couldn't be used, and takes no other for one", async () => {
    const answer = { made: 0, left: 1, failed: [['A', 'the drive is full']], refused: [] as string[] };
    invoke.mockImplementation(async (command: string) =>
      command === 'restore_mods' ? answer : check({ here: ['A'] }),
    );
    const made = restores();
    expect(await made.arrived(GAME, 'D:\\1.zip')).toBe(true);
    expect(said).toEqual(["Couldn't restore 'A' from its download: the drive is full."]);
    expect(made.troubles[GAME.id].get('A')).toBe('the drive is full');
    answer.failed = [];
    expect(await made.arrived(GAME, 'D:\\2.zip')).toBe(false);
  });
});
