import { describe, expect, it } from 'vitest';
import {
  belowPlugin,
  landPlugins,
  listChanged,
  MASTERS_FIRST,
  OWN,
  OWN_FIRST,
  pluginCount,
  pluginRows,
  stepPlugins,
} from './plugins';
import type { PluginFile, PluginsList } from './types';

const plugin = (name: string, more: Partial<PluginFile> = {}): PluginFile => ({
  name,
  owner: `Mod of ${name}`,
  enabled: true,
  fixed: false,
  master: false,
  light: false,
  masters: [],
  author: '',
  description: '',
  number: '05',
  troubles: [],
  ...more,
});
it('says what a run changed in the list', () => {
  const changed = { order: [], moved: 12, on: ['a.esp'], off: [] };
  expect(listChanged('LOOT', changed)).toBe('LOOT changed the plugin list: 12 plugins moved, 1 plugin turned on.');
});

const list: PluginsList = {
  folder: 'Data',
  plugins: [
    plugin('Skyrim.esm', { fixed: true, master: true, owner: null }),
    plugin('ccA.esl', { fixed: true, master: true, light: true, owner: null }),
    plugin('m.esm', { master: true }),
    plugin('n.esp', { master: true }),
    plugin('a.esp'),
    plugin('b.esp', { enabled: false, number: null }),
    plugin('c.esp', { light: true, troubles: [{ kind: 'late', masters: ['b.esp'], text: 'c needs b.' }] }),
  ],
  full: 5,
  light: 2,
  maxFull: 254,
  maxLight: 4096,
  offered: {},
  advised: false,
};
const rows = pluginRows(list, 'Skyrim', { [OWN]: true });
const row = (name: string) => rows.find((r) => r.label === name)!;
const land = (moving: string[], over: string | null, lower = false) =>
  landPlugins(list, rows, moving, over === null ? null : row(over), lower);

describe('the Plugins view', () => {
  it("has the game's own under a heading, and says what each is", () => {
    expect(rows.map((r) => r.label)).toEqual(["Skyrim's Own", 'm.esm', 'n.esp', 'a.esp', 'b.esp', 'c.esp']);
    expect(pluginRows(list, 'Skyrim', {}).map((r) => r.depth)).toEqual([0, 1, 1, 0, 0, 0, 0, 0]);
    expect(row('n.esp').tag).toBe('Master'); // (an .esm says so itself)
    expect(row('m.esm').tag).toBeUndefined();
    expect(row('c.esp')).toMatchObject({ tag: 'Light', check: 'on', mark: { kind: 'warning', title: 'c needs b.' } });
    expect(row('b.esp')).toMatchObject({ check: 'off', dim: true, aside: undefined });
  });

  it('says which plugins are of another version of the game, the ones it cannot load as errors', () => {
    const old = plugin('old.esp', { troubles: [{ kind: 'oldForm', text: 'old was made for Skyrim of 2011.' }] });
    const late = { kind: 'late' as const, masters: ['b.esp'], text: 'It needs b.' };
    const both = plugin('new.esp', { troubles: [late, { kind: 'newer', text: 'new needs 1.6.1130.' }] });
    const marks = pluginRows({ ...list, plugins: [old, both] }, 'Skyrim', {}).map((r) => r.mark?.kind);
    expect(marks).toEqual(['warning', 'error']);
  });

  it('finds by name and by mod, also what is folded', () => {
    expect(pluginRows(list, 'Skyrim', { [OWN]: true }, 'CCA').map((r) => r.label)).toEqual(["Skyrim's Own", 'ccA.esl']);
    expect(pluginRows(list, 'Skyrim', {}, 'mod of b').map((r) => r.label)).toEqual(['b.esp']);
  });

  it('lands dragged plugins where the game would load them, or says why not', () => {
    expect(land(['c.esp'], 'a.esp')).toEqual({ landing: { key: 'p:a.esp', edge: 'before' }, above: 'a.esp' });
    expect(land(['a.esp'], null)).toEqual({ landing: { key: 'p:c.esp', edge: 'after' }, above: null });
    expect(land(['a.esp', 'b.esp'], 'b.esp', true)).toBeNull(); // (there already)
    expect(land(['a.esp', 'c.esp'], 'b.esp', true)).toMatchObject({ above: null });
    expect(land(['c.esp'], 'n.esp', true)).toMatchObject({ above: 'a.esp' }); // (right under the masters)
    expect(land(['c.esp'], 'n.esp')).toEqual({ refused: MASTERS_FIRST });
    expect(land(['m.esm'], 'a.esp', true)).toEqual({ refused: MASTERS_FIRST });
    expect(land(['m.esm', 'c.esp'], 'b.esp')).toMatchObject({ above: 'b.esp' });
    expect(landPlugins(list, rows, ['a.esp'], rows[0], true)).toEqual({ refused: OWN_FIRST });
  });

  it('steps plugins up and down among their kind', () => {
    expect(stepPlugins(list, ['b.esp'], -1)).toBe('a.esp');
    expect(stepPlugins(list, ['b.esp'], 1)).toBeNull();
    expect(stepPlugins(list, ['a.esp'], 1)).toBe('c.esp');
    expect(stepPlugins(list, ['a.esp'], -1)).toBeUndefined();
    expect(stepPlugins(list, ['n.esp'], 1)).toBeUndefined();
    expect(stepPlugins(list, ['c.esp'], 1)).toBeUndefined();
    expect(belowPlugin(list, 'B.esp')).toBe('c.esp');
    expect(belowPlugin(list, 'c.esp')).toBeNull();
  });

  it('marks what LOOT says needs a look, while the plugin is on', () => {
    const loot = {
      'a.esp': [{ kind: 'error' as const, text: 'Needs **b**.' }],
      'b.esp': [{ kind: 'say' as const, text: 'x' }],
    };
    const some = [plugin('a.esp'), plugin('b.esp'), plugin('a.esp', { enabled: false })];
    const marks = pluginRows({ ...list, plugins: some }, 'Skyrim', {}, '', loot).map((r) => r.mark);
    expect(marks).toEqual([{ letter: '!', kind: 'warning', title: 'LOOT: Needs b.' }, undefined, undefined]);
  });

  it('counts what the game takes', () => {
    expect(pluginCount(list)).toEqual({ text: '5 of 254 full, 2 of 4,096 light', over: false });
    expect(pluginCount({ ...list, full: 255 })).toMatchObject({ over: true, text: expect.stringMatching(/^Too many/) });
  });
});
