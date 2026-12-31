import type { ListLock } from './listlock';
import { describe, expect, it, vi } from 'vitest';

const asked = vi.hoisted(() => ({
  choice: null as number | null,
  confirmed: true,
  detail: '',
  copied: { paths: [] as string[], at: 0 },
  files: [] as unknown[],
}));
vi.mock('#lib/tauri.ts', () => ({
  choose: async () => asked.choice,
  confirm: async (_: string, detail: string) => ((asked.detail = detail), asked.confirmed),
}));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (command: string) =>
    command === 'copied_files' ? asked.copied : command === 'mod_files' ? [...asked.files] : null,
}));
vi.mock('#lib/dom.ts', () => ({ copyText: async () => {} }));

import { ModWindowArea, movesOf, type ModWindowHost } from './modwindow.svelte';
import type { Tools } from './tools.svelte';
import type { Entry, FileView, GameView, MenuEntry } from '#lib/types.ts';
import type { FileRow } from '#lib/tree.ts';

const mod = (name: string) => ({ name, isSeparator: false, enabled: true }) as unknown as Entry;

/** A workbench with Alba open and its window shown; `edits` gets the changes asked for. */
function host(entries: Entry[], edits: [string, Record<string, unknown>][] = []) {
  const state = { shown: true, texts: [] as [string | null, string][] };
  const h: ModWindowHost = {
    call: async <T>() => [] as T,
    notify: () => {},
    current: { game: { id: 'lib/Alba', profile: 'Default' }, entries } as unknown as GameView,
    ask: () => {},
    get shown() {
      return state.shown;
    },
    running: false,
    unsavedTab: () => false,
    lock: { mayChange: () => true } as unknown as ListLock,
    edit: async (command, args) => void edits.push([command, args]),
    tools: { problem: () => null, modProgram: async () => {} } as unknown as Tools,
    opened: () => {},
    openText: (name, path) => void state.texts.push([name, path]),
  };
  return { h, state };
}

const row = (path: string, dir = false): FileRow =>
  ({ file: { path, dir, hidden: false } as FileView }) as unknown as FileRow;
const labels = (entries: MenuEntry[]) => entries.map((e) => (typeof e === 'object' ? e.label : '-'));

