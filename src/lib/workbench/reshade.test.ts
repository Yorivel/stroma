import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({ old: null as { newest: string; games: string[] } | null }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: async () => core.old, Channel: class {} }));

import type { Question } from '#lib/questions.svelte.ts';
import type { Entry, GameView, NoticeAction, ReShadePreset, ReShadeView } from '#lib/types.ts';
import { installQuestion, isOlder, keyInWords, missingOf, ReShade, type ReShadeHost } from './reshade.svelte.ts';

const preset = (name: string, more: Partial<ReShadePreset> = {}): ReShadePreset => ({
  ...{ name, path: `reshade-presets\\${name}.ini`, from: null, own: true, used: false, newer: false, missing: [] },
  ...more,
});
const VIEW: ReShadeView = {
  ...{ installed: null, newest: '6.9.1', failed: null, problem: null, antiCheat: null, needsAddon: false },
  ...{ others: [], inGame: null, presets: [], key: [36, 0, 0, 0] },
};

function setUp({
  view = {} as Partial<ReShadeView>,
  chosen = 0 as number | null,
  has = false,
  locked = false,
  fails = [] as string[],
} = {}) {
  const log: string[] = [];
  const actions: (() => void)[] = [];
  const entries = has ? [{ name: 'ReShade', version: '6.9.0', reshade: true } as Entry] : [];
  const game = { id: 'Alba', name: 'Alba', profile: 'Default' };
  const answer = async (command: string, args: Record<string, unknown> = {}) => {
    const { game: _, profile: __, ...rest } = args;
    log.push(`${command} ${JSON.stringify(rest)}`);
    if (fails[0] === command) throw `no ${fails.shift()}`;
    if (command === 'reshade_view') return { ...VIEW, ...view };
    if (command === 'get_reshade_effects') return { putIn: [], failed: [], unknown: [] };
    if (command.endsWith('_presets')) return { done: args.paths, failed: [] };
    return command === 'reshade_preset' ? args.path : {};
  };
  const host = {
    call: answer,
    core: answer,
    notify: (_: string, message: string, __?: string, action?: NoticeAction) => {
      log.push(`! ${message}`);
      if (action) actions.push(action.run);
    },
    question: async (q: Question) => (log.push(`? ${q.message}`), { chosen, checked: true }),
    lock: { mayChange: () => !locked, mayChangeFiles: async () => !locked },
    operations: { runs: () => false, run: (_: unknown, work: (tell: () => void) => unknown) => work(() => {}) },
    current: { game, entries } as unknown as GameView,
    games: [game],
    running: false,
    playing: false,
    looks: true,
    takeView: async () => {},
    show: async () => void log.push('shown'),
  } as unknown as ReShadeHost;
  return { log, actions, reshade: new ReShade(host) };
}

