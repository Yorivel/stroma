import { afterEach, describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({
  lines: Promise.resolve([] as unknown[]),
  send: (_: unknown) => {},
  game: async (_: unknown): Promise<unknown> => null,
}));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (command: string, args: unknown) => (command === 'game_log' ? core.game(args) : core.lines),
}));
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (_: string, handler: (e: { payload: unknown }) => void) => {
    core.send = (payload) => handler({ payload });
    return () => {};
  },
}));

import { formatLine, OutputState, parseFilter, STROMA, type LogLevel, type LogLine } from './output.svelte';

const line = (time: number, message: string, level: LogLevel = 'info'): LogLine => ({ time, level, message });
const shown = (output: OutputState) => output.shown.map((l) => l.message);

describe('formatLine', () => {
  it("writes a line as VS Code's log channels do, in local time", () => {
    const time = new Date(2026, 1, 3, 4, 5, 6, 7).getTime();
    expect(formatLine(line(time, 'ready', 'warning'))).toBe('2026-02-03 04:05:06.007 [warning] ready');
  });
});

describe('parseFilter', () => {
  it('splits terms at commas, those with ! kept apart', () => {
    expect(parseFilter(' Mods, !nexus ,, ! ')).toEqual({ includes: ['mods'], excludes: ['nexus'] });
  });
});

describe('OutputState', () => {
  const output = () => {
    const state = new OutputState();
    state.lines = [line(1, 'mod installed'), line(2, 'Nexus asked', 'debug'), line(3, 'mod from Nexus', 'error')];
    return state;
  };
  it('shows the lines with any term and none of the excluded ones', () => {
    const state = output();
    state.filter = 'mod, asked';
    expect(shown(state)).toEqual(['mod installed', 'Nexus asked', 'mod from Nexus']);
    state.filter = 'mod, !nexus';
    expect(shown(state)).toEqual(['mod installed']);
    state.filter = '[error]';
    expect(shown(state)).toEqual(['mod from Nexus']);
  });
  it('leaves out the levels switched off, and what was there at Clear Output', () => {
    const state = output();
    state.levels.debug = false;
    expect(shown(state)).toEqual(['mod installed', 'mod from Nexus']);
    state.clearedAt = 1;
    expect(shown(state)).toEqual(['mod from Nexus']);
  });

  it("shows a game's log filtered to a mod", () => {
    const state = output();
    state.showOf('lib/Alba', 'Alpha');
    expect([state.channel, state.filter]).toEqual(['lib/Alba', 'Alpha']);
    state.showOf('lib/Alba', 'Swords, and Shields');
    expect(state.filter).toBe('and Shields');
    state.showOf('lib/Alba', '!Important');
    expect(state.filter).toBe('Important');
  });

  describe("a game's log", () => {
    const part = (messages: string[], end: number, afresh = false) => ({
      lines: messages.map((message) => ({ level: 'info', message })),
      end,
      afresh,
    });
    const reading = () => {
      const state = output();
      state.channel = 'lib/Alba';
      return state;
    };
    afterEach(() => void (core.game = async () => null));

    it('reads on where it was, without times, apart from the log of Stroma', async () => {
      const asked: unknown[] = [];
      const answers = [part(['Loaded a.asi'], 10), part(['Opened b.txt'], 20), part([], 20)];
      core.game = async (args) => (asked.push(args), answers.shift());
      const state = reading();
      for (let i = 0; i < 3; i++) await state.readGame('lib/Alba');
      expect(asked).toEqual([0, 10, 20].map((from) => ({ game: 'lib/Alba', from })));
      expect(state.shown.map(formatLine)).toEqual(['[info] Loaded a.asi', '[info] Opened b.txt']);
      state.channel = STROMA;
      expect(shown(state)).toContain('mod installed');
    });
    it("clears what is there, and starts over with the game's next run", async () => {
      const state = reading();
      core.game = async () => part(['first run'], 10);
      await state.readGame('lib/Alba');
      state.clear();
      expect(shown(state)).toEqual([]);
      core.game = async () => part(['more'], 15);
      await state.readGame('lib/Alba');
      expect(shown(state)).toEqual(['more']);
      core.game = async () => part(['another run'], 5, true);
      await state.readGame('lib/Alba');
      expect(shown(state)).toEqual(['another run']);
      state.started('lib/Alba');
      expect(shown(state)).toEqual([]);
    });
    it('takes no answer from before the game started again', async () => {
      const state = reading();
      core.game = async () => part(['old'], 10);
      await state.readGame('lib/Alba');
      let answer = (_: unknown) => {};
      core.game = () => new Promise((resolve) => (answer = resolve));
      const read = state.readGame('lib/Alba');
      state.started('lib/Alba');
      core.game = async () => part(['new'], 5);
      answer(part(['old too'], 20));
      await read;
      expect(shown(state)).toEqual(['new']);
    });
  });

  describe('follow', () => {
    afterEach(() => void (core.lines = Promise.resolve([])));
    it('adds the lines that came during the first read after it, none twice, then new ones', async () => {
      let answer = (_: unknown[]) => {};
      core.lines = new Promise((resolve) => (answer = resolve));
      const state = new OutputState();
      state.follow();
      core.send(line(2, 'read too'));
      core.send(line(3, 'meanwhile'));
      answer([line(1, 'first'), line(2, 'read too')]);
      await vi.waitFor(() => expect(shown(state)).toEqual(['first', 'read too', 'meanwhile']));
      core.send(line(4, 'new'));
      expect(shown(state)).toEqual(['first', 'read too', 'meanwhile', 'new']);
    });
  });
});
