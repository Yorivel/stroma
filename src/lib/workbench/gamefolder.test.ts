import { describe, expect, it, vi } from 'vitest';

/** What the views read goes to the core past the host: the same answers. */
const core = vi.hoisted(() => ({
  call: null as ((command: string, args?: Record<string, unknown>) => Promise<unknown>) | null,
}));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (command: string, args?: Record<string, unknown>) => core.call?.(command, args),
}));
vi.mock('#lib/log.ts', () => ({ log: { warn: () => {} } }));

import { GameFolder } from './gamefolder.svelte';
import type { FolderEntry, GameView, MenuEntry } from '#lib/types.ts';

const entry = (path: string, dir: boolean, mod: string | null = null, beats: string[] = []): FolderEntry => ({
  name: path.slice(path.lastIndexOf('\\') + 1),
  path,
  dir,
  mod,
  beats,
  real: `C:\\x\\${path}`,
  inMod: mod && mod !== 'Game Output' ? path : null,
});

const LISTS: Record<string, FolderEntry[]> = {
  '': [entry('data', true), entry('game.exe', false)],
  data: [entry('data\\a.ini', false, 'B', ['A']), entry('data\\out.log', false, 'Game Output')],
};

function host(
  game = { id: 'l/G', profile: 'P', install: 'C:\\G' } as GameView['game'],
  before?: (path: string) => Promise<void>,
) {
  const calls: [string, Record<string, unknown> | undefined][] = [];
  const edits: [string, Record<string, unknown>][] = [];
  const shown: string[] = [];
  const texts: [string | null, string][] = [];
  const call = async <T>(command: string, args?: Record<string, unknown>) => {
    calls.push([command, args]);
    if (before && command === 'game_folder') await before(String(args?.path));
    if (command === 'game_folders') return Object.entries(LISTS) as T;
    return (command === 'game_folder' ? LISTS[String(args?.path)] : null) as T;
  };
  core.call = call;
  const open = { current: { game } as GameView, text: false, followed: [] as string[] };
  const folder = new GameFolder({
    call,
    notify: () => {},
    get current() {
      return open.current;
    },
    get textOpen() {
      return open.text;
    },
    followMod: (name) => void open.followed.push(name),
    ask: () => {},
    showEntries: (name) => [{ label: 'Show Mod', run: () => void shown.push(name) }],
    hasConflicts: (name) => name === 'B',
    compareEntries: (path, mod, others) => others.map((o) => ({ label: `Compare with '${o}'`, run: () => {} })),
    showConflicts: (name) => void shown.push(`conflicts ${name}`),
    editText: (mod, path) => void texts.push([mod, path]),
    viewText: (path) => void texts.push(['(game)', path]),
    edit: async (command, args) => void edits.push([command, args]),
  });
  return { folder, calls, edits, shown, texts, open };
}
const item = (entries: MenuEntry[], label: string) =>
  entries.find((e): e is Exclude<MenuEntry, 'separator'> => typeof e === 'object' && e.label === label);

