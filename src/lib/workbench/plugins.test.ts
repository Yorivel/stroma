import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: async () => null }));
vi.mock('#lib/log.ts', () => ({ log: { warn: () => {} } }));

import { there } from '#lib/loaded.ts';
import { pluginRows } from '#lib/plugins.ts';
import type { GameView, MenuEntry, PluginFile, PluginsList } from '#lib/types.ts';
import { Plugins, type PluginsHost } from './plugins.svelte';

const plugin = (name: string, more: Partial<PluginFile> = {}): PluginFile => ({
  name,
  owner: `Mod ${name}`,
  enabled: true,
  fixed: false,
  master: false,
  light: false,
  masters: [],
  author: '',
  description: '',
  number: null,
  troubles: [],
  ...more,
});

/** The area with `files` read, what it asked of the core, and a row's menu by its labels. */
function area(files: PluginFile[], more: Partial<PluginsHost> = {}, offered: Record<string, string> = {}) {
  const asked: unknown[] = [];
  const plugins = new Plugins({
    call: async () => null,
    notify: () => {},
    current: { game: { id: 'l/Alba', profile: 'P' } } as unknown as GameView,
    ask: () => {},
    edit: async (command, args) => void asked.push([command, args]),
    locked: undefined,
    showMod: (name) => void asked.push(name),
    showEntries: (name) => [{ label: 'Show Mod', run: () => void asked.push(name) }],
    copyText: (text) => void asked.push(text),
    isMod: (name) => name !== 'Game Output',
    messagesOf: () => undefined,
    pressOf: (e) => e.code,
    undo: (redo) => void asked.push(redo ? 'redo' : 'undo'),
    ...more,
  });
  const list: PluginsList = {
    folder: 'Data',
    plugins: files,
    full: 0,
    light: 0,
    maxFull: 254,
    maxLight: 4096,
    offered,
    advised: false,
  };
  plugins.read = there(list);
  const rows = pluginRows(list, 'Alba', {});
  const row = (name: string) => rows.find((r) => r.label === name)!;
  const menu = (...names: string[]) =>
    (plugins.menu(row(names[0]), names.map(row)) ?? []).filter(
      (e): e is Exclude<MenuEntry, 'separator'> => e !== 'separator',
    );
  return { plugins, asked, row, menu };
}

describe('Plugins', () => {
  it('offers what puts a plugin right', () => {
    const trouble = (kind: 'missing' | 'off' | 'late', masters: string[]) => ({ kind, masters, text: '' });
    const { asked, menu } = area(
      [
        plugin('a.esp', {
          troubles: [
            trouble('missing', ['gone.esp', 'x.esp']),
            trouble('off', ['o.esp']),
            trouble('late', ['c.esp', 'B.esp']),
          ],
        }),
        plugin('b.esp'),
        plugin('c.esp'),
        plugin('d.esp'),
        plugin('o.esp', { enabled: false }),
      ],
      {},
      { 'x.esp': 'X Mod' },
    );
    const fixes = menu('a.esp').slice(0, 3);
    expect(fixes.map((e) => e.label)).toEqual(["Turn On the Mod 'X Mod'", "Turn On 'o.esp'", "Move Below 'c.esp'"]);
    fixes.forEach((e) => e.run());
    expect(asked).toEqual([
      ['set_mod_enabled', { names: ['X Mod'], enabled: true }],
      ['set_plugins_enabled', { names: ['o.esp'], enabled: true }],
      ['move_plugins', { names: ['a.esp'], above: 'd.esp' }],
    ]);
  });

  it("changes nothing of the game's own, nor while the game runs", () => {
    const files = [plugin('Own.esm', { fixed: true, owner: null }), plugin('a.esp'), plugin('b.esp')];
    const { menu } = area(files);
    expect(menu('Own.esm').map((e) => e.label)).toEqual(['Copy Name']);
    expect(menu('a.esp').find((e) => e.label === 'Move Up')?.disabled).toBe(true);
    expect(menu('a.esp', 'b.esp').map((e) => e.label)).toContain('Turn Off All');
    const locked = area(files, { locked: 'Alba is running' });
    expect(
      locked
        .menu('b.esp')
        .filter((e) => /able|Move/.test(e.label))
        .every((e) => e.disabled),
    ).toBe(true);
    locked.plugins.key({ code: 'alt+up' } as KeyboardEvent, locked.row('b.esp'), [locked.row('b.esp')]);
    expect(locked.asked).toEqual([]);
  });

  it('moves with the keys, and undoes', () => {
    const { plugins, asked, row } = area([plugin('a.esp'), plugin('b.esp')]);
    for (const code of ['alt+up', 'ctrl+z', 'ctrl+y'])
      expect(plugins.key({ code } as KeyboardEvent, row('b.esp'), [row('b.esp')])).toBe(true);
    expect(asked).toEqual([['move_plugins', { names: ['b.esp'], above: 'a.esp' }], 'undo', 'redo']);
  });
});
