import { describe, expect, it, vi } from 'vitest';

/** What the views read goes to the core past the host: the same answers. */
const core = vi.hoisted(() => ({
  call: null as ((command: string, args?: Record<string, unknown>) => Promise<unknown>) | null,
}));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (command: string, args?: Record<string, unknown>) => core.call?.(command, args),
}));
vi.mock('#lib/log.ts', () => ({ log: { warn: () => {} } }));

import { MOD_PROGRAM, Tools, type ToolsHost } from './tools.svelte';
import { picks } from '#lib/picks.svelte.ts';
import type { Entry, GameView, NoticeAction, QuickRequest, RunningGame, Tool } from '#lib/types.ts';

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
    edit: async () => null,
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
  arrived: true,
  search: false,
  tool,
});

describe('Tools', () => {
  it('lets a tool that sees the mods wait while its game runs, and others go', () => {
    const tools = new Tools(host([running(null)]));
    tools.list = {
      gameExe: 'Alba.exe',
      tools: [tool('Editor'), tool('Notepad', false)],
      missing: [],
      made: [],
      madeInto: {},
    };
    expect(tools.problem(-1)).toBe('Alba is running');
    expect(tools.problem(0)).toMatch(/^Alba is running: a tool that sees the mods starts once it has ended/);
    expect(tools.problem(1)).toBeNull();
    expect(tools.problem(MOD_PROGRAM)).not.toBeNull();
    expect(new Tools(host([running('xEdit')])).problem(MOD_PROGRAM)).toMatch(/^xEdit is running with Alba's mods/);
    expect(new Tools(host()).problem(0)).toBeNull();
  });

  it('makes the mod a tool writes into where it has none, and never one that could not be made', async () => {
    const saved: Tool[][] = [];
    const h = host([], saved);
    let request: QuickRequest | undefined;
    const made: unknown[] = [];
    h.ask = (r) => (request = r);
    h.edit = async (command, args) => (made.push([command, args]), h.current);
    core.call = async () => ({ gameExe: null, tools: saved.at(-1), missing: [], made: [], madeInto: {} });
    const tools = new Tools(h);
    tools.list = { gameExe: null, tools: [tool('BodySlide')], missing: [], made: [], madeInto: {} };
    tools.chooseOutput(0);
    expect(request!.items!.map((i) => i.label)).toEqual(['Game Output', 'New Mod: BodySlide Output']);
    await request!.onpick!(request!.items![1]);
    expect(made).toEqual([['new_mod', { name: 'BodySlide Output', above: null }]]);
    expect(saved.at(-1)![0].output).toBe('BodySlide Output');

    h.edit = async () => null;
    await request!.onpick!(request!.items![1]);
    expect(saved.length).toBe(1);
    h.current!.entries.push({ name: 'bodyslide output', isSeparator: false } as Entry);
    tools.chooseOutput(0);
    expect(request!.items!.map((i) => i.label)).toEqual(['Game Output', 'bodyslide output']);
  });

  it("offers a tool's finished mod as a mod of its own, and as the next version of the one that is there", async () => {
    const h = host();
    const said: [string, string, string | undefined][] = [];
    const made: unknown[] = [];
    let offered: NoticeAction | undefined;
    h.notify = (_, message, suggestion, action) => {
      offered = action as NoticeAction;
      said.push([message, suggestion ?? '', offered?.label]);
    };
    h.edit = async (command, args, target) => (made.push([command, args, target?.game]), h.current);
    core.call = async () => ({ gameExe: null, tools: [tool('TexGen')], missing: [], made: [], madeInto: {} });
    const tools = new Tools(h);
    tools.list = { gameExe: null, tools: [tool('TexGen')], missing: [], made: ['TexGen'], madeInto: {} };
    tools.toldMade('lib/Alba', 'TexGen', 1);
    offered!.run();
    await vi.waitFor(() => expect(said.length).toBe(2));
    expect(made).toEqual([['take_tool_mod', { tool: 'TexGen', name: 'TexGen Output' }, 'lib/Alba']]);
    expect(said).toEqual([
      ['TexGen made 1 file. The game gets them once they are a mod.', '', 'Make a Mod'],
      ["What TexGen made is the mod 'TexGen Output' now.", '', undefined],
    ]);
    h.current!.entries.push({ name: 'LOD', isSeparator: false } as Entry);
    tools.list = {
      gameExe: null,
      tools: [{ ...tool('TexGen'), output: 'lod' }],
      missing: [],
      made: [],
      madeInto: { TexGen: 'lod' },
    };
    tools.toldMade('lib/Alba', 'TexGen', 2);
    expect(said[2]).toEqual([
      'TexGen made 2 files. The game gets them once they are a mod.',
      "They take the place of what is in 'LOD'.",
      "Update 'LOD'",
    ]);
    tools.toldMade('lib/Brin', 'TexGen', 2);
    expect(said[3][2]).toBeUndefined();
    tools.toldMade('lib/Alba', 'TexGen', 2, 'LOD.esp');
    expect(said[4]).toEqual([
      "TexGen doesn't seem to have finished: LOD.esp isn't among the 2 files it made.",
      "Its own log says why. Better run it again before they take the place of what is in 'LOD'.",
      "Update 'LOD'",
    ]);
  });

  it('starts a tool once for a double click', async () => {
    const asked: string[] = [];
    const h = host();
    h.call = async <T>(command: string) => (asked.push(command), null as T);
    const tools = new Tools(h);
    tools.list = { gameExe: null, tools: [tool('Editor')], missing: [], made: [], madeInto: {} };
    await Promise.all([tools.run(0), tools.run(0)]);
    expect(asked).toEqual(['run_tool']);
    await tools.run(0);
    expect(asked).toEqual(['run_tool', 'run_tool']);
  });

  it('keeps the chosen tool chosen where it moved, and the game when it is gone', async () => {
    const saved: Tool[][] = [];
    const tools = new Tools(host([], saved));
    tools.list = { gameExe: null, tools: [tool('A'), tool('B')], missing: [], made: [], madeInto: {} };
    tools.chosen = 1;
    await tools.save([tool('B'), tool('A')]);
    expect(tools.chosen).toBe(0);
    await tools.save([tool('A')]);
    expect(tools.chosen).toBe(-1);
    expect(saved.length).toBe(2);
  });

  it('stays with the game a tool was started or saved in when another is opened meanwhile', async () => {
    const h = host();
    const said: string[] = [];
    h.notify = (_severity, message) => void said.push(message);
    h.call = async <T>(command: string) => {
      (h as { current: GameView }).current = { game: { id: 'lib/Brin', name: 'Brin' }, entries: [] } as never;
      return (command === 'run_tool' ? ['A is broken.'] : false) as T;
    };
    const alba = h.current;
    const tools = new Tools(h);
    core.call = h.call;
    tools.list = { gameExe: null, tools: [tool('Editor')], missing: [], made: [], madeInto: {} };
    await tools.run(0);
    expect(said).toEqual(["Not all of Alba's mods could be used. A is broken."]);
    (h as { current: GameView | null }).current = alba;
    const saving = tools.save([]);
    tools.list = { gameExe: null, tools: [tool('Of Brin')], missing: [], made: [], madeInto: {} };
    await saving; // (refused: Alba's old list doesn't come back over Brin's)
    expect(tools.list.tools.map((t) => t.name)).toEqual(['Of Brin']);
  });

  it('names the game and tools for the run buttons', () => {
    const tools = new Tools(host());
    tools.list = { gameExe: null, tools: [tool('Editor')], missing: [], made: [], madeInto: {} };
    expect([tools.runLabel(-1), tools.runLabel(0)]).toEqual(['Launch Alba', 'Run Editor']);
  });
  it('adds a mod marked as a tool: its one program, or the one picked; unmarked, its programs go (#56)', async () => {
    const saved: Tool[][] = [];
    const asked: string[][] = [];
    const files = [
      { path: 'bin\\Checker.exe', dir: false, hidden: false, size: 1 },
      { path: 'bin\\readme.txt', dir: false, hidden: false, size: 1 },
    ];
    const h = host([], saved);
    h.call = async <T>(command: string, args?: Record<string, unknown>) => {
      if (command === 'save_tools') saved.push(args?.tools as Tool[]);
      if (command === 'tools')
        return { gameExe: 'Alba.exe', tools: [tool('Editor')], missing: [], made: [], madeInto: {} } as T;
      if (command === 'mod_files') return files as T;
      if (command === 'mod_program') {
        return { ...tool('x'), name: 'Checker', exe: `Mods\\${args?.name}\\${args?.path}` } as T;
      }
      return true as T;
    };
    vi.spyOn(picks, 'ask').mockImplementation(async ({ rows }) => {
      asked.push(rows.map((r) => r.id));
      return [rows[1].id];
    });
    const tools = new Tools(h);
    core.call = h.call;
    await tools.addModTool('Check');
    expect(saved.at(-1)?.map((t) => t.exe)).toEqual(['Editor.exe', 'Mods\\Check\\bin\\Checker.exe']);
    expect(asked).toEqual([]);

    files.push({ path: 'Other.bat', dir: false, hidden: false, size: 1 });
    await tools.addModTool('Check');
    await new Promise((done) => setTimeout(done));
    expect(asked).toEqual([['bin\\Checker.exe', 'Other.bat']]);
    expect(
      saved
        .at(-1)
        ?.map((t) => t.exe)
        .at(-1),
    ).toBe('Mods\\Check\\Other.bat');

    await tools.removeModTools('check');
    expect(saved.at(-1)?.map((t) => t.exe)).toEqual(['Editor.exe']);
  });
  it('offers the known tools that are installed first, and any other program', async () => {
    const saved: Tool[][] = [];
    let there = [{ ...tool('LOOT'), arguments: '--sort' }];
    const h = host([], saved);
    const commands: string[] = [];
    h.call = async <T>(command: string, args?: Record<string, unknown>) => {
      commands.push(command);
      if (command === 'save_tools') saved.push(args?.tools as Tool[]);
      if (command === 'tools') return { gameExe: 'Alba.exe', tools: [], missing: [], made: [], madeInto: {} } as T;
      if (command === 'installed_tools') return there as T;
      if (command === 'pick_tool') return { tool: tool('Mine'), known: false } as T;
      return true as T;
    };
    let pick = 0;
    h.ask = (request) => {
      expect(request.items?.map((i) => i.label)).toEqual(['LOOT', 'Browse...']);
      request.onpick?.(request.items![pick]);
    };
    core.call = h.call;
    const settled = () => new Promise((done) => setTimeout(done));
    const tools = new Tools(h);
    await tools.add();
    await settled();
    expect(saved.at(-1)?.[0]).toMatchObject({ name: 'LOOT', arguments: '--sort' });
    pick = 1;
    await tools.add();
    await settled();
    expect(saved.at(-1)?.map((t) => t.name)).toEqual(['LOOT', 'Mine']);
    there = [];
    commands.length = 0;
    await tools.add(); // (nothing to choose from: the file picker at once)
    await settled();
    expect(commands).toContain('pick_tool');
  });

  it('lets a save win over a read of the tools begun before it', async () => {
    const both = { gameExe: 'Alba.exe', tools: [tool('Editor'), tool('Checker')], missing: [], made: [], madeInto: {} };
    let answer: () => void = () => {};
    let reads = 0;
    const h = host();
    h.call = async <T>(command: string) => {
      if (command !== 'tools') return true as T;
      if (reads++ === 0) return both as T;
      await new Promise<void>((done) => (answer = done));
      return both as T;
    };
    const tools = new Tools(h);
    core.call = h.call;
    await tools.load('lib/Alba', () => true);
    const reading = tools.load('lib/Alba', () => true);
    await tools.save([tool('Editor')]);
    answer();
    await reading;
    expect(tools.list.tools.map((t) => t.name)).toEqual(['Editor']);
  });

  it('reads the tools again when an install brought some, for the open game only', async () => {
    const read: unknown[] = [];
    core.call = async (_command, args) => {
      read.push(args?.game);
      return { gameExe: 'Alba.exe', tools: [tool('LOOT')], missing: [], made: [], madeInto: {} };
    };
    const tools = new Tools(host());
    await tools.load('lib/Alba', () => true);
    tools.added('lib/Brin', ['LOOT']);
    tools.added('lib/Alba', ['LOOT']);
    expect(read).toEqual(['lib/Alba', 'lib/Alba']);
  });
});
