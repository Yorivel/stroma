import { describe, expect, it } from 'vitest';

import { ownEntries, ownText, saveMenu, saveRows, type OwnHost } from './own';
import type { MenuEntry, Profile, QuickRequest } from '#lib/types.ts';

const profile = (name: string, saves: boolean, kept = false): Profile => ({
  name,
  main: true,
  enabledCount: 0,
  own: [
    { kind: 'saves', on: saves, kept },
    { kind: 'settings', on: false, kept: false },
  ],
});

function host(profiles: Profile[], sure = true) {
  const asked: QuickRequest[] = [];
  const edits: [string, Record<string, unknown>][] = [];
  const h: OwnHost = {
    profiles,
    running: false,
    ask: (r) => void asked.push(r),
    confirm: async () => sure,
    edit: async (command, args) => void edits.push([command, args]),
    reveal: () => {},
    act: async (kind, path, action, to) => void edits.push([action, { kind, path, to }]),
  };
  return { h, asked, edits };
}
const item = (entries: MenuEntry[], label: string) =>
  entries.find((e): e is Exclude<MenuEntry, 'separator'> => typeof e === 'object' && e.label === label)!;

describe('a profile’s own saves and settings', () => {
  it('ticks what it has, asks how own ones start, offers the kept ones', () => {
    const p = profile('P', false, true);
    const { h, asked, edits } = host([p, profile('Q', true)]);
    const entries = ownEntries(h, p);
    expect([item(entries, 'Own Saves').checked, item(entries, 'Own Settings').checked]).toEqual([false, false]);
    item(entries, 'Own Saves').run();
    expect(asked[0].items?.map((i) => i.id)).toEqual(['empty', 'copy', 'kept']);
    asked[0].onpick?.(asked[0].items![1]);
    expect(edits).toEqual([['set_own_folders', { name: 'P', kind: 'saves', on: true, start: 'copy' }]]);
    expect(ownEntries(h, { ...p, own: [] })).toEqual([]);
    expect(item(ownEntries(host([p]).h, p), 'Copy Saves To').disabled).toBe(true);
  });

  it('asks where own ones go when turned off, and copies saves once confirmed', async () => {
    const p = profile('P', true);
    const { h, asked, edits } = host([p, profile('Q', false)]);
    const entries = ownEntries(h, p);
    item(entries, 'Own Saves').run();
    asked[0].onpick?.(asked[0].items![1]);
    expect(edits[0]).toEqual(['set_own_folders', { name: 'P', kind: 'saves', on: false, off: 'merge' }]);
    const to = item(entries, 'Copy Saves To')
      .submenu!.filter((e) => typeof e === 'object')
      .map((e) => e.label);
    expect(to).toEqual(['Q', 'Shared Saves']);
    item(item(entries, 'Copy Saves To').submenu!, 'Shared Saves').run();
    await Promise.resolve();
    await Promise.resolve();
    expect(edits[1]).toEqual(['copy_saves', { from: 'P', to: null }]);
    expect(ownText(p)).toBe('own saves');
  });

  it('deletes own ones only once confirmed', async () => {
    const p = profile('P', true);
    for (const sure of [false, true]) {
      const { h, asked, edits } = host([p], sure);
      item(ownEntries(h, p), 'Own Saves').run();
      expect(asked[0].items?.map((i) => i.id)).toEqual(['keep', 'merge', 'delete']);
      asked[0].onpick?.(asked[0].items![2]);
      await Promise.resolve();
      await Promise.resolve();
      expect(edits).toEqual(sure ? [['set_own_folders', { name: 'P', kind: 'saves', on: false, off: 'delete' }]] : []);
    }
  });

  it('lists the saves view’s files under their kinds, with a menu for each', async () => {
    const view = {
      profile: 'P',
      kinds: [
        {
          kind: 'saves' as const,
          own: true,
          items: [{ name: 'Save1', path: 'C:\\s\\Save1', folder: true, modified: null, size: 2048 }],
        },
        { kind: 'settings' as const, own: false, items: [] },
      ],
    };
    const rows = saveRows(view, {});
    expect(rows.map((r) => [r.label, r.description, r.badge, r.aside])).toEqual([
      ['Saves', "P's own", 1, undefined],
      ['Save1', undefined, undefined, '2 KB'],
      ['Settings', 'shared', 0, undefined],
    ]);
    expect(saveRows(view, { 'k:saves': true }).map((r) => r.label)).toEqual(['Saves', 'Settings']);
    const p = profile('P', true);
    const { h, edits } = host([p, profile('Q', false)]);
    const menu = saveMenu(h, p, rows[1], () => {});
    expect(item(item(menu, 'Copy To').submenu!, 'Q').label).toBe('Q');
    item(item(menu, 'Copy To').submenu!, 'Shared Saves').run();
    item(menu, 'Delete').run();
    await Promise.resolve();
    await Promise.resolve();
    expect(edits).toEqual([
      ['copy-to', { kind: 'saves', path: 'C:\\s\\Save1', to: null }],
      ['delete', { kind: 'saves', path: 'C:\\s\\Save1', to: undefined }],
    ]);
    expect(
      item(
        saveMenu(h, p, rows[2], () => {}),
        'Own Saves',
      ).checked,
    ).toBe(true);
  });
});
