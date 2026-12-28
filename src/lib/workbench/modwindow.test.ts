import { describe, expect, it, vi } from 'vitest';

const asked = vi.hoisted(() => ({
  choice: null as number | null,
  confirmed: true,
  saveAnswers: [] as (string | null)[],
  copied: { paths: [] as string[], at: 0 },
  files: [] as unknown[],
}));
vi.mock('#lib/tauri.ts', () => ({
  choose: async () => asked.choice,
  confirm: async () => asked.confirmed,
}));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (command: string) =>
    command === 'save_mod_text'
      ? asked.saveAnswers.shift()
      : command === 'copied_files'
        ? asked.copied
        : command === 'mod_files'
          ? [...asked.files]
          : null,
}));
vi.mock('#lib/dom.ts', () => ({ copyText: async () => {} }));

import { ModWindowArea, movesOf, type ModWindowHost } from './modwindow.svelte';
import type { Tools } from './tools.svelte';
import type { Entry, FileView, GameView, MenuEntry, TextView } from '#lib/types.ts';
import type { FileRow } from '#lib/tree.ts';

const mod = (name: string) => ({ name, isSeparator: false, enabled: true }) as unknown as Entry;

/** A workbench with Alba open and its window shown; `edits` gets the changes asked for. */
function host(entries: Entry[], edits: [string, Record<string, unknown>][] = []) {
  const state = { shown: false };
  const h: ModWindowHost = {
    call: async <T>() => [] as T,
    notify: () => {},
    current: { game: { id: 'lib/Alba', profile: 'Default' }, entries } as unknown as GameView,
    ask: () => {},
    get shown() {
      return state.shown;
    },
    show: () => (state.shown = true),
    hide: () => (state.shown = false),
    running: false,
    unsavedTab: () => false,
    edit: async (command, args) => void edits.push([command, args]),
    tools: { problem: () => null, modProgram: async () => {} } as unknown as Tools,
    opened: () => {},
    went: () => {},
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
    await area.show(mod('Alpha'));
    const exe = row('tools\\Patcher.exe');
    expect(labels(area.fileMenu(exe, [exe])).slice(0, 2)).toEqual(['Run', 'Add to Tools']);
    const ini = row('Alpha.ini');
    expect(labels(area.fileMenu(ini, [ini]))[0]).toBe('Edit');
    await area.show(null);
    expect(labels(area.fileMenu(ini, [ini]))).toContain('Move Files to Mod...');
    expect(labels(area.fileMenu(exe, [exe]))).not.toContain('Run');
  });

  it('deletes the rows picked in Game Output, never everything for none, and nothing while the game runs', async () => {
    const edits: [string, Record<string, unknown>][] = [];
    const { h } = host([], edits);
    const area = new ModWindowArea(h);
    await area.show(null);
    await area.deleteRows([]);
    expect(edits).toEqual([]);
    await area.deleteRows([row('cache.bin'), row('logs', true)]);
    expect(edits).toEqual([['delete_output', { paths: ['cache.bin', 'logs'] }]]);
    await new ModWindowArea({ ...h, running: true }).deleteRows([row('cache.bin')]);
    expect(edits).toHaveLength(1);
  });

  it('closes when its mod is gone from the list', async () => {
    const { h, state } = host([]);
    const area = new ModWindowArea(h);
    await area.show(mod('Gone'));
    area.read();
    expect(state.shown).toBe(false);
  });

  it('stays when the user cancels the question about unsaved texts, and goes when they give them up', async () => {
    const { h, state } = host([mod('Alpha')]);
    const area = new ModWindowArea(h);
    await area.show(mod('Alpha'));
    area.unsaved = ['Alpha.ini'];
    asked.choice = null;
    expect(await area.close()).toBe(false);
    expect(state.shown).toBe(true);
    asked.choice = 1;
    expect(await area.close()).toBe(true);
    expect(state.shown).toBe(false);
    expect(area.unsaved).toEqual([]);
  });

  it('asks before another mod takes its place, and about notes that could not be saved', async () => {
    const { h } = host([mod('Alpha'), mod('Beta')]);
    const area = new ModWindowArea(h);
    await area.show(mod('Alpha'));
    let kept = false;
    area.view = {
      saveAll: async () => true,
      saveNotes: async () => kept,
      dropNotes: () => {},
      openNext: () => {},
      renameTitle: () => {},
    };
    asked.choice = null;
    await area.show(mod('Beta'));
    expect(area.open.name).toBe('Alpha');
    await area.show(mod('Alpha'), 'notes'); // (its own tab: nothing goes)
    expect(area.open.tab).toBe('notes');
    kept = true;
    await area.show(mod('Beta'));
    expect(area.open.name).toBe('Beta');
  });

  it('overwrites a text changed meanwhile only when the user says so', async () => {
    const area = new ModWindowArea(host([mod('Alpha')]).h);
    const view = { stamp: 'old', encoding: 'utf-8' } as unknown as TextView;
    asked.saveAnswers = [null, 'new'];
    asked.confirmed = true;
    expect(await area.writeText('Alpha.ini', 'x', view)).toBe('new');
    expect(area.saved).toBe(1);
    asked.saveAnswers = [null];
    asked.confirmed = false;
    expect(await area.writeText('Alpha.ini', 'x', view)).toBeNull();
    expect(area.saved).toBe(1);
  });

  it('takes files dropped from Windows, and those copied there last', async () => {
    const edits: [string, Record<string, unknown>][] = [];
    const { h } = host([mod('A')], edits);
    let there: string[] = [];
    h.call = async <T>() => there as T;
    h.edit = async (command, args) => (edits.push([command, args]), {});
    const area = new ModWindowArea(h);
    await area.show(mod('A'));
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

  it('opens a file made here once the list has it, never the first in its place', async () => {
    const { h } = host([mod('A')]);
    h.edit = async () => ({});
    const area = new ModWindowArea(h);
    await area.show(mod('A'));
    const files = (...paths: string[]) => paths.map((path) => ({ path, dir: false, hidden: false, size: 0 }));
    asked.files = files('a.txt');
    area.read();
    await vi.waitFor(() => expect(area.files.state).toBe('there'));
    area.startNew('file', '');
    area.typed = 'new.txt';
    expect(await area.endNaming(true)).toBe('new.txt');
    expect(area.open).toMatchObject({ tab: 'files', file: null });
    area.read(); // (a reading from before it was made)
    await new Promise((r) => setTimeout(r));
    expect(area.open.tab).toBe('files');
    asked.files = files('a.txt', 'new.txt');
    area.read();
    await vi.waitFor(() => expect(area.open).toMatchObject({ tab: 'text', file: 'new.txt' }));
    // (only once: back in the files, a reading leaves the tab alone)
    area.open.tab = 'files';
    area.read();
    await new Promise((r) => setTimeout(r));
    expect(area.open.tab).toBe('files');
  });

  it('names, cuts and pastes files as the Explorer does', async () => {
    const edits: [string, Record<string, unknown>][] = [];
    const { h } = host([mod('A')], edits);
    h.edit = async (command, args) => (edits.push([command, args]), {});
    const area = new ModWindowArea(h);
    await area.show(mod('A'));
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
    expect(area.lastMove('b.txt.stromahidden')).toBe('c.txt');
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

  it('goes through the mods as the list shows them, and keeps the tab', async () => {
    const [a, b, c] = [{ ...mod('A'), nexusId: 1 } as Entry, mod('B'), mod('C')];
    const area = new ModWindowArea(host([a, b, c]).h);
    await area.show(a, 'notes');
    const shown = area.navigation([c, a]);
    expect([shown?.current, shown?.total]).toEqual([1, 2]);
    shown?.go(0);
    await vi.waitFor(() => expect(area.open).toMatchObject({ name: 'C', tab: 'notes' }));
    expect(area.navigation([a, b])).toMatchObject({ current: 2, total: 3 });
    await area.show(a, 'nexus');
    area.navigation([])?.go(1);
    await vi.waitFor(() => expect(area.open).toMatchObject({ name: 'B', tab: 'files' }));
    await area.show(null);
    expect(area.navigation([a])).toBeUndefined();
  });
});
