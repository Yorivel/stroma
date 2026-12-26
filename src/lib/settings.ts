/**
 * How the Settings page groups its settings (VS Code's settingsTree.ts, tocTree.ts): one group per category, which the
 * table of contents lists, and which of them is in view.
 */
import type { SettingInfo } from './types';

/** The settings of one category. */
export interface SettingGroup {
  name: string;
  settings: SettingInfo[];
}

/** `list` by category, in the order each first comes; a part of one ("Workbench › Notifications") goes into it. */
export function byCategory(list: SettingInfo[]): SettingGroup[] {
  const groups = new Map<string, SettingInfo[]>();
  for (const setting of list) {
    const name = setting.category.split(' › ')[0];
    const there = groups.get(name);
    if (there) there.push(setting);
    else groups.set(name, [setting]);
  }
  return [...groups].map(([name, settings]) => ({ name, settings }));
}

/**
 * Which group is in view when the groups start at `tops` and the page is scrolled down by `scrolled` of at most `most`:
 * the one at the top. At the very end the last one, which may be too short to ever get there.
 */
export function groupInView(tops: number[], scrolled: number, most: number): number {
  if (scrolled > 0 && scrolled >= most - 1) return tops.length - 1;
  return Math.max(
    0,
    tops.findLastIndex((top) => top <= scrolled + 1),
  );
}
