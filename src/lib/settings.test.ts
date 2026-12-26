import { describe, expect, it } from 'vitest';
import { byCategory, groupInView } from './settings';
import type { SettingInfo } from './types';

const setting = (key: string, category: string) => ({ key, category }) as SettingInfo;

describe('the settings by category', () => {
  it('keeps each group together, where it first comes, with its parts in it', () => {
    const groups = byCategory([
      setting('color-theme', 'Workbench'),
      setting('update-mode', 'Update'),
      setting('notifications-position', 'Workbench › Notifications'),
      setting('dismissed-notices', 'Workbench'),
    ]);
    expect(groups.map((g) => [g.name, ...g.settings.map((s) => s.key)])).toEqual([
      ['Workbench', 'color-theme', 'notifications-position', 'dismissed-notices'],
      ['Update', 'update-mode'],
    ]);
    expect(byCategory([])).toEqual([]);
  });

  it('knows which group is in view', () => {
    const tops = [0, 400, 700, 800];
    expect(groupInView(tops, 0, 600)).toBe(0);
    expect(groupInView(tops, 399, 600)).toBe(1); // (scrolled to it, give or take the rounding)
    expect(groupInView(tops, 500, 600)).toBe(1);
    expect(groupInView(tops, 600, 600)).toBe(3); // (the end)
    expect(groupInView(tops, 0, 0)).toBe(0); // (all of it fits)
  });
});
