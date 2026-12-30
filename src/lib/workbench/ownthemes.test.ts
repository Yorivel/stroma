import { describe, expect, it, vi } from 'vitest';
import type { SettingInfo } from '#lib/types.ts';
import { OwnThemes, type ThemeFile } from './ownthemes.svelte';

const night: ThemeFile = { id: 'night', content: { name: 'Night', 'based-on': 'light-plus' }, problem: null };
const broken: ThemeFile = { id: 'night', content: null, problem: 'it has a mistake on line 2' };

function made(...reads: (ThemeFile[] | null)[]) {
  const notify = vi.fn();
  return { themes: new OwnThemes({ read: async () => reads.shift() ?? null, notify }), notify };
}

describe("the user's own themes", () => {
  it('are in the list of color themes, and choosing one sets the one it is based on too', async () => {
    const { themes } = made([night]);
    await themes.load();
    expect(themes.rows()).toEqual([{ id: 'own:night', label: 'Night', separator: 'your themes' }]);
    expect(themes.settingsFor('own:night')).toEqual({ 'own-theme': 'night', 'color-theme': 'light-plus' });
    expect(themes.settingsFor('dark-hc')).toEqual({ 'own-theme': '', 'color-theme': 'dark-hc' });
    expect(themes.settingsFor('own:gone')).toBeNull();
    expect(themes.picked({ 'own-theme': 'night', 'color-theme': 'light-plus' })).toBe('own:night');
    // (its file is gone: the one it was based on)
    expect(themes.picked({ 'own-theme': 'gone', 'color-theme': 'light-plus' })).toBe('light-plus');
  });

  it('have no row of their own on the Settings page', async () => {
    const { themes } = made([night]);
    await themes.load();
    const row = (key: string) =>
      ({
        key,
        kind: { type: 'choice', choices: [{ value: 'dark-plus', label: 'Dark+', description: '' }] },
      }) as SettingInfo;
    const [color, ...more] = themes.listed([row('color-theme'), row('own-theme')]);
    expect(more).toEqual([]);
    expect(color.kind.type === 'choice' && color.kind.choices.map((c) => c.value)).toEqual(['dark-plus', 'own:night']);
  });

  it('stay as they were while their file is broken, which is said once', async () => {
    const { themes, notify } = made([night], [broken], [broken], null, [night], [broken]);
    for (const said of [0, 1, 1, 1, 1, 2]) {
      await themes.load();
      expect(themes.known.map((it) => it.theme.name)).toEqual(['Night']);
      expect(notify).toHaveBeenCalledTimes(said);
    }
  });
});