describe('ReShade', () => {
  it('compares versions by their numbers', () => {
    expect(isOlder('6.9.1', '6.10.0')).toBe(true);
    expect(isOlder('6.9.1', '6.9.1')).toBe(false);
    expect(isOlder('7.0', '6.9.1')).toBe(false);
  });

  it('names the key that opens it', () => {
    expect(keyInWords([36, 0, 0, 0])).toBe('Home');
    expect(keyInWords([113, 1, 1, 0])).toBe('Ctrl+Shift+F2');
    expect(keyInWords([7, 0, 0, 0])).toBe(null);
  });

  it('counts a missing effect once', () => {
    const both = [preset('A', { missing: ['Bloom.fx', 'LUT.fx'] }), preset('B', { missing: ['bloom.fx'] })];
    expect(missingOf(both)).toHaveLength(2);
  });

  it('warns of an anti-cheat and keeps the signed build then', () => {
    const risky = installQuestion('Alba', { ...VIEW, antiCheat: 'an anti-cheat', needsAddon: true });
    expect([risky.kind, risky.default]).toEqual(['warning', 0]);
    expect(risky.detail).toContain('An anti-cheat protects this game');
    expect(installQuestion('Alba', { ...VIEW, needsAddon: true }).default).toBe(1);
  });

  it("says which ReShade runs when the game's folder has one", () => {
    const detail = (instead: boolean) =>
      installQuestion('Alba', { ...VIEW, inGame: { path: 'dxgi.dll', instead } }).detail;
    expect(detail(true)).toContain("dxgi.dll. The game loads that one, and the mod's isn't used.");
    expect(detail(false)).toContain('dxgi.dll. Both run at once.');
  });

  it('is installed with its usual effects and what the presets need', async () => {
    const { reshade, log } = setUp({ view: { presets: [preset('Warm', { missing: ['LUT.fx'] })] }, chosen: 1 });
    await reshade.install();
    expect(log.filter((l) => !l.startsWith('reshade_view'))).toEqual([
      '? Install ReShade 6.9.1 for Alba?',
      'install_reshade {"build":"addon","hideBanner":true,"above":null}',
      'get_reshade_effects {"wanted":"usual"}',
      'get_reshade_effects {"wanted":{"effects":["LUT.fx"]}}',
      'shown',
    ]);
  });

  it('is installed also when its effects fail, and Retry gets only those', async () => {
    const { reshade, log, actions } = setUp({ fails: ['get_reshade_effects'] });
    await reshade.install();
    expect(log).toContain('! ReShade is installed for Alba, but without its effects: no get_reshade_effects');
    expect(log).toContain('shown');
    log.length = 0;
    actions[0]();
    await vi.waitFor(() => expect(log.at(-1)).toContain('reshade_view'));
    expect(log[0]).toBe('get_reshade_effects {"wanted":"usual"}');
    expect(log.some((l) => l.startsWith('install_reshade'))).toBe(false);
  });

  it('says why it cannot be installed, and asks nothing', async () => {
    const { reshade, log } = setUp({ view: { problem: 'It draws with Vulkan.' } });
    await reshade.install();
    expect(log.slice(1)).toEqual(["! ReShade can't be installed for Alba. It draws with Vulkan."]);
  });

  it('is shown where it is installed already, and left out of a locked list', async () => {
    const there = setUp({ has: true });
    await there.reshade.install();
    expect(there.log).toEqual(['shown']);
    const locked = setUp({ locked: true });
    await locked.reshade.install();
    expect(locked.log).toEqual([]);
  });

  it("deletes only the profile's own presets", async () => {
    const { reshade, log } = setUp();
    await reshade.delete([preset('Warm'), preset('Look', { own: false })]);
    expect(log.slice(0, 2)).toEqual([
      "? Delete 'Warm'?",
      'delete_reshade_presets {"paths":["reshade-presets\\\\Warm.ini"]}',
    ]);
    const kept = setUp({ chosen: null });
    await kept.reshade.delete([preset('Warm')]);
    expect(kept.log).toEqual(["? Delete 'Warm'?"]);
  });
});

describe('a newer ReShade', () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => {
    vi.useRealTimers();
    core.old = null;
  });

  it('is told once, and updated with a click', async () => {
    core.old = { newest: '6.9.1', games: ['Alba'] };
    const { reshade, log, actions } = setUp({ has: true });
    const end = reshade.start();
    await vi.advanceTimersByTimeAsync(30_000);
    expect(log).toEqual(['! ReShade 6.9.1 is out. You have an older one in Alba.']);
    await reshade.look();
    expect(log).toHaveLength(1);
    await reshade.look(true);
    expect(log.splice(1)).toEqual(log);
    expect(reshade.newerFor({ reshade: true, version: '6.9.0' } as Entry)).toBe('6.9.1');
    expect(reshade.newerFor({ reshade: true, version: '6.9.0', updates: 'ignore' } as Entry)).toBeUndefined();
    actions[0]();
    await vi.advanceTimersByTimeAsync(0);
    expect(log[1]).toBe('update_reshade {"build":null}');
    end();
  });
});
