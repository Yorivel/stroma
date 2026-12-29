/**
 * How the Settings page groups its settings (VS Code's settingsTree.ts, tocTree.ts): one group per category, which the
 * table of contents lists, and which of them is in view.
 */
import type { SettingInfo } from './types';

/** A row of the page that isn't in Settings.toml: a setting of the open game, or the way to one that is somewhere else
 *  (workbench/gamesettings.ts). */
export interface PlacedSetting {
  key: string;
  category: string;
  title: string;
  description: string;
  words: string;
  kind:
    | { type: 'switch'; on: boolean; toggle: () => void }
    | {
        type: 'action';
        /** What it is set to. */
        now?: string;
        label: string;
        run: () => void;
      }
    | {
        type: 'color';
        color: string | null;
        artwork: string | null;
        set: (color: string | null) => void;
        /** Shows it while it is being picked; null: no longer. */
        attempt: (color: string | null) => void;
      };
  /** Why it can't be changed now. */
  disabled?: string;
  /** Something to know about it, with what to do. */
  hint?: { text: string; label: string; run: () => void };
  /** Back to how it comes; none: it is that way. */
  reset?: () => void;
}

/** A row of the page. */
export type SettingRow = SettingInfo | PlacedSetting;

/** Whether a row is one of Settings.toml's (or of Windows'), not a game's or a way elsewhere. */
export const isListed = (row: SettingRow): row is SettingInfo =>
  row.kind.type === 'choice' || row.kind.type === 'bool' || row.kind.type === 'notices';

/** Whether a search for `words` (in small letters) finds a row: each is in its id, group, title, description, values or
 *  the words it goes by elsewhere. */
export function isFound(row: SettingRow, words: string[]): boolean {
  const values = row.kind.type === 'choice' ? row.kind.choices.flatMap((c) => [c.value, c.label, c.description]) : [];
  const text = [row.key, row.category, row.title, row.description, row.words, ...values].join(' ').toLowerCase();
  return words.every((word) => text.includes(word));
}

/** The settings of one category. */
export interface SettingGroup {
  name: string;
  settings: SettingRow[];
}

/** `list` by category, in the order each first comes; a part of one ("Workbench › Notifications") goes into it. */
export function byCategory(list: SettingRow[]): SettingGroup[] {
  const groups = new Map<string, SettingRow[]>();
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