describe('the Explorer: the game’s folder as the game sees it', () => {
  it('reads the folders opened while it reads the ones that were open', async () => {
    LISTS[''].push(entry('more', true));
    LISTS.more = [entry('more\\b.ini', false)];
    try {
      const slow = Promise.withResolvers<void>();
      let reading = Promise.resolve();
      const { folder } = host(undefined, (path) => (path === 'data' ? reading : Promise.resolve()));
      await folder.load();
      folder.fold({ data: false });
      await vi.waitFor(() => expect(folder.listed.data).toBeDefined());
      reading = slow.promise;
      const { read } = folder;
      const again = folder.load();
      await vi.waitFor(() => expect(folder.read).not.toBe(read));
      await folder.expandAll();
      slow.resolve();
      await again;
      expect(folder.rows.map((r) => r.label)).toEqual(['data', 'a.ini', 'out.log', 'more', 'b.ini', 'game.exe']);
    } finally {
      LISTS[''].splice(
        LISTS[''].findIndex((e) => e.path === 'more'),
        1,
      );
      delete LISTS.more;
    }
  });

  it('lists the folder folded, reads a folder as it unfolds, dims the game’s own files', async () => {
    const { folder, calls } = host();
    await folder.load();
    expect(folder.rows.map((r) => [r.label, r.depth, r.dim])).toEqual([
      ['data', 0, false],
      ['game.exe', 0, true],
    ]);
    expect(folder.folded).toEqual({ data: true });
    folder.fold({ data: false });
    await Promise.resolve();
    await Promise.resolve();
    expect(calls.at(-1)).toEqual(['game_folder', { game: 'l/G', profile: 'P', path: 'data', fresh: false }]);
    expect(folder.rows.map((r) => [r.label, r.aside])).toEqual([
      ['data', undefined],
      ['a.ini', 'B (over 1)'],
      ['out.log', 'Game Output'],
      ['game.exe', undefined],
    ]);
    folder.collapseAll();
    expect(folder.rows).toHaveLength(2);
  });

  it('opens every folder at once, and knows when all are folded', async () => {
    const { folder, calls } = host();
    expect([folder.hasFolders, folder.allFolded]).toEqual([false, true]);
    await folder.load();
    expect([folder.hasFolders, folder.allFolded]).toEqual([true, true]);
    await folder.expandAll();
    expect(folder.allFolded).toBe(false);
    expect(folder.rows).toHaveLength(4);
    expect(calls.map(([command]) => command)).toEqual(['game_folder', 'game_folders']);
    folder.collapseAll();
    expect(folder.allFolded).toBe(true);
  });

  it('opens nothing on a click, unless a text is open: then the next one shows in its place', async () => {
    const { folder, texts, open } = host();
    await folder.load();
    await folder.expandAll();
    const [, ini, log] = folder.rows;
    folder.follow(ini);
    expect([texts, open.followed]).toEqual([[], ['B']]);
    folder.open(ini);
    open.text = true;
    folder.follow(ini);
    folder.follow(log);
    expect(texts).toEqual([
      ['B', 'data\\a.ini'],
      ['B', 'data\\a.ini'],
      [null, 'data\\out.log'],
    ]);
    expect(open.followed).toEqual(['B', 'B']); // (Game Output is no mod)
  });

  it('leaves the folders as they are when one was opened or another game shown while all were read', async () => {
    const { folder, open } = host();
    await folder.load();
    const reading = folder.expandAll();
    folder.fold({ data: false });
    folder.collapseAll();
    await reading;
    expect(folder.allFolded).toBe(true);
    const again = folder.expandAll();
    open.current = { game: { id: 'l/H', profile: 'P', install: 'C:\\H' } } as GameView;
    const other = folder.load();
    await Promise.all([again, other]);
    expect(folder.allFolded).toBe(true);
  });

  it('asks nothing of a game that isn’t installed, and offers no other try', async () => {
    const { folder, calls } = host({ id: 'l/G', name: 'G', profile: 'P', install: null } as GameView['game']);
    await folder.load();
    expect(folder.read).toEqual({ state: 'failed', why: "G isn't installed on this PC" });
    expect(calls).toEqual([]);
  });

  it('says why the folder can’t be read, and reads it again', async () => {
    const { folder } = host();
    const answers = core.call;
    core.call = () => Promise.reject('The drive is gone.');
    await folder.load();
    expect(folder.read).toMatchObject({ state: 'failed', why: 'The drive is gone.' });
    core.call = answers;
    if (folder.read?.state === 'failed') folder.read.retry?.();
    expect(folder.read?.state).toBe('reading');
    await new Promise((done) => setTimeout(done));
    expect([folder.read?.state, folder.rows.length]).toEqual(['there', 2]);
  });

  it('unfolds down to a file to reveal it, reading what it hasn’t yet', async () => {
    const { folder } = host();
    expect(await folder.unfoldTo('DATA\\A.ini')).toBe('data\\a.ini');
    expect(folder.rows.map((r) => r.key)).toEqual(['data', 'data\\a.ini', 'data\\out.log', 'game.exe']);
    expect(await folder.unfoldTo('data\\missing.ini')).toBeNull();
    expect(await folder.unfoldTo('game.exe\\x')).toBeNull();
  });

  it('offers the file’s mod, and hides it there', async () => {
    const { folder, edits, shown, texts } = host();
    await folder.load();
    folder.fold({ data: false });
    await Promise.resolve();
    await Promise.resolve();
    const [ini, out] = folder.rows.slice(1, 3);
    item(folder.menu(ini), 'Show Mod')!.run();
    item(folder.menu(ini), 'Show Conflicts')!.run();
    item(folder.menu(ini), 'Hide in Mod')!.run();
    await Promise.resolve();
    expect(shown).toEqual(['B', 'conflicts B']);
    expect(item(folder.menu(out), 'Show Conflicts')).toBeUndefined(); // (Game Output shares nothing here)
    expect(edits).toEqual([['hide_mod_files', { name: 'B', paths: ['data\\a.ini'], hidden: true }]]);
    expect(item(folder.menu(out), 'Hide in Mod')).toBeUndefined();
    folder.open(ini);
    folder.open(out);
    expect(texts).toEqual([
      ['B', 'data\\a.ini'],
      [null, 'data\\out.log'],
    ]);
    expect(item(folder.menu(ini), 'Open')).toBeDefined();
    expect(item(folder.menu(folder.rows.at(-1)!), 'Show Mod')).toBeUndefined();
  });

  it('finds the row of a mod’s file, and none for another mod’s at that place', async () => {
    const { folder } = host();
    await folder.load();
    expect(await folder.rowOf('A', 'data\\a.ini')).toBeNull();
    expect(folder.folded).toEqual({ data: true });
    expect(await folder.rowOf('B', 'data\\A.ini')).toBe('data\\a.ini');
    expect(folder.folded).toEqual({ data: false });
    expect(await folder.rowOf(null, 'game.exe')).toBe('game.exe');
  });

  it('hides the files selected, each in its mod', async () => {
    const { folder, edits } = host();
    await folder.load();
    await folder.unfoldTo('data\\a.ini');
    const menu = folder.menu(folder.rows[1], folder.rows);
    expect(item(menu, 'Copy Paths')).toBeDefined();
    item(menu, 'Hide in Mods')!.run();
    await Promise.resolve();
    expect(edits).toEqual([['hide_mod_files', { name: 'B', paths: ['data\\a.ini'], hidden: true }]]);
  });

  it('finds files by the words of their path, once per pause in the typing, and says which mod they are from', async () => {
    vi.useFakeTimers();
    const { folder, calls } = host();
    const answer = core.call!;
    core.call = async (command, args) => {
      const other = await answer(command, args);
      if (command !== 'find_game_files') return other;
      return [
        { path: 'data\\a.ini', mod: 'B' },
        { path: 'data\\abc.ini', mod: null },
      ];
    };
    folder.search('d');
    folder.search('data/a');
    await vi.advanceTimersByTimeAsync(200);
    const asked = () => calls.filter(([c]) => c === 'find_game_files').map(([, a]) => [a?.typed, a?.fresh]);
    expect(asked()).toEqual([['data/a', true]]);
    expect(folder.found('data/a')).toHaveLength(2);
    expect(folder.found('data/ab').map((f) => f.path)).toEqual(['data\\abc.ini']);
    expect(folder.modOf('data\\a.ini')).toBe('B');
    folder.search('data/ab');
    await vi.advanceTimersByTimeAsync(200);
    expect(asked()[1]).toEqual(['data/ab', false]); // (the same mods: the index is kept)
    folder.search('');
    expect(folder.found('data')).toEqual([]);
    vi.useRealTimers();
  });

  it('finds no file of the game or profile that was open before', async () => {
    vi.useFakeTimers();
    const { folder, open } = host();
    const answer = core.call!;
    core.call = async (command, args) =>
      command === 'find_game_files' ? [{ path: `data\\${args?.profile}.ini`, mod: 'B' }] : answer(command, args);
    const paths = () => folder.found('data').map((f) => f.path);
    folder.search('data');
    await vi.advanceTimersByTimeAsync(200);
    expect(paths()).toEqual(['data\\P.ini']);
    const { game } = open.current;
    for (const other of [
      { ...game, id: 'l/H' },
      { ...game, profile: 'Q' },
    ]) {
      open.current = { game: other } as GameView;
      expect(paths()).toEqual([]);
      expect(folder.modOf('data\\P.ini')).toBeUndefined();
    }
    folder.search('data');
    await vi.advanceTimersByTimeAsync(200);
    expect(paths()).toEqual(['data\\Q.ini']);
    vi.useRealTimers();
  });
});
