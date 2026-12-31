import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ Channel: class {} }));

import { thereEntries } from '#lib/tree.ts';
import type { Entry, GameMod, GameModsMoved, GameView, MenuEntry } from '#lib/types.ts';
import { GameMods, type GameModsHost } from './gamemods.ts';

const PAGE = 'https://www.curseforge.com/hogwarts-legacy/mods/broom';
const gameMod = (name: string, more: Partial<GameMod> = {}): GameMod => ({
  ...{ name, enabled: true, author: null, about: null, page: null, installed: null, from: null, update: false },
  paths: [`mods\\${name}.pak`],
  ...more,
});
const there = [gameMod('Broom', { from: 'CurseForge', page: PAGE }), gameMod('Hat')];
const [broom, hat] = thereEntries(there);
const labels = (entries: MenuEntry[]) =>
  entries.map((e) => (typeof e === 'object' ? `${e.label}${e.disabled ? ' (off)' : ''}` : '-'));

function setUp({ sure = true, running = false, locked = false, moved = {} as Partial<GameModsMoved> } = {}) {
  const log: string[] = [];
  const undo: (() => void)[] = [];
  const host = {
    call: async (command: string, args: unknown) => void log.push(`${command} ${JSON.stringify(args)}`),
    notify: (severity: string, message: string) => void log.push(`${severity}: ${message}`),
    told: (message: string, action?: { label: string; run: () => void }) => {
      log.push([`info: ${message}`, action?.label].filter(Boolean).join(' | '));
      if (action) undo.push(action.run);
    },
    current: { game: { id: 'Alba', profile: 'Default' }, there } as unknown as GameView,
    core: async (command: string, { progress: _, ...args }: Record<string, unknown>) => {
      log.push(`${command} ${JSON.stringify(args)}`);
      return { view: {}, moved: args.names, failed: [], ...moved };
    },
    confirm: async (message: string) => (log.push(`? ${message}`), sure),
    lock: {
      mayChange: () => !locked,
      mayChangeFiles: async (_: unknown, mods: string[]) => (log.push(`lock? ${mods}`), !locked),
    },
    operations: { runs: () => false, run: (_: unknown, work: (tell: () => void) => unknown) => work(() => {}) },
    running,
    runs: () => (running ? 'Alba' : undefined),
    took: async (_: unknown, __: unknown, gone: string[]) => void (gone.length && log.push(`gone: ${gone}`)),
    conflictEntries: () => [],
    foldEntries: () => [],
    unsavedIn: () => [],
  } as unknown as GameModsHost;
  return { log, undo, mods: new GameMods(host) };
}

describe("the mods in the game's folder", () => {
  it('ask the lists that are locked before they move', async () => {
    const { mods, log } = setUp({ locked: true });
    await mods.moveIn(['Broom']);
    expect(log).toEqual([]);
    await mods.moveBack(['Alpha']);
    expect(log.filter((l) => l.startsWith('move_game_mods'))).toEqual([]);
    expect(log.at(-1)).toBe('lock? Alpha');
  });
  it('have a menu with what can be done to them', () => {
    const { mods } = setUp();
    expect(labels(mods.menu([broom]))).toEqual([
      'Open on CurseForge',
      '-',
      'Move to Stroma...',
      '-',
      'Copy Name',
      'Reveal in File Explorer',
    ]);
    expect(labels(mods.menu([hat]))[0]).toBe('Move to Stroma...');
    expect(labels(mods.menu([broom, hat]))).toEqual([
      'Move 2 Mods to Stroma...',
      '-',
      'Copy Names',
      'Reveal in File Explorer',
    ]);
    expect(labels(mods.menu([broom, hat], true))[0]).toBe('Move All to Stroma...');
    expect(labels(setUp({ running: true }).mods.menu([hat]))[0]).toBe('Move to Stroma... (off)');
  });

  it('open their page, or show their files without one', () => {
    const { mods, log } = setUp();
    mods.open(broom);
    mods.open(hat);
    expect(log).toEqual([
      `open_link {"url":"${PAGE}"}`,
      'reveal_game_mods {"game":"Alba","paths":["mods\\\\Hat.pak"]}',
    ]);
  });

  it('move to a place in the list once that is sure, and back again', async () => {
    const { mods, log, undo } = setUp();
    await mods.moveIn(['Hat'], { above: null, group: 'Clothes' });
    expect(log).toEqual([
      "? Move 'Hat' to Stroma?",
      'move_game_mods {"game":"Alba","profile":"Default","names":["Hat"],"back":false,"place":{"above":null,"group":"Clothes"}}',
      "info: Moved 'Hat' to Stroma. | Move Back",
    ]);
    log.length = 0;
    undo[0]();
    await vi.waitFor(() => expect(log).toHaveLength(5));
    expect(log[0]).toBe("? Move 'Hat' back into the game's folder?");
    expect(log[1]).toBe('lock? Hat');
    expect(log[2]).toContain('"back":true');
    expect(log[3]).toBe('gone: Hat');
  });

  it("stay where they are when it isn't sure, while the game runs, or when they are no longer there", async () => {
    const unsure = setUp({ sure: false });
    await unsure.mods.moveIn(['Hat']);
    expect(unsure.log).toHaveLength(1);
    const running = setUp({ running: true });
    await running.mods.moveIn(['Hat']);
    await running.mods.moveBack(['Hat']);
    expect(running.log).toEqual(['info: Alba is running. Its mods can be moved once it is closed.']);
    const gone = setUp();
    await gone.mods.moveIn(['Wand']);
    expect(gone.log).toEqual([]);
  });

  it("name what couldn't be moved, the others being moved", async () => {
    const { mods, log } = setUp({ moved: { moved: ['Hat'], failed: [['Broom', 'it is in use']] } });
    await mods.moveIn(['Broom', 'Hat']);
    expect(log.slice(2)).toEqual([
      "info: Moved 'Hat' to Stroma. | Move Back",
      "error: Couldn't move 'Broom': it is in use.",
    ]);
  });

  it('stay open in the editor when they stay in Stroma', async () => {
    const { mods, log } = setUp({ moved: { moved: ['Hat'], failed: [['Broom', 'it is in use']] } });
    await mods.moveBack(['Broom', 'Hat']);
    expect(log).toContain('gone: Hat');
  });

  it('are offered the way back only when all of them came from there', () => {
    const { mods } = setUp();
    const [mine, came] = [{ name: 'A' }, { name: 'B', fromGame: true }] as Entry[];
    expect(labels(mods.backEntries([came]))).toEqual(['Move Back to the Game...']);
    expect([mods.backEntries([mine, came]), mods.backEntries([])]).toEqual([[], []]);
  });
});
