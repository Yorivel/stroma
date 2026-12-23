import { afterEach, describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({
  lines: Promise.resolve([] as unknown[]),
  send: (_: unknown) => {},
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke: () => core.lines }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (_: string, handler: (e: { payload: unknown }) => void) => {
    core.send = (payload) => handler({ payload });
    return () => {};
  },
}));

import { formatLine, OutputState, parseFilter, type LogLevel, type LogLine } from './output.svelte';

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