describe('ModWindowArea', () => {
  it("offers a mod's program to run, its text to edit, and Game Output's files elsewhere", async () => {
    const { h } = host([mod('Alpha')]);
    const area = new ModWindowArea(h);
    area.turnTo(mod('Alpha'), 'files');
    const exe = row('tools\\Patcher.exe');
    expect(labels(area.fileMenu(exe, [exe])).slice(0, 2)).toEqual(['Run', 'Add to Tools']);
    const ini = row('Alpha.ini');
    expect(labels(area.fileMenu(ini, [ini]))[0]).toBe('Open');
    area.turnTo(null, 'files');
    expect(labels(area.fileMenu(ini, [ini]))).toContain('Move Files to Mod...');
    expect(labels(area.fileMenu(exe, [exe]))).not.toContain('Run');
  });

  it('deletes the rows picked in Game Output, never everything for none, and nothing while the game runs', async () => {
    const edits: [string, Record<string, unknown>][] = [];
    const { h } = host([], edits);
    const area = new ModWindowArea(h);
    area.turnTo(null, 'files');
    await area.deleteRows([]);
    expect(edits).toEqual([]);
    await area.deleteRows([row('cache.bin'), row('logs', true)]);
    expect(asked.detail).not.toContain('is lost');
    h.unsavedTab = (mod, paths) => mod === null && paths.includes('logs');
    await area.deleteOutput(['logs']);
    expect(asked.detail).toContain("didn't save is lost");
    edits.pop();
    expect(edits).toEqual([['delete_output', { paths: ['cache.bin', 'logs'] }]]);
    await new ModWindowArea({ ...h, running: true }).deleteRows([row('cache.bin')]);
    expect(edits).toHaveLength(1);
  });

  it('asks before it goes when notes could not be saved', async () => {
    const { h, state } = host([mod('Alpha')]);
    const area = new ModWindowArea(h);
    area.turnTo(mod('Alpha'), 'notes');
    let kept = false;
    let dropped = 0;
    area.view = {
      saveNotes: async () => kept,
      dropNotes: () => void dropped++,
      renameTitle: () => {},
      focusNotes: () => {},
    };
    asked.choice = null;
    expect([await area.canLeave(), dropped]).toEqual([false, 0]);
    asked.choice = 1;
    expect([await area.canLeave(), dropped]).toEqual([true, 1]);
    asked.choice = null;
    kept = true;
    expect(await area.canLeave()).toBe(true);
    [kept, state.shown] = [false, false]; // (nothing on the screen, nothing to lose)
    expect(await area.canLeave()).toBe(true);
  });

  it('takes files dropped from Windows, and those copied there last', async () => {
    const edits: [string, Record<string, unknown>][] = [];
    const { h } = host([mod('A')], edits);
    let there: string[] = [];
    h.call = async <T>() => there as T;
    h.edit = async (command, args) => (edits.push([command, args]), {});
    const area = new ModWindowArea(h);
    area.turnTo(mod('A'), 'files');
    area.files = { state: 'there', value: [{ path: 'd', dir: true }] as FileView[] };
    expect(await area.addFiles(['C:\\x\\a.ini'], 'd')).toBe('d\\a.ini');
    expect(edits.pop()).toEqual([
      'add_to_mod',
      { name: 'A', into: 'd', paths: ['C:\\x\\a.ini'], beside: false, replace: false },
    ]);
    there = ['d\\a.ini'];
    asked.confirmed = false;
    expect(await area.addFiles(['C:\\x\\a.ini'], 'd')).toBeNull();
    expect(edits).toEqual([]);
    asked.confirmed = true;
    await area.addFiles(['C:\\x\\a.ini'], 'd');
    expect(edits.pop()?.[1].replace).toBe(true);

    expect(area.canPaste).toBe(false);
    asked.copied = { paths: ['C:\\x\\b.ini'], at: 5 };
    await area.lookAtClipboard();
    expect(area.canPaste).toBe(true);
    const made = await area.paste(row('d', true));
    expect(edits.pop()?.[1]).toMatchObject({ into: 'd', paths: ['C:\\x\\b.ini'], beside: true });
    expect((made as (files: string[]) => string)(['d', 'd\\b.ini'])).toBe('d\\b.ini');
    // (copied here after that: these; copied in Windows once more: those)
    area.take([{ path: 'd', dir: true } as FileView], false);
    await vi.waitFor(async () => {
      await area.paste(null);
      expect(edits.pop()?.[0]).toBe('paste_mod_files');
    });
    asked.copied = { ...asked.copied, at: 6 };
    await area.paste(null);
    expect(edits.pop()?.[0]).toBe('add_to_mod');
    asked.copied = { paths: [], at: 7 };
  });

  it('opens a file made here once the list has it, and only once', async () => {
    const { h, state } = host([mod('A')]);
    h.edit = async () => ({});
    const area = new ModWindowArea(h);
    area.turnTo(mod('A'), 'files');
    const files = (...paths: string[]) => paths.map((path) => ({ path, dir: false, hidden: false, size: 0 }));
    asked.files = files('a.txt');
    area.read();
    await vi.waitFor(() => expect(area.files.state).toBe('there'));
    area.startNew('file', '');
    area.typed = 'new.txt';
    expect(await area.endNaming(true)).toBe('new.txt');
    area.read(); // (a reading from before it was made)
    await new Promise((r) => setTimeout(r));
    expect(state.texts).toEqual([]);
    asked.files = files('a.txt', 'new.txt');
    area.read();
    await vi.waitFor(() => expect(state.texts).toEqual([['A', 'new.txt']]));
    area.read();
    await new Promise((r) => setTimeout(r));
    expect(state.texts).toHaveLength(1);
  });

  it('names, cuts and pastes files as the Explorer does', async () => {
    const edits: [string, Record<string, unknown>][] = [];
    const { h } = host([mod('A')], edits);
    h.edit = async (command, args) => (edits.push([command, args]), {});
    const area = new ModWindowArea(h);
    area.turnTo(mod('A'), 'files');
    const file = (path: string, dir = false): FileView => ({ path, dir, hidden: false, size: 0 });
    const files = [file('data', true), file('data\\a.txt'), file('b.txt.stromahidden')];
    area.files = { state: 'there', value: files };

    area.startNew('file', 'data');
    area.typed = 'A.TXT';
    expect(area.nameWrong?.join('')).toContain('already exists');
    area.typed = 'x/y.ini';
    expect(area.nameWrong).toBeNull();
    expect(await area.endNaming(true)).toBe('data\\x\\y.ini');
    area.startRename('b.txt.stromahidden');
    expect(area.typed).toBe('b.txt');
    area.typed = 'c.txt';
    expect(await area.endNaming(true)).toBe('c.txt');
    expect(edits.splice(0)).toEqual([
      ['new_mod_file', { name: 'A', path: 'data\\x\\y.ini', folder: false }],
      ['rename_mod_file', { name: 'A', path: 'b.txt.stromahidden', to: 'c.txt' }],
    ]);

    area.take([files[0]], false);
    await area.paste(row('data', true)); // (on itself: beside it)
    expect(edits.splice(0)[0][1]).toMatchObject({ into: '', files: { source: 'A', paths: ['data'], cut: false } });
    area.take([files[1]], true);
    expect(area.isCut('data\\a.txt')).toBe(true);
    expect(await area.paste(null)).toBe('a.txt');
    expect(area.clip).toBeNull();
    expect(edits.splice(0)[0][1]).toMatchObject({ into: '', files: { cut: true }, replace: true });

    // (dragged: not where it is, nor a folder into itself; what is cut stays cut)
    area.take([files[2]], true);
    asked.confirmed = true;
    expect([area.canMove([files[1]], 'data'), area.canMove([files[0]], 'data'), area.canMove([files[1]], '')]).toEqual([
      false,
      false,
      true,
    ]);
    expect(await area.moveInto([files[2], files[1]], 'data')).toBe('data\\b.txt');
    expect(edits.splice(0)[0][1]).toMatchObject({ into: 'data', files: { paths: ['b.txt.stromahidden'], cut: true } });
    expect(area.clip).not.toBeNull();
    asked.confirmed = false;
    expect(await area.moveInto([files[2]], 'data')).toBeNull();
    expect(edits).toEqual([]);
  });

  it('says where the files a command moved are', () => {
    expect(movesOf('rename_mod_file', { name: 'A', path: 'd\\a.txt.stromahidden', to: 'b.txt' })).toEqual([
      { old: { mod: 'A', path: 'd\\a.txt.stromahidden' }, now: { mod: 'A', path: 'd\\b.txt.stromahidden' } },
    ]);
    const files = { source: 'A', paths: ['d\\a.txt'], cut: true };
    expect(movesOf('paste_mod_files', { name: 'B', into: '', files })[0].now).toEqual({ mod: 'B', path: 'a.txt' });
    expect(movesOf('paste_mod_files', { name: 'B', into: '', files: { ...files, cut: false } })).toEqual([]);
  });
});
