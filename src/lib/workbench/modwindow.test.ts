import { describe, expect, it, vi } from 'vitest';

const asked = vi.hoisted(() => ({
  choice: null as number | null,
  confirmed: true,
  saveAnswers: [] as (string | null)[],
}));
vi.mock('#lib/tauri.ts', () => ({
  choose: async () => asked.choice,
  confirm: async () => asked.confirmed,
}));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (command: string) => (command === 'save_mod_text' ? asked.saveAnswers.shift() : null),
}));
vi.mock('#lib/dom.ts', () => ({ copyText: async () => {} }));

import { ModWindowArea, type ModWindowHost } from './modwindow.svelte';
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
    edit: async (command, args) => void edits.push([command, args]),
    tools: { problem: () => null, modProgram: async () => {} } as unknown as Tools,
    opened: () => {},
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
    area.view = { saveAll: async () => true, saveNotes: async () => kept, openNext: () => {} };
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
});
