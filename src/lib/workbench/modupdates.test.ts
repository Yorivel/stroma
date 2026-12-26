import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({
  asked: [] as string[],
  /** Each game's waiting update files; an error: Nexus can't be reached. */
  files: {} as Record<string, number[] | Error>,
  during: null as null | (() => void),
}));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (_: string, { game, fresh }: { game: string; fresh: boolean }) => {
    core.asked.push(`${game}${fresh ? '' : ' (kept)'}`);
    core.during?.();
    const files = core.files[game] ?? [];
    if (files instanceof Error) throw files;
    return files.map((fileId) => update(fileId));
  },
}));
vi.mock('#lib/log.ts', () => ({ log: { warn: () => {} } }));

import { ModUpdateCheck, type ModUpdatesHost } from './modupdates.svelte';
import type { DownloadUpdate, Game, NoticeAction, QuickRequest } from '#lib/types.ts';

const HOUR = 3_600_000;
const update = (fileId: number, updates?: 'ignore') =>
  ({ key: `k${fileId}`, modName: `Mod ${fileId}`, updates, update: { kind: 'available', fileId } }) as DownloadUpdate;
const game = (id: string, nexusDomain: string | null = id) => ({ id, name: id.toUpperCase(), nexusDomain }) as Game;

function check(games = [game('a'), game('b'), game('c', null)]) {
  const log: string[] = [];
  const state = { playing: false, on: true, games, action: undefined as NoticeAction | undefined };
  let asked: QuickRequest | undefined;
  const host = {
    notify: (_s: string, message: string, _t?: string, action?: NoticeAction) => {
      log.push(message);
      state.action = action;
    },
    ask: (request: QuickRequest) => (asked = request),
    found: () => {},
    show: (id: string) => log.push(`shows ${id}`),
    get games() {
      return state.games;
    },
    get on() {
      return state.on;
    },
    get playing() {
      return state.playing;
    },
  } as unknown as ModUpdatesHost;
  const updates = new ModUpdateCheck(host);
  return { updates, state, log, stop: updates.start(), picks: () => asked };
}
const wait = (ms: number) => vi.advanceTimersByTimeAsync(ms);

beforeEach(() => {
  vi.useFakeTimers({ now: 1_800_000_000_000 });
  Object.assign(core, { asked: [], files: {}, during: null });
});
afterEach(() => vi.useRealTimers());

describe('ModUpdateCheck', () => {
  it('asks about every game on Nexus Mods once a day, and tells only what is new', async () => {
    core.files = { a: [1, 2], b: [3] };
    const { log, state, picks, stop } = check();
    await wait(HOUR);
    expect(core.asked).toEqual(['a', 'b']);
    expect(log).toEqual(['3 mods have an update: 2 in A, 1 in B.']);
    state.action?.run();
    picks()?.onaccept?.([{ id: 'b', label: 'B' }]);
    expect(log.pop()).toBe('shows b');
    await wait(26 * HOUR);
    expect(core.asked).toEqual(['a', 'b', 'a', 'b']);
    expect(log).toHaveLength(1);
    core.files = { a: [1, 4], b: [3] };
    await wait(24 * HOUR);
    expect(log[1]).toBe("A: 'Mod 4' has an update.");
    state.action?.run();
    expect(log.pop()).toBe('shows a');
    stop();
    await wait(48 * HOUR);
    expect(core.asked).toHaveLength(6);
  });

  it('asks and tells nothing during a game: it comes once that has ended', async () => {
    core.files = { a: [1], b: [2] };
    const { updates, log, state } = check();
    state.playing = true;
    await wait(3 * HOUR);
    expect(core.asked).toEqual([]);
    state.playing = false;
    core.during = () => (state.playing = true); // (a game starts while it asks)
    await updates.look();
    expect([core.asked, log]).toEqual([['a'], []]);
    core.during = null;
    state.playing = false;
    await updates.look();
    expect(core.asked).toEqual(['a', 'b']);
    expect(log).toEqual(['2 mods have an update: 1 in A, 1 in B.']);
  });

  it('asks again within the hour only for a game Nexus had no answer for', async () => {
    core.files = { a: new Error('offline'), b: [3] };
    const { log } = check();
    await wait(HOUR / 2);
    expect(log).toEqual(["B: 'Mod 3' has an update."]);
    core.files.a = [1];
    await wait(HOUR);
    expect(core.asked).toEqual(['a', 'b', 'a']);
    expect(log[1]).toBe("A: 'Mod 1' has an update.");
  });

  it('is off with its setting, and leaves out what the user has seen or ignores', async () => {
    core.files = { a: [1] };
    const { updates, log, state } = check();
    state.on = false;
    await wait(2 * HOUR);
    expect(core.asked).toEqual([]);
    updates.seen('a', [update(1), update(8, 'ignore')]);
    expect(updates.checked.a.told).toEqual([1]);
    state.on = true;
    await updates.look();
    expect([core.asked, log]).toEqual([['a', 'b'], []]);
  });

  it("tells an update the open game's list shows while the other games are still asked about", async () => {
    core.files = { a: [1], b: [] };
    const { updates, log } = check();
    core.during = () => core.asked.length === 2 && updates.seen('a', [update(1)]);
    await wait(HOUR / 2);
    expect(log).toEqual(["A: 'Mod 1' has an update."]);
  });
});
