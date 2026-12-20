import { describe, expect, it } from 'vitest';
import { MOD_PROGRAM, Tools, type ToolsHost } from './tools.svelte';
import type { GameView, RunningGame, Tool } from '#lib/types.ts';

const tool = (name: string, seesMods = true): Tool => ({
  name,
  exe: `${name}.exe`,
  arguments: '',
  startIn: '',
  seesMods,
});

/** A workbench with Alba open; `saved` gets what the core was asked to save. */
function host(runs: RunningGame[] = [], saved: Tool[][] = []): ToolsHost {
  const game = { id: 'lib/Alba', name: 'Alba', install: 'C:\\Alba', supported: true };
  return {
    call: async <T>(command: string, args?: Record<string, unknown>) => {
      if (command === 'save_tools') saved.push(args?.tools as Tool[]);
      return true as T;
    },
    notify: () => {},
    current: { game, entries: [] } as unknown as GameView,
    ask: () => {},
    runs,
    launchGame: () => {},
    showOutput: () => {},
    openModName: null,
    closeMod: async () => true,
    showTools: () => {},
  };
}

const running = (tool: string | null): RunningGame => ({
  game: 'lib/Alba',
  phase: 'running',
  profile: null,
  modded: true,
  mounting: null,
  tool,
});

describe('Tools', () => {
  it('lets a tool that sees the mods wait while its game runs, and others go', () => {
    const tools = new Tools(host([running(null)]));
    tools.list = { gameExe: 'Alba.exe', tools: [tool('Editor'), tool('Notepad', false)] };
    expect(tools.problem(-1)).toBe('Alba is running');
    expect(tools.problem(0)).toMatch(/^Alba is running: a tool that sees the mods starts once it has ended/);
    expect(tools.problem(1)).toBeNull();
    expect(tools.problem(MOD_PROGRAM)).not.toBeNull();
    expect(new Tools(host([running('xEdit')])).problem(MOD_PROGRAM)).toMatch(/^xEdit is running with Alba's mods/);
    expect(new Tools(host()).problem(0)).toBeNull();
  });

  it('keeps the chosen tool chosen where it moved, and the game when it is gone', async () => {
    const saved: Tool[][] = [];
    const tools = new Tools(host([], saved));
    tools.list = { gameExe: null, tools: [tool('A'), tool('B')] };
    tools.chosen = 1;
    await tools.save([tool('B'), tool('A')]);
    expect(tools.chosen).toBe(0);
    await tools.save([tool('A')]);
    expect(tools.chosen).toBe(-1);
    expect(saved.length).toBe(2);
  });

  it('names the game and tools for the run buttons', () => {
    const tools = new Tools(host());
    tools.list = { gameExe: null, tools: [tool('Editor')] };
    expect([tools.runLabel(-1), tools.runLabel(0)]).toEqual(['Launch Alba', 'Run Editor']);
  });
});
